//! TCP transport: length-prefixed bincode frames, with reader/writer workers per connection.
//! The game thread only accepts ready connections and accesses bounded outbound queues.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::io::{self, Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, SyncSender};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use bincode::Options;

use crate::{Msg, NetMod, PROTOCOL, ReconnectToken, Refusal};

/// Largest frame accepted: a tick's bundle of a few thousand orders is far smaller, and a
/// returning player's history comes in parts of at most [`crate::BATCH_BYTES`].
pub const MAX_FRAME: usize = 4 << 20;
/// The largest frame a connection may send before it is welcomed (its hello and password).
const MAX_HELLO_FRAME: usize = 64 << 10;
/// Includes the writer's in-flight frame. A peer cannot accumulate an unlimited backlog.
const MAX_QUEUED_BYTES: usize = 128 << 20;
const MAX_QUEUED_FRAMES: usize = 4096;
const MAX_INCOMING_FRAMES: usize = 2048;
const MAX_POLL_MESSAGES: usize = 256;
const MAX_POLL_BYTES: usize = 8 << 20;
pub(crate) const MAX_MESSAGE_MEMORY: usize = 32 << 20;
const MAX_INCOMING_BYTES: usize = 256 << 20;
const MAX_CONNECTIONS: usize = 32;
const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(10);
/// The slowest a frame's bytes may come on average, past [`HANDSHAKE_TIMEOUT`]: 16 KiB a second
/// (128 kbit/s), well under the slowest uplink a host plays over.
const MIN_FRAME_RATE: u64 = 16 << 10;
use crate::MAX_HISTORY_BYTES;

/// How long a frame's bytes may take to come once its length is read: [`HANDSHAKE_TIMEOUT`], and
/// a second more for every [`MIN_FRAME_RATE`] bytes of it. A returning player's history comes in
/// parts of a megabyte ([`crate::BATCH_BYTES`]), more than eight seconds' worth on a 1 Mbit/s
/// uplink alone: with ten seconds for any frame, such a host dropped them every time. A peer
/// dribbling its bytes is still cut off, a hello's frame within fourteen seconds.
fn frame_time(n: usize) -> Duration {
    HANDSHAKE_TIMEOUT + Duration::from_millis(n as u64 * 1000 / MIN_FRAME_RATE)
}

/// How long the writer waits for a peer to take the next piece of a frame before it lets it go.
const WRITE_TIMEOUT: Duration = Duration::from_secs(10);
/// How much of a frame the writer hands the socket at once. Windows' send waits until the socket has
/// taken the whole of it, however steadily it goes: a history part's megabyte over a slow uplink took
/// longer than [`WRITE_TIMEOUT`], and the player coming back was dropped every time. A piece at a time,
/// the timeout ends only a peer that takes nothing any more.
const WRITE_PIECE: usize = 16 << 10;

fn write_frame(stream: &mut impl Write, frame: &[u8]) -> io::Result<()> {
    frame.chunks(WRITE_PIECE).try_for_each(|piece| stream.write_all(piece))
}

/// What one peer sends that goes round to everyone (its chat, its choices in the lobby, its hand on
/// the pace): so many at once, and so many a second from then on; the rest is let fall. No player
/// comes near it. A broken or modified game that sent thousands filled the queues of all the others,
/// and cut off whoever was not reading just then (their battle or their menus loading).
const ROUND_AT_ONCE: u32 = 60;
const ROUND_A_SECOND: u32 = 10;

/// A peer's part in what goes round, as it stands ([`ROUND_AT_ONCE`]).
struct Allowance {
    left: u32,
    /// When `left` was last added to, and whether its running out has been logged.
    since: Instant,
    told: bool,
}

impl Allowance {
    fn new() -> Allowance {
        Allowance { left: ROUND_AT_ONCE, since: Instant::now(), told: false }
    }

    /// Whether one more goes round.
    fn take(&mut self) -> bool {
        let each = Duration::from_secs(1) / ROUND_A_SECOND;
        let more = (self.since.elapsed().as_nanos() / each.as_nanos()).min(ROUND_AT_ONCE as u128) as u32;
        if more > 0 {
            self.left = (self.left + more).min(ROUND_AT_ONCE);
            self.since = if self.left == ROUND_AT_ONCE { Instant::now() } else { self.since + each * more };
        }
        let one = self.left > 0;
        self.left = self.left.saturating_sub(1);
        one
    }
}

/// The charge includes decoded storage, rather than just the sometimes much smaller wire
/// representation (for example a vector of tiny enum variants).
struct Incoming {
    message: Option<Msg>,
    bytes: usize,
    incoming: Arc<AtomicUsize>,
}

impl Drop for Incoming {
    fn drop(&mut self) { self.incoming.fetch_sub(self.bytes, Ordering::Relaxed); }
}

#[cfg(test)]
impl Incoming {
    fn test(message: Option<Msg>) -> Self { Self { message, bytes: 0, incoming: Arc::new(AtomicUsize::new(0)) } }
}

fn decode(bytes: &[u8]) -> bincode::Result<Msg> {
    bincode::DefaultOptions::new().with_fixint_encoding().with_limit(bytes.len() as u64).reject_trailing_bytes().deserialize(bytes)
}

fn encode(msg: &Msg) -> Arc<[u8]> {
    let body = bincode::serialize(msg).unwrap_or_default();
    let mut frame = Vec::with_capacity(body.len() + 4);
    frame.extend_from_slice(&(body.len() as u32).to_le_bytes());
    frame.extend_from_slice(&body);
    frame.into()
}

fn shutdown_socket(stream: &TcpStream) {
    // On macOS, shutting down Both can stop at an already-closed read half
    // without closing writes. Close each half independently, including after EOF.
    let _ = stream.shutdown(std::net::Shutdown::Write);
    let _ = stream.shutdown(std::net::Shutdown::Read);
}

fn write_loop(mut stream: TcpStream, rx: Receiver<Arc<[u8]>>, queued: Arc<AtomicUsize>, failed: Arc<AtomicBool>) {
    while let Ok(frame) = rx.recv() {
        let result = write_frame(&mut stream, &frame);
        queued.fetch_sub(frame.len(), Ordering::Relaxed);
        if result.is_err() {
            failed.store(true, Ordering::Release);
            break;
        }
    }
    // Dropping a connection closes the queue: finish its accepted frames (including Bye or
    // Reject) before closing the socket. A stalled writer is bounded by its own timeout.
    shutdown_socket(&stream);
}

fn read_loop(mut stream: TcpStream, tx: SyncSender<Incoming>, incoming: Arc<AtomicUsize>, failed: Arc<AtomicBool>, welcomed: Arc<AtomicBool>) {
    let result = (|| -> io::Result<()> { loop {
        let mut len = [0u8; 4];
        stream.read_exact(&mut len)?;
        let n = u32::from_le_bytes(len) as usize;
        if n > MAX_FRAME || !welcomed.load(Ordering::Acquire) && n > MAX_HELLO_FRAME {
            return Err(io::ErrorKind::InvalidData.into());
        }
        // Reserve a conservative decoding budget before reading. Command enum vectors can
        // be much larger in memory than on the wire. Hosts share this budget across peers,
        // so one frame never reserves more than one message's own limit.
        let reservation = n.saturating_mul(64).saturating_add(std::mem::size_of::<Msg>()).min(MAX_MESSAGE_MEMORY);
        incoming.try_update(Ordering::Relaxed, Ordering::Relaxed, |used| used.checked_add(reservation).filter(|&n| n <= MAX_INCOMING_BYTES))
            .map_err(|_| io::Error::from(io::ErrorKind::OutOfMemory))?;
        let reservation_guard = IncomingReservation { bytes: reservation, incoming: &incoming };
        // Do not reserve the announced size before the sender supplies its bytes. An idle
        // connection can stay open, but a partially supplied frame must finish within its
        // deadline, which its size sets.
        let deadline = Instant::now() + frame_time(n);
        let mut buf = Vec::with_capacity(n.min(8192));
        let mut chunk = [0u8; 8192];
        while buf.len() < n {
            let Some(remaining) = deadline.checked_duration_since(Instant::now()).filter(|d| !d.is_zero()) else {
                return Err(io::ErrorKind::TimedOut.into());
            };
            stream.set_read_timeout(Some(remaining))?;
            let want = (n - buf.len()).min(chunk.len());
            match stream.read(&mut chunk[..want]) {
                Ok(0) => return Err(io::ErrorKind::UnexpectedEof.into()),
                Ok(got) => buf.extend_from_slice(&chunk[..got]),
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                Err(e) => return Err(e),
            }
        }
        stream.set_read_timeout(None)?;
        let msg = decode(&buf).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
        let bytes = crate::message_memory(&msg).saturating_add(n);
        if bytes > reservation || bytes > MAX_MESSAGE_MEMORY { return Err(io::ErrorKind::OutOfMemory.into()); }
        incoming.fetch_sub(reservation - bytes, Ordering::Relaxed);
        std::mem::forget(reservation_guard);
        if tx.try_send(Incoming { message: Some(msg), bytes, incoming: incoming.clone() }).is_err() {
            return Err(io::ErrorKind::OutOfMemory.into());
        }
    } })();
    if result.is_err() {
        failed.store(true, Ordering::Release);
        let _ = tx.try_send(Incoming { message: None, bytes: 0, incoming });
        shutdown_socket(&stream);
    }
}

struct IncomingReservation<'a> { bytes: usize, incoming: &'a AtomicUsize }
impl Drop for IncomingReservation<'_> {
    fn drop(&mut self) { self.incoming.fetch_sub(self.bytes, Ordering::Relaxed); }
}

/// One TCP connection.
struct Connection {
    socket: TcpStream,
    outgoing: Option<SyncSender<Arc<[u8]>>>,
    queued: Arc<AtomicUsize>,
    failed: Arc<AtomicBool>,
    rx: Receiver<Incoming>,
    #[cfg(test)]
    incoming: Arc<AtomicUsize>,
    pending: Option<Incoming>,
    open: bool,
    /// Said hello and was let in (until then its frames are small).
    welcomed: Arc<AtomicBool>,
}

impl Connection {
    /// A connection to a host (whose frames may be large from the first).
    fn new(stream: TcpStream) -> io::Result<Connection> {
        Self::with_budget(stream, Arc::new(AtomicUsize::new(0)), true)
    }

    /// `welcomed`: whether its frames may be large before it is let in (a host's peers: not).
    fn with_budget(stream: TcpStream, incoming: Arc<AtomicUsize>, welcomed: bool) -> io::Result<Connection> {
        // Accepted sockets may inherit the listener's mode on some platforms. Only the
        // worker threads use them, and read_exact/write_all require blocking sockets here.
        stream.set_nonblocking(false)?;
        stream.set_nodelay(true)?;
        // Only the writer worker waits on the socket; this also bounds its lifetime when a
        // connection is dropped while a peer has stopped reading.
        stream.set_write_timeout(Some(WRITE_TIMEOUT))?;
        let socket = stream.try_clone()?;
        let reader = stream.try_clone()?;
        let (tx, rx) = mpsc::sync_channel(MAX_INCOMING_FRAMES);
        let (outgoing, writes) = mpsc::sync_channel(MAX_QUEUED_FRAMES);
        let queued = Arc::new(AtomicUsize::new(0));
        let failed = Arc::new(AtomicBool::new(false));
        let (bytes, error) = (queued.clone(), failed.clone());
        thread::Builder::new().name("ta-net-writer".into()).spawn(move || write_loop(stream, writes, bytes, error))?;
        let welcomed = Arc::new(AtomicBool::new(welcomed));
        let (read_bytes, read_error, read_welcomed) = (incoming.clone(), failed.clone(), welcomed.clone());
        if let Err(e) = thread::Builder::new().name("ta-net-reader".into()).spawn(move || read_loop(reader, tx, read_bytes, read_error, read_welcomed)) {
            shutdown_socket(&socket);
            return Err(e);
        }
        Ok(Connection { socket, outgoing: Some(outgoing), queued, failed, rx, #[cfg(test)] incoming, pending: None, open: true, welcomed })
    }

    /// Let in: its frames may be as large as any now.
    fn welcome(&self) {
        self.welcomed.store(true, Ordering::Release);
    }

    fn send_frame(&mut self, frame: &Arc<[u8]>) {
        match self.try_send_frame(frame) {
            // One let go or failed already is left as it is: what it was sent last (why it was let go)
            // is still being written, what it said last still to be read. (Shut down here, a player
            // turned away or removed as everyone was told something else never heard why.)
            Err(e) if e.kind() != io::ErrorKind::NotConnected => {
                // Never make the game thread wait for a peer to consume its backlog.
                log::warn!("disconnecting peer whose outgoing queue is full or closed");
                self.open = false;
                self.failed.store(true, Ordering::Release);
                shutdown_socket(&self.socket);
            }
            _ => {}
        }
    }

    /// Transfers that can pause production retry WouldBlock on a later game frame.
    fn try_send_frame(&mut self, frame: &Arc<[u8]>) -> io::Result<()> {
        if !self.open || self.failed.load(Ordering::Acquire) {
            return Err(io::ErrorKind::NotConnected.into());
        }
        if frame.len() > MAX_FRAME + 4 {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        self.queued.try_update(Ordering::Relaxed, Ordering::Relaxed, |n| n.checked_add(frame.len()).filter(|&n| n <= MAX_QUEUED_BYTES))
            .map_err(|_| io::Error::from(io::ErrorKind::WouldBlock))?;
        let result = self.outgoing.as_ref().map(|tx| tx.try_send(frame.clone()));
        match result {
            Some(Ok(())) => Ok(()),
            result => {
                self.queued.fetch_sub(frame.len(), Ordering::Relaxed);
                Err(match result {
                    Some(Err(mpsc::TrySendError::Full(_))) => io::ErrorKind::WouldBlock,
                    _ => io::ErrorKind::BrokenPipe,
                }.into())
            }
        }
    }

    fn poll(&mut self) -> Vec<Msg> {
        let mut out = Vec::new();
        let mut bytes = 0usize;
        let mut drained = false;
        for _ in 0..MAX_POLL_MESSAGES {
            let next = match self.pending.take() {
                Some(m) => Some(m),
                None => match self.rx.try_recv() {
                    Ok(m) => Some(m),
                    Err(mpsc::TryRecvError::Empty) => {
                        drained = true;
                        None
                    }
                    Err(mpsc::TryRecvError::Disconnected) => {
                        self.open = false;
                        drained = true;
                        None
                    }
                },
            };
            let Some(mut m) = next else { break };
            if !out.is_empty() && bytes.saturating_add(m.bytes) > MAX_POLL_BYTES {
                self.pending = Some(m);
                break;
            }
            bytes += m.bytes;
            match m.message.take() {
                Some(msg) => out.push(msg),
                None => {
                    self.open = false;
                    break;
                }
            }
        }
        // Only mark closed from `failed` once every message queued before failure is drained.
        // Re-check `rx` after reading `failed` (Acquire) so a final message sent before `failed`
        // is never dropped when the socket closes right after it.
        if self.open && drained && self.pending.is_none() {
            self.close_if_failed();
        }
        if !self.open {
            self.outgoing.take();
        }
        out
    }

    fn close_if_failed(&mut self) {
        if self.failed.load(Ordering::Acquire) {
            match self.rx.try_recv() {
                Ok(m) if m.message.is_some() => self.pending = Some(m),
                _ => self.open = false,
            }
        }
    }
}

impl Drop for Connection {
    fn drop(&mut self) {
        self.outgoing.take();
    }
}

impl Connection {
    /// Everything sent has been written (or the connection failed, and nothing more will be).
    fn written(&self) -> bool {
        self.queued.load(Ordering::Relaxed) == 0 || self.failed.load(Ordering::Acquire)
    }
}

/// Waits, at most `timeout`, until `done`.
fn wait_until(timeout: Duration, done: impl Fn() -> bool) {
    let start = Instant::now();
    while !done() && start.elapsed() < timeout {
        thread::sleep(Duration::from_millis(2));
    }
}

/// A host's refusal as a player is told it: the mods it names fit for the screen, and no more of
/// them than [`crate::MAX_MODS`].
fn cleaned(reason: &Refusal) -> Refusal {
    match reason {
        Refusal::Data { mods } => Refusal::Data { mods: mods.iter().take(crate::MAX_MODS).map(NetMod::cleaned).collect() },
        Refusal::Map { map, other } => Refusal::Map { map: crate::clean(map, crate::MAP_NAME_MAX), other: *other },
        Refusal::ComputerPlayer { name, other } => Refusal::ComputerPlayer { name: crate::clean(name, crate::MOD_TEXT_MAX), other: *other },
        other => other.clone(),
    }
}

/// A connection to a host.
pub struct Client {
    conn: Connection,
    /// Our peer id, once the host has welcomed us.
    pub peer: Option<u8>,
    /// Why the host turned us away, if it did.
    pub rejected: Option<crate::Refusal>,
    /// The parts of a returning player's history received so far (see [`Msg::History`]).
    history: Vec<(u64, Vec<ta_sim::Command>)>,
    /// Messages after a Start/Resume belong to the new session, not its old lobby.
    pending: VecDeque<Msg>,
    reconnect: Option<ReconnectToken>,
    history_bytes: usize,
    in_game: bool,
    /// Everyone's round trip to the host, as it last told us: (peer, milliseconds).
    pings: Vec<(u8, u16)>,
    /// The host took us out of the lobby.
    pub removed: bool,
    /// How long nothing has come from the host (its pings, every [`crate::PING_INTERVAL`], count),
    /// and when we last looked ([`Client::silent`]).
    quiet: Duration,
    looked: Instant,
    /// How long no tick of the battle has come, counted as `quiet` is ([`Client::without_ticks`]).
    still: Duration,
    /// The battle we are in with the host has begun there: its first tick has come.
    begun: bool,
}

impl Client {
    /// Connects and introduces ourselves; the host answers with `Welcome` or `Reject`.
    pub fn connect(addr: SocketAddr, name: &str, data_hash: u64) -> io::Result<Client> {
        Self::connect_with_token(addr, name, data_hash, None, None)
    }

    /// Connects with a credential to come back to a battle, and the lobby's password when it
    /// has one (none for an open lobby, as [`Host::set_password`] takes it).
    pub fn connect_with_token(addr: SocketAddr, name: &str, data_hash: u64, reconnect: Option<ReconnectToken>, password: Option<&str>) -> io::Result<Client> {
        let stream = TcpStream::connect_timeout(&addr, Duration::from_secs(4))?;
        let mut conn = Connection::new(stream)?;
        conn.send_frame(&encode(&Msg::Hello { name: name.to_string(), protocol: PROTOCOL, data_hash, reconnect, password: password.unwrap_or_default().to_string() }));
        Ok(Client::over(conn))
    }

    fn over(conn: Connection) -> Client {
        Client { conn, peer: None, rejected: None, history: Vec::new(), pending: VecDeque::new(), reconnect: None, history_bytes: 0, in_game: false, pings: Vec::new(), removed: false, quiet: Duration::ZERO, looked: Instant::now(), still: Duration::ZERO, begun: false }
    }

    /// Waits up to `timeout` for the host's answer to our hello: a welcome (left, with what
    /// follows it, for [`Client::poll`]) or a refusal (kept in `rejected`). Fails when the host
    /// closes the connection or does not answer.
    pub fn wait_for_answer(&mut self, timeout: Duration) -> io::Result<()> {
        let t0 = Instant::now();
        loop {
            self.pending.extend(self.conn.poll());
            match self.pending.front() {
                Some(Msg::Reject { reason }) => {
                    self.rejected = Some(cleaned(reason));
                    self.conn.open = false;
                    self.conn.outgoing.take();
                    self.pending.clear();
                    return Ok(());
                }
                Some(_) => return Ok(()),
                None if !self.is_connected() => return Err(io::Error::new(io::ErrorKind::ConnectionAborted, "the host closed the connection")),
                None if t0.elapsed() >= timeout => return Err(io::Error::new(io::ErrorKind::TimedOut, "the host did not answer")),
                None => std::thread::sleep(Duration::from_millis(5)),
            }
        }
    }

    /// Waits, at most `timeout`, for what was sent to be written (the program closing just
    /// after a goodbye).
    pub fn drain(&self, timeout: Duration) {
        wait_until(timeout, || self.conn.written());
    }

    /// Coming back to a battle: the last tick of it received so far (None before any, or
    /// once it is all here).
    pub fn history_received(&self) -> Option<u64> {
        self.history.last().map(|(tick, _)| *tick)
    }

    /// Everyone's round trip to the host, milliseconds, as the host last measured it (ours
    /// among them; the host's own 0).
    pub fn pings(&self) -> &[(u8, u16)] {
        &self.pings
    }

    /// Whether the host has said nothing for so long that the connection is as good as failed (its
    /// computer without power, its network gone: nothing closes such a connection for us). In a
    /// battle it has begun, [`crate::HOST_SILENT`]; else [`crate::HOST_BUSY`], as it may well be
    /// there: loading the battle, or its menus after one.
    fn silent(&self) -> bool {
        self.quiet >= if self.in_game && self.begun { crate::HOST_SILENT } else { crate::HOST_BUSY }
    }

    /// How long the battle's ticks have not come, since it began or a pause or a wait of its ended.
    pub(crate) fn without_ticks(&self) -> Duration {
        self.still
    }

    /// Save this credential when welcomed to support reconnecting after a process restart.
    pub fn reconnect_token(&self) -> Option<ReconnectToken> {
        self.reconnect
    }

    pub(crate) fn enter_game(&mut self) {
        if !self.in_game {
            (self.in_game, self.begun, self.still) = (true, false, Duration::ZERO);
        }
    }

    /// A result-screen session read the next Start just as the player chose the lobby.
    /// Let that lobby receive it again, ahead of all of the next battle's live messages.
    pub(crate) fn defer_start(&mut self, start: crate::StartInfo) {
        self.in_game = false;
        self.defer(Msg::Start(start));
    }

    /// `msg`, read already, comes again, ahead of what has not been.
    pub(crate) fn defer(&mut self, msg: Msg) {
        self.pending.push_front(msg);
    }

    pub(crate) fn disconnect(&mut self) {
        self.conn.open = false;
        self.conn.outgoing.take();
        self.pending.clear();
        self.history.clear();
        self.history_bytes = 0;
        shutdown_socket(&self.conn.socket);
    }

    pub fn send(&mut self, msg: &Msg) {
        self.conn.send_frame(&encode(msg));
    }

    /// Messages received since the last call. The parts of a history come back as the one
    /// [`Msg::Resume`] they lead up to. A Start/Resume ends the batch so a lobby can hand
    /// this client to a session without discarding any following ticks or pace messages.
    pub fn poll(&mut self) -> Vec<Msg> {
        let mut msgs = Vec::new();
        let before = self.pending.len();
        self.pending.extend(self.conn.poll());
        // (Of a while nobody looked, our computer asleep or our own battle loading, a second counts:
        // it is our silence, not the host's.)
        let passed = self.looked.elapsed().min(Duration::from_secs(1));
        self.quiet = if self.pending.len() > before { Duration::ZERO } else { self.quiet + passed };
        self.still += passed;
        self.looked = Instant::now();
        while let Some(mut m) = self.pending.pop_front() {
            if !crate::validation::host_message(&m) {
                self.disconnect();
                break;
            }
            match &mut m {
                Msg::Chat { from, text } => { *from = crate::clean(from, crate::NAME_MAX); *text = crate::clean_chat(text); }
                Msg::Pace { by, .. } => *by = crate::clean(by, crate::NAME_MAX),
                Msg::Waiting(names) => {
                    if names.len() > MAX_CONNECTIONS { self.disconnect(); break; }
                    for name in names { *name = crate::clean(name, crate::NAME_MAX); }
                }
                _ => {},
            }
            match m {
                Msg::Welcome { peer, reconnect } => {
                    if self.peer.is_some() || peer == 0 { self.disconnect(); break; }
                    self.peer = Some(peer);
                    self.reconnect = Some(reconnect);
                }
                // (The host measuring our round trip: answered at once, in the lobby and in
                // the game alike; and what it measured, kept.)
                Msg::Ping(n) => {
                    self.send(&Msg::Pong(n));
                    continue;
                }
                Msg::Pings(table) => {
                    self.pings = table;
                    continue;
                }
                Msg::Tick { .. } => (self.begun, self.still) = (true, Duration::ZERO),
                // (A pause or a wait begins, or is over: the ticks have yet to come again.)
                Msg::Pace { .. } | Msg::Waiting(_) => self.still = Duration::ZERO,
                Msg::Removed => self.removed = true,
                // Back to the lobby: the battle (and what it sent ahead of a return) is over.
                Msg::Rematch(_) => {
                    self.in_game = false;
                    self.history.clear();
                    self.history_bytes = 0;
                }
                Msg::Reject { ref reason } => {
                    let reason = cleaned(reason);
                    self.rejected = Some(reason.clone());
                    self.conn.open = false;
                    self.conn.outgoing.take();
                    self.pending.clear();
                    msgs.push(Msg::Reject { reason });
                    break;
                }
                Msg::History(part) => {
                    let previous = self.history.last().map_or(0, |(tick, _)| *tick);
                    let bytes = crate::validation::history_memory(&part);
                    if self.in_game || !crate::validation::valid_history(&part, u64::MAX - 1, previous)
                        || self.history_bytes.saturating_add(bytes) > MAX_HISTORY_BYTES {
                        self.disconnect();
                        break;
                    }
                    self.history_bytes += bytes;
                    self.history.extend(part);
                    continue;
                }
                Msg::Resume { start, player, upto, history, paused, speed } => {
                    let previous = self.history.last().map_or(0, |(tick, _)| *tick);
                    if self.in_game || upto == u64::MAX || previous > upto
                        || !crate::validation::valid_history(&history, upto, previous)
                        || self.history_bytes.saturating_add(crate::validation::history_memory(&history)) > MAX_HISTORY_BYTES {
                        self.disconnect();
                        break;
                    }
                    let mut all = std::mem::take(&mut self.history);
                    self.history_bytes = 0;
                    self.enter_game();
                    all.extend(history);
                    msgs.push(Msg::Resume { start, player, upto, history: all, paused, speed });
                    break;
                }
                Msg::Start(start) => {
                    if self.in_game || !self.history.is_empty() { self.disconnect(); break; }
                    self.enter_game();
                    msgs.push(Msg::Start(start));
                    break;
                }
                _ => {}
            }
            msgs.push(m);
        }
        if self.conn.open && self.silent() {
            log::warn!("no word from the host for {} s: the connection is taken as lost", self.quiet.as_secs());
            self.disconnect();
        }
        msgs
    }

    /// Whether the host is there still (a connection it, or a long silence of its own, has ended is not).
    pub fn is_connected(&self) -> bool {
        self.conn.open || !self.pending.is_empty()
    }
}

/// What happened on the host since the last poll.
#[derive(Debug)]
pub enum HostEvent {
    Joined(u8, String),
    Left(u8, String),
    Message(u8, Msg),
}

struct Peer {
    id: u8,
    name: String,
    conn: Connection,
    greeted: bool,
    accepted: Instant,
    /// The ping on its way (its number, when sent), and the last round trip measured (ms).
    ping: Option<(u32, Instant)>,
    rtt: Option<u16>,
    /// The maps it told us it has, by file stem (lower case), with their digests (none yet:
    /// not told). Kept as long as the connection, battles included.
    maps: Option<BTreeMap<String, u64>>,
    /// The mods it told us it has that count only where a computer player of theirs is seated,
    /// by id (lower case), with their digests (none yet: not told). Kept as the maps are.
    computers: Option<BTreeMap<String, [u8; 16]>>,
    /// How much more of what it sends goes round to everyone.
    round: Allowance,
}

impl Peer {
    fn new(id: u8, conn: Connection) -> Peer {
        Peer { id, name: String::new(), conn, greeted: false, accepted: Instant::now(), ping: None, rtt: None, maps: None, computers: None, round: Allowance::new() }
    }
}

/// The hosting end: accepts peers and relays messages.
pub struct Host {
    listener: TcpListener,
    peers: Vec<Peer>,
    next_peer: u8,
    data_hash: u64,
    /// New peers are turned away once the game has started...
    pub accepting: bool,
    /// ...except players coming back to it (names of those who left).
    pub rejoin: Vec<String>,
    pub port: u16,
    incoming: Arc<AtomicUsize>,
    credentials: BTreeMap<String, ReconnectToken>,
    /// Battle roster entries outlive their sockets. Do not assign an absent player's
    /// number to another connection when the eight-bit allocator wraps.
    pub(crate) roster_peers: BTreeSet<u8>,
    host_name: Option<String>,
    /// The lobby's password: newcomers must give it (players coming back to the battle show
    /// their credential instead).
    password: Option<String>,
    /// When the peers were last pinged, and the next ping's number.
    pinged: Instant,
    ping_number: u32,
    /// The mods we play with, in load order: a player turned away for other data is told them.
    mods: Vec<NetMod>,
}

impl Host {
    /// Listens on all interfaces. Port 0 (the tests': no lobby is hosted on it) picks a free port
    /// (see [`Host::port`]) on this computer alone, where no firewall has anything to ask about.
    /// `data_hash` is what joining players must match: the game's data without its maps.
    pub fn bind(port: u16, data_hash: u64) -> io::Result<Host> {
        let listener = TcpListener::bind((if port == 0 { Ipv4Addr::LOCALHOST } else { Ipv4Addr::UNSPECIFIED }, port))?;
        let port = listener.local_addr()?.port();
        listener.set_nonblocking(true)?;
        Ok(Host { listener, peers: Vec::new(), next_peer: 1, data_hash, accepting: true, rejoin: Vec::new(), port, incoming: Arc::new(AtomicUsize::new(0)), credentials: BTreeMap::new(), roster_peers: BTreeSet::new(), host_name: None, password: None, pinged: Instant::now(), ping_number: 0, mods: Vec::new() })
    }

    /// The mods we play with, in load order (at most [`crate::MAX_MODS`] are told): a player whose
    /// data differs is told them, to see which of theirs differ.
    pub fn set_mods(&mut self, mods: Vec<NetMod>) {
        self.mods = mods.iter().take(crate::MAX_MODS).map(NetMod::cleaned).collect();
    }

    /// What `peer` told us of the map `name` (a file stem, any case): `None` before it has told
    /// its maps, `Some(None)` when it has no map of that name, else its digest of it.
    pub fn peer_map(&self, peer: u8, name: &str) -> Option<Option<u64>> {
        let maps = self.peers.iter().find(|p| p.id == peer && p.greeted)?.maps.as_ref()?;
        Some(maps.get(&name.trim().to_ascii_lowercase()).copied())
    }

    /// What `peer` told us of the mod `id` that counts only where a computer player of its is
    /// seated: `None` before it has told them, `Some(None)` when it has no such mod on, else its
    /// digest of it.
    pub fn peer_computer_mod(&self, peer: u8, id: &str) -> Option<Option<[u8; 16]>> {
        let mods = self.peers.iter().find(|p| p.id == peer && p.greeted)?.computers.as_ref()?;
        Some(mods.get(&id.to_lowercase()).copied())
    }

    /// The lobby's password (none, or an empty one: anybody may join).
    pub fn set_password(&mut self, password: Option<&str>) {
        self.password = password.map(|p| crate::clean(p.trim(), 64)).filter(|p| !p.is_empty());
    }

    /// Whether newcomers need a password.
    pub fn locked(&self) -> bool {
        self.password.is_some()
    }

    /// Reserves the local host's display name, which has no remote connection of its own.
    pub fn set_host_name(&mut self, name: &str) {
        let name = crate::clean(name.trim(), 24).to_ascii_lowercase();
        for peer in &mut self.peers {
            if peer.greeted && peer.name.eq_ignore_ascii_case(&name) {
                peer.conn.send_frame(&encode(&Msg::Reject { reason: crate::Refusal::Name }));
                peer.conn.open = false;
            }
        }
        self.host_name = Some(name);
    }

    /// Accepts connections, handles handshakes and returns peer events.
    pub fn poll(&mut self) -> Vec<HostEvent> {
        // Owning the nonblocking listener makes dropping a host release its port at once.
        // Limit accepts per poll so incoming connections cannot monopolize a game frame.
        for _ in 0..32 {
            if self.peers.len() >= MAX_CONNECTIONS { break; }
            let stream = match self.listener.accept() {
                Ok((stream, _)) => stream,
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => break,
                Err(e) => {
                    log::warn!("accept failed: {e}");
                    break;
                }
            };
            // (On from the last one given, round from 254 to 1: 0 is the host's, and 255 the
            // lobby's for a guest not let in yet, who could then never take a seat.)
            let Some(id) = (0..254u16).map(|n| (self.next_peer as u16 - 1 + n) % 254 + 1)
                .map(|n| n as u8).find(|id| !self.roster_peers.contains(id) && !self.peers.iter().any(|p| p.id == *id)) else { continue };
            match Connection::with_budget(stream, self.incoming.clone(), false) {
                Ok(conn) => {
                    self.next_peer = id.wrapping_add(1).max(1);
                    self.peers.push(Peer::new(id, conn));
                }
                Err(e) => log::warn!("connection setup failed: {e}"),
            }
        }
        let mut events = Vec::new();
        // A busy low-numbered peer must not monopolize the bounded game-thread batch.
        if !self.peers.is_empty() { self.peers.rotate_left(1); }
        let mut polled_bytes = 0usize;
        let existing: Vec<u8> = self.peers.iter().filter(|p| p.greeted).map(|p| p.id).collect();
        let mut names: Vec<String> = self.peers.iter().filter(|p| p.greeted).map(|p| p.name.to_ascii_lowercase()).collect();
        if let Some(name) = &self.host_name { names.push(name.clone()); }
        // Players back on a new connection while their old one lingers (name, new peer):
        // only the newest connection per name survives, and any pre-existing one leaves first.
        let mut replaced: Vec<(String, u8)> = Vec::new();
        for p in &mut self.peers {
            if polled_bytes >= MAX_POLL_BYTES { break; }
            if !p.conn.open { continue; }
            if !p.greeted && p.accepted.elapsed() >= HANDSHAKE_TIMEOUT { p.conn.open = false; continue; }
            for msg in p.conn.poll() {
                polled_bytes = polled_bytes.saturating_add(crate::message_memory(&msg));
                if !p.greeted {
                    match msg {
                        Msg::Hello { name, protocol, data_hash, reconnect, password } => {
                            let short = crate::clean(name.trim(), 24);
                            let key = short.to_ascii_lowercase();
                            let returning = self.rejoin.iter().any(|n| n.eq_ignore_ascii_case(&short));
                            // A connected player's own credential: their old connection is dead
                            // (they are back before we noticed it go, including while still arriving).
                            let stale = names.contains(&key) && self.host_name.as_deref() != Some(key.as_str())
                                && reconnect.is_some() && reconnect.as_ref() == self.credentials.get(&key);
                            let reason = if protocol != PROTOCOL {
                                Some(Refusal::Version { host: PROTOCOL, yours: protocol })
                            } else if data_hash != self.data_hash {
                                // (Our mods, for the player to see which of theirs differ.)
                                Some(Refusal::Data { mods: self.mods.clone() })
                            } else if !self.accepting && !returning && !stale {
                                Some(Refusal::Started)
                            } else if returning && (reconnect.is_none() || reconnect.as_ref() != self.credentials.get(&key)) {
                                Some(Refusal::Credential)
                            } else if !returning && !stale && self.password.as_ref().is_some_and(|p| *p != crate::clean(password.trim(), 64)) {
                                Some(Refusal::Password)
                            } else if short.is_empty() || names.contains(&key) && !stale {
                                Some(Refusal::Name)
                            } else {
                                None
                            };
                            if let Some(reason) = reason {
                                p.conn.send_frame(&encode(&Msg::Reject { reason }));
                                p.conn.open = false;
                                break;
                            } else {
                                let token = if returning || stale {
                                    self.credentials.get(&key).copied()
                                } else { ReconnectToken::generate().ok() };
                                let Some(token) = token else { p.conn.open = false; break };
                                self.credentials.insert(key.clone(), token);
                                names.push(key.clone());
                                p.greeted = true;
                                p.conn.welcome();
                                p.name = short;
                                p.conn.send_frame(&encode(&Msg::Welcome { peer: p.id, reconnect: token }));
                                if stale {
                                    replaced.push((key.clone(), p.id));
                                }
                                events.push(HostEvent::Joined(p.id, p.name.clone()));
                            }
                        }
                        _ => { p.conn.open = false; break; }
                    }
                } else if matches!(msg, Msg::Bye) {
                    p.conn.open = false;
                    break;
                } else if let Msg::Pong(n) = msg {
                    if let Some((sent, at)) = p.ping
                        && sent == n
                    {
                        p.rtt = Some(at.elapsed().as_millis().min(u16::MAX as u128) as u16);
                        p.ping = None;
                    }
                } else if let Msg::Portrait(png) = &msg
                    && png.len() > crate::PORTRAIT_BYTES
                {
                    p.conn.open = false;
                    break;
                } else if let Msg::Maps(maps) = msg {
                    // The maps it has: kept for the connection (the lobby asks `peer_map`).
                    if maps.len() > crate::MAX_MAPS || maps.iter().any(|(name, _)| name.len() > crate::MAP_NAME_MAX) {
                        p.conn.open = false;
                        break;
                    }
                    p.maps = Some(maps.into_iter().map(|(name, digest)| (name.trim().to_ascii_lowercase(), digest)).collect());
                } else if let Msg::ComputerPlayers(mods) = msg {
                    // The mods of computer players it has: kept for the connection (the lobby asks
                    // `peer_computer_mod`).
                    if mods.len() > crate::MAX_MODS || mods.iter().any(|(id, _)| id.len() > crate::MOD_TEXT_MAX) {
                        p.conn.open = false;
                        break;
                    }
                    p.computers = Some(mods.into_iter().map(|(id, digest)| (id.to_lowercase(), digest)).collect());
                } else if let Msg::Commands(_) | Msg::Hash { .. } = msg {
                    // (Bounded by the tick they go into, and told to nobody.)
                    events.push(HostEvent::Message(p.id, msg));
                } else if !matches!(msg, Msg::Chat { .. } | Msg::SetSlot { .. } | Msg::SetSpectator(_) | Msg::SetPace { .. } | Msg::TakeSlot(_) | Msg::TakeStart(_) | Msg::Portrait(_)) {
                    p.conn.open = false;
                    break;
                } else if !p.round.take() {
                    if !std::mem::replace(&mut p.round.told, true) {
                        log::warn!("{} sends more than goes round to everyone: the rest is let fall", p.name);
                    }
                } else if let Msg::Chat { text, .. } = msg {
                    events.push(HostEvent::Message(p.id, Msg::Chat { from: p.name.clone(), text: crate::clean_chat(&text) }));
                } else {
                    events.push(HostEvent::Message(p.id, msg));
                }
            }
        }
        let mut winners: BTreeMap<String, u8> = BTreeMap::new();
        for (key, new) in replaced {
            winners.insert(key, new);
        }
        for (key, winner) in winners {
            let mut old_existing = Vec::new();
            let mut superseded_new = Vec::new();
            let mut i = 0;
            while i < self.peers.len() {
                if self.peers[i].greeted && self.peers[i].id != winner && self.peers[i].name.eq_ignore_ascii_case(&key) {
                    let old = self.peers.remove(i);
                    shutdown_socket(&old.conn.socket);
                    if existing.contains(&old.id) {
                        old_existing.push((old.id, old.name));
                    } else {
                        superseded_new.push(old.id);
                    }
                } else {
                    i += 1;
                }
            }
            if !superseded_new.is_empty() {
                events.retain(|ev| !matches!(ev, HostEvent::Joined(id, _) | HostEvent::Message(id, _) if superseded_new.contains(id)));
            }
            if let Some(at) = events.iter().position(|ev| matches!(ev, HostEvent::Joined(id, _) if *id == winner)) {
                for (old_id, old_name) in old_existing.into_iter().rev() {
                    events.insert(at, HostEvent::Left(old_id, old_name));
                }
            } else {
                for (old_id, old_name) in old_existing {
                    events.push(HostEvent::Left(old_id, old_name));
                }
            }
        }
        self.peers.retain(|p| {
            if !p.conn.open && p.greeted {
                events.push(HostEvent::Left(p.id, p.name.clone()));
            }
            p.conn.open
        });
        if self.accepting {
            self.credentials.retain(|name, _| self.peers.iter().any(|p| p.greeted && p.name.eq_ignore_ascii_case(name)));
        }
        // Every peer's round trip, measured and shared every PING_INTERVAL: a ping still
        // unanswered counts as at least as long as it has been out (a peer gone quiet shows it).
        if self.pinged.elapsed() >= crate::PING_INTERVAL {
            self.pinged = Instant::now();
            self.ping_number = self.ping_number.wrapping_add(1);
            let n = self.ping_number;
            for p in self.peers.iter_mut().filter(|p| p.greeted && p.conn.open) {
                if let Some((_, at)) = p.ping {
                    let waited = at.elapsed().as_millis().min(u16::MAX as u128) as u16;
                    p.rtt = Some(p.rtt.unwrap_or(0).max(waited));
                } else {
                    p.ping = Some((n, Instant::now()));
                }
                p.conn.send_frame(&encode(&Msg::Ping(n)));
            }
            let table = Msg::Pings(self.pings());
            self.broadcast(&table);
        }
        events
    }

    /// Everyone's round trip to us, milliseconds: ours 0, a peer's as last measured (those
    /// not measured yet left out).
    pub fn pings(&self) -> Vec<(u8, u16)> {
        std::iter::once((0, 0)).chain(self.peers.iter().filter(|p| p.greeted).filter_map(|p| p.rtt.map(|ms| (p.id, ms)))).collect()
    }

    /// Sends to every welcomed peer.
    pub fn broadcast(&mut self, msg: &Msg) {
        self.broadcast_where(msg, |_| true);
    }

    pub(crate) fn broadcast_where(&mut self, msg: &Msg, mut include: impl FnMut(u8) -> bool) {
        let frame = encode(msg);
        for p in self.peers.iter_mut().filter(|p| p.greeted && include(p.id)) {
            p.conn.send_frame(&frame);
        }
    }

    /// Waits, at most `timeout`, for what was sent to everyone to be written (the program
    /// closing just after a goodbye).
    pub fn drain(&self, timeout: Duration) {
        wait_until(timeout, || self.peers.iter().all(|p| p.conn.written()));
    }

    /// Closes a peer's connection; it leaves on the next poll.
    pub fn kick(&mut self, peer: u8) {
        if let Some(p) = self.peers.iter_mut().find(|p| p.id == peer) {
            p.conn.send_frame(&encode(&Msg::Bye));
            p.conn.open = false;
        }
    }

    pub fn send_to(&mut self, peer: u8, msg: &Msg) {
        let frame = encode(msg);
        if let Some(p) = self.peers.iter_mut().find(|p| p.id == peer && p.greeted) {
            p.conn.send_frame(&frame);
        }
    }

    /// Offers a resumable transfer without disconnecting a peer whose queue is full.
    pub(crate) fn try_send_to(&mut self, peer: u8, msg: &Msg) -> io::Result<()> {
        let p = self.peers.iter_mut().find(|p| p.id == peer && p.greeted)
            .ok_or_else(|| io::Error::from(io::ErrorKind::NotConnected))?;
        let frame = encode(msg);
        // Leave room for ordinary broadcasts while history is waiting for the network.
        // An individual tick larger than BATCH_BYTES may still travel alone.
        let transfer_limit = (2 * crate::BATCH_BYTES as usize).max(frame.len());
        if p.conn.queued.load(Ordering::Relaxed).saturating_add(frame.len()) > transfer_limit {
            return Err(io::ErrorKind::WouldBlock.into());
        }
        p.conn.try_send_frame(&frame)
    }

    /// Welcomed peers: (id, name).
    pub fn peers(&self) -> Vec<(u8, String)> {
        self.peers.iter().filter(|p| p.greeted).map(|p| (p.id, p.name.clone())).collect()
    }

    pub(crate) fn forget_rejoin(&mut self, name: &str) {
        self.rejoin.retain(|n| !n.eq_ignore_ascii_case(name));
        self.credentials.remove(&name.to_ascii_lowercase());
    }

    pub(crate) fn clear_rejoin(&mut self) {
        // (Those still here keep their credentials: the next battle's rejoining needs them.)
        let here: std::collections::BTreeSet<String> = self.peers.iter().filter(|p| p.greeted).map(|p| p.name.to_ascii_lowercase()).collect();
        self.credentials.retain(|name, _| here.contains(name));
        self.rejoin.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Role, Session, StartInfo};
    use std::time::Instant;
    use ta_sim::Command;

    fn connection() -> (Connection, TcpStream) {
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let stream = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        let (peer, _) = listener.accept().unwrap();
        (Connection::new(stream).unwrap(), peer)
    }

    fn start() -> StartInfo {
        let slot = |peer| crate::LobbySlot { kind: crate::SlotKind::Human { peer, name: format!("Player{peer}") }, side: "ARM".into(), color: peer, team: peer, ready: true, start: None };
        StartInfo { map: "Test".into(), seed: 1, slots: vec![slot(0), slot(1)], rules: Default::default(), spectators: Vec::new() }
    }

    fn client_with(messages: Vec<Msg>) -> (Client, TcpStream) {
        let (conn, peer) = connection();
        (Client { peer: Some(1), pending: messages.into(), ..Client::over(conn) }, peer)
    }

    #[test]
    fn start_handoff_keeps_ticks_and_pace_from_the_same_read() {
        let command = Command::Resign { player: 1 };
        let (mut client, _peer) = client_with(vec![
            Msg::Start(start()),
            Msg::Tick { tick: 1, commands: vec![command.clone()] },
            Msg::Pace { paused: true, speed: 200, by: "Host".into() },
        ]);
        let lobby = client.poll();
        assert!(matches!(lobby.as_slice(), [Msg::Start(_)]));
        let mut session = Session::client(client, 1);
        session.poll();
        assert_eq!(session.take_tick(1), Some(vec![command]));
        assert!(session.paused);
        assert_eq!(session.speed, 200);
    }

    /// What the tick to come holds is told before it is taken, as far as it is known: the bundle once it
    /// has come (a returning player's from the history too), at the host the orders collected so far.
    #[test]
    fn a_ticks_orders_are_told_before_it_is_taken() {
        let of = |player| Command::Resign { player };
        let tick = |tick, commands| Msg::Tick { tick, commands };
        let (mut client, _peer) = client_with(vec![Msg::Start(start()), tick(1, vec![of(1)]), tick(2, vec![]), tick(3, vec![of(0)])]);
        client.poll();
        let mut session = Session::client(client, 1);
        session.poll();
        assert_eq!(session.coming(1), [of(1)]);
        assert_eq!(session.take_tick(1), Some(vec![of(1)]), "still there to be taken");
        assert!(session.coming(2).is_empty());
        assert_eq!(session.coming(3), [of(0)]);
        assert!(session.coming(4).is_empty(), "not come yet");

        let (mut client, _peer) = client_with(vec![
            Msg::History(vec![(2, vec![of(1)])]),
            Msg::Resume { start: start(), player: 1, upto: 3, history: vec![], paused: false, speed: 100 },
            tick(4, vec![of(0)]),
        ]);
        let Some(Msg::Resume { player, upto, history, paused, speed, .. }) = client.poll().into_iter().next() else { panic!("expected resume") };
        let mut session = Session::resumed(client, player, upto, history, paused, speed);
        session.poll();
        for (at, orders) in [(1, vec![]), (2, vec![of(1)]), (3, vec![]), (4, vec![of(0)])] {
            assert_eq!(session.coming(at), orders, "tick {at}");
            assert_eq!(session.take_tick(at), Some(orders));
        }

        let mut session = Session::host(Host::bind(0, 1).unwrap(), &start());
        assert!(session.coming(1).is_empty());
        let order = Command::SetStates { player: 0, units: Vec::new(), fire: Some(1), movement: None };
        session.submit(order.clone());
        assert_eq!(session.coming(1), [order.clone()], "not sealed yet");
        assert!(session.coming(2).is_empty());
        session.produce_tick();
        session.submit(of(0));
        assert_eq!((session.coming(1), session.coming(2)), (&[order][..], &[of(0)][..]));
    }

    #[test]
    fn resume_handoff_keeps_history_and_following_live_ticks() {
        let command = Command::Resign { player: 1 };
        let (mut client, _peer) = client_with(vec![
            Msg::History(vec![(1, vec![command.clone()])]),
            Msg::Resume { start: start(), player: 1, upto: 2, history: vec![], paused: false, speed: 100 },
            Msg::Tick { tick: 3, commands: vec![command.clone()] },
            Msg::Pace { paused: true, speed: 50, by: "Host".into() },
        ]);
        let mut messages = client.poll().into_iter();
        let Msg::Resume { player, upto, history, paused, speed, .. } = messages.next().unwrap() else { panic!("expected resume") };
        assert!(messages.next().is_none());
        let mut session = Session::resumed(client, player, upto, history, paused, speed);
        session.poll();
        assert_eq!(session.take_tick(1), Some(vec![command.clone()]));
        assert_eq!(session.take_tick(2), Some(vec![]));
        assert_eq!(session.take_tick(3), Some(vec![command]));
        assert!(session.paused);
        assert_eq!(session.speed, 50);
    }

    #[test]
    fn dropping_an_idle_host_releases_its_port_immediately() {
        let host = Host::bind(0, 1).unwrap();
        let port = host.port;
        drop(host);
        let _next = TcpListener::bind((Ipv4Addr::LOCALHOST, port)).expect("dropping the host must close its listener without another connection");
    }

    #[test]
    fn a_peer_that_stops_reading_cannot_block_the_game_thread() {
        let (mut conn, _peer) = connection();
        let frame: Arc<[u8]> = vec![0u8; 1 << 20].into();
        let started = Instant::now();
        for _ in 0..512 {
            conn.send_frame(&frame);
            if conn.failed.load(Ordering::Acquire) {
                break;
            }
        }
        // (Each frame waited for would take the writer's ten seconds.)
        assert!(started.elapsed() < crate::PATIENCE, "outbound backpressure must never wait on socket writes");
        assert!(conn.failed.load(Ordering::Acquire), "a nonreading peer must be dropped once its queue is full");
        assert!(conn.queued.load(Ordering::Relaxed) <= MAX_QUEUED_BYTES);
    }

    /// The writer's timeout is for a peer that takes nothing any more, not for a frame that takes
    /// long: it hands the socket small pieces, each of which may take that long. (Windows waits for
    /// all it is handed: a megabyte over a slow uplink in one timed out as it went.)
    #[test]
    fn a_large_frame_is_written_a_piece_at_a_time() {
        struct Pieces(Vec<Vec<u8>>);
        impl Write for Pieces {
            fn write(&mut self, piece: &[u8]) -> io::Result<usize> {
                self.0.push(piece.to_vec());
                Ok(piece.len())
            }
            fn flush(&mut self) -> io::Result<()> { Ok(()) }
        }
        let frame = encode(&Msg::Portrait((0..crate::BATCH_BYTES).map(|i| i as u8).collect()));
        let mut pieces = Pieces(Vec::new());
        write_frame(&mut pieces, &frame).unwrap();
        assert!(pieces.0.iter().all(|piece| piece.len() <= WRITE_PIECE));
        assert_eq!(pieces.0.concat(), &frame[..], "all of it, in order");
        // A 16 KiB a second uplink, the slowest the reader's own limit allows for, is far from it.
        assert!(WRITE_TIMEOUT.as_secs() * MIN_FRAME_RATE >= 10 * WRITE_PIECE as u64);
    }

    /// A host gone without a word (no power, no network) closes no connection: the silence itself
    /// has to tell. Not so soon where the host may be busy (its battle loading, its menus after one),
    /// and never by our own pauses.
    #[test]
    fn a_host_gone_quiet_is_taken_as_lost_later_where_it_may_be_busy() {
        fn quiet_for(session: &mut Session, time: Duration) -> bool {
            let Role::Client(client) = &mut session.role else { unreachable!() };
            client.quiet = time;
            session.poll();
            session.host_lost
        }
        let begin = || {
            let (mut client, peer) = client_with(vec![Msg::Start(start())]);
            client.poll();
            (Session::client(client, 1), peer)
        };
        let hear = |session: &mut Session, peer: &mut TcpStream, msg: Msg| {
            peer.write_all(&encode(&msg)).unwrap();
            let Role::Client(client) = &mut session.role else { unreachable!() };
            client.quiet = crate::HOST_SILENT / 2;
            let deadline = Instant::now() + crate::PATIENCE;
            loop {
                session.poll();
                let Role::Client(client) = &mut session.role else { unreachable!() };
                if client.quiet.is_zero() { break; }
                client.quiet = crate::HOST_SILENT / 2;
                assert!(Instant::now() < deadline, "the host's word never came");
                thread::sleep(Duration::from_millis(1));
            }
        };
        // Before the battle's first tick it may be loading still, its pings coming now and then.
        let (mut session, mut peer) = begin();
        hear(&mut session, &mut peer, Msg::Ping(1));
        assert!(!quiet_for(&mut session, crate::HOST_SILENT));
        assert!(quiet_for(&mut session, crate::HOST_BUSY));
        assert!(session.link_failed, "a failed connection, to come back from");
        // In the battle: sooner.
        let (mut session, mut peer) = begin();
        hear(&mut session, &mut peer, Msg::Tick { tick: 1, commands: Vec::new() });
        assert!(!quiet_for(&mut session, crate::HOST_SILENT / 2));
        assert!(quiet_for(&mut session, crate::HOST_SILENT));
        // Gone back to its lobby after the battle: its menus may be loading (nothing was read or sent
        // meanwhile up to 1.2.0), and the result screens still open here are not to say it is lost.
        let (mut session, mut peer) = begin();
        hear(&mut session, &mut peer, Msg::Rematch(crate::Lobby::default()));
        assert!(session.rematch);
        assert!(!quiet_for(&mut session, crate::HOST_SILENT));
        assert!(quiet_for(&mut session, crate::HOST_BUSY));
        // In its lobby, no battle begun: the same.
        let (mut client, _peer) = client_with(Vec::new());
        (client.quiet, client.begun) = (crate::HOST_SILENT, true);
        client.poll();
        assert!(client.is_connected());
        client.quiet = crate::HOST_BUSY;
        client.poll();
        assert!(!client.is_connected(), "a guest does not sit in a dead lobby for ever");
        // Our own computer asleep for ten minutes: a second of it, at most, is held against the host.
        let (mut client, _peer) = client_with(Vec::new());
        if let Some(before) = Instant::now().checked_sub(Duration::from_secs(600)) {
            client.looked = before;
            client.poll();
            assert!(client.quiet <= Duration::from_secs(1) && client.is_connected());
        }
    }

    /// The host is waited for like anyone else, only that it cannot say so: once its ticks have not
    /// come for a while, none is left to play, and the battle neither is paused nor waits for another.
    #[test]
    fn a_host_whose_ticks_do_not_come_is_waited_for() {
        let (mut client, _peer) = client_with(vec![Msg::Start(start())]);
        client.poll();
        let mut session = Session::client(client, 1);
        // (Whether it is waited for once `messages` have come, and when nothing more does for a while.)
        let mut after = |messages: Vec<Msg>, played: Option<u64>| {
            let Role::Client(client) = &mut session.role else { unreachable!() };
            client.pending.extend(messages);
            client.still = crate::HOST_WAITED;
            session.poll();
            assert!(played.is_none_or(|tick| session.take_tick(tick).is_some()));
            let at_once = session.waiting_for_host();
            let Role::Client(client) = &mut session.role else { unreachable!() };
            client.still = crate::HOST_WAITED;
            session.waiting_secs();
            assert_eq!(session.waiting_since.is_some(), session.waiting_for_host() || !session.waiting_for.is_empty(), "a wait is timed");
            (at_once, session.waiting_for_host())
        };
        let tick = |tick| Msg::Tick { tick, commands: Vec::new() };
        let pace = |paused| Msg::Pace { paused, speed: 100, by: "Ann".into() };
        assert_eq!(after(vec![], None), (true, true), "it loads the battle still");
        assert_eq!(after(vec![tick(1), tick(2)], Some(1)), (false, false), "a tick is left to play");
        assert_eq!(after(vec![], Some(2)), (true, true), "none is, and none comes");
        assert_eq!(after(vec![pace(true)], None), (false, false), "paused, for as long as they like");
        assert_eq!(after(vec![pace(false)], None), (false, true), "the ticks have yet to come again");
        assert_eq!(after(vec![Msg::Waiting(vec!["Ann".into()])], None), (false, false), "someone else is waited for");
        assert_eq!(after(vec![Msg::Waiting(Vec::new())], None), (false, true));
        assert_eq!(after(vec![Msg::Rematch(crate::Lobby::default())], None), (false, false), "the battle is over");
        // Back in a battle, the ticks played without us still to catch up with: it is us who are behind.
        let (mut client, _peer) = client_with(vec![Msg::Start(start())]);
        client.poll();
        client.still = crate::HOST_WAITED;
        let mut session = Session::resumed(client, 1, 1, Vec::new(), false, 100);
        assert!(!session.waiting_for_host());
        assert!(session.take_tick(1).is_some());
        assert!(session.waiting_for_host());
    }

    #[test]
    fn what_goes_round_is_as_much_as_a_player_sends_and_no_flood() {
        let mut round = Allowance::new();
        assert!((0..ROUND_AT_ONCE).all(|_| round.take()), "a burst of choices");
        // (Whatever this machine took over them.)
        round.left = 0;
        round.since = Instant::now();
        assert!(!round.take());
        if let Some(before) = Instant::now().checked_sub(Duration::from_secs(2)) {
            (round.left, round.since) = (0, before);
            assert!((0..2 * ROUND_A_SECOND).all(|_| round.take()), "two seconds' worth");
        }
        if let Some(before) = Instant::now().checked_sub(Duration::from_secs(600)) {
            (round.left, round.since) = (0, before);
            round.take();
            assert!(round.left < ROUND_AT_ONCE, "no more saved up than that");
        }
    }

    #[test]
    fn dropping_a_connection_delivers_its_final_frame() {
        let (mut conn, mut peer) = connection();
        peer.set_read_timeout(Some(crate::PATIENCE)).unwrap();
        let expected = encode(&Msg::Reject { reason: crate::Refusal::Data { mods: vec![crate::NetMod { id: "escalation".into(), name: "TA: Escalation".into(), version: "10.2".into(), digest: [7; 16], data: true }] } });
        conn.send_frame(&expected);
        drop(conn);
        let mut received = vec![0; expected.len()];
        peer.read_exact(&mut received).unwrap();
        assert_eq!(&received[..], &expected[..]);
        assert_eq!(peer.read(&mut [0u8; 1]).unwrap(), 0, "the writer closes the socket after draining");
    }

    #[test]
    fn receiving_eof_closes_the_writer_while_the_connection_is_retained() {
        let (mut conn, mut peer) = connection();
        // macOS may reject socket option changes after both halves have closed.
        peer.set_read_timeout(Some(crate::PATIENCE)).unwrap();
        peer.shutdown(std::net::Shutdown::Write).unwrap();
        let started = Instant::now();
        while conn.open && started.elapsed() < crate::PATIENCE {
            conn.poll();
            thread::sleep(Duration::from_millis(1));
        }
        assert!(!conn.open && conn.outgoing.is_none());
        assert_eq!(peer.read(&mut [0u8; 1]).unwrap(), 0);
    }

    #[test]
    fn shutdown_closes_writes_when_the_read_half_is_already_closed() {
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let stream = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        let (mut peer, _) = listener.accept().unwrap();
        peer.set_read_timeout(Some(crate::PATIENCE)).unwrap();
        stream.shutdown(std::net::Shutdown::Read).unwrap();
        shutdown_socket(&stream);
        shutdown_socket(&stream); // Closing an already-closed half remains harmless.
        assert_eq!(peer.read(&mut [0u8; 1]).unwrap(), 0, "the peer sees EOF while the socket handle is retained");
        drop(stream);
    }

    /// The connection a peer that has just connected has on `listener`, the host's, which never
    /// waits (`Host::bind`): on a busy machine it is not there yet the moment `connect` returns
    /// (a GitHub macOS runner's accept said WouldBlock, the 1.0.7 release run).
    fn accept_waiting(listener: &TcpListener) -> TcpStream {
        let deadline = Instant::now() + crate::PATIENCE;
        loop {
            match listener.accept() {
                Ok((socket, _)) => return socket,
                Err(e) if e.kind() == io::ErrorKind::WouldBlock && Instant::now() < deadline => thread::sleep(Duration::from_millis(2)),
                Err(e) => panic!("no connection to accept: {e}"),
            }
        }
    }

    /// A one-frame writer queue drained explicitly by the test, so backpressure is
    /// deterministic and requires neither a huge history nor a slow loopback socket.
    struct ResumeTest {
        session: Session,
        incoming: SyncSender<Incoming>,
        frames: Receiver<Arc<[u8]>>,
        queued: Arc<AtomicUsize>,
        _peer: TcpStream,
    }

    impl ResumeTest {
        fn new() -> Self {
            use crate::{LobbySlot, SlotKind};
            let mut host = Host::bind(0, 1).unwrap();
            let peer = TcpStream::connect(("127.0.0.1", host.port)).unwrap();
            let socket = accept_waiting(&host.listener);
            let (incoming, rx) = mpsc::sync_channel(8);
            let (outgoing, frames) = mpsc::sync_channel(1);
            let queued = Arc::new(AtomicUsize::new(0));
            let conn = Connection { socket, outgoing: Some(outgoing), queued: queued.clone(), failed: Arc::new(AtomicBool::new(false)), rx, incoming: Arc::new(AtomicUsize::new(0)), pending: None, open: true, welcomed: Arc::new(AtomicBool::new(true)) };
            host.peers.push(Peer::new(2, conn));
            host.accepting = false;
            host.rejoin.push("Guest".into());
            let token = ReconnectToken::generate().unwrap();
            host.credentials.insert("guest".into(), token);
            let slot = |peer, name: &str| LobbySlot { kind: SlotKind::Human { peer, name: name.into() }, side: "ARM".into(), color: peer, team: peer, ready: true, start: None };
            let start = StartInfo { slots: vec![slot(0, "Host"), slot(1, "Guest")], ..start() };
            let mut session = Session::host(host, &start);
            session.peer_players.remove(&1);
            session.peer_ticks.remove(&1);
            session.absent.push(("Guest".into(), 1, Instant::now()));
            // Each tick is a little over half a batch; the whole history cannot fit in
            // the one-frame queue. No peers are greeted yet, so these are just history.
            for generation in 1..=5 {
                session.submit(Command::Order {
                    player: 0,
                    units: (0..70_000).map(|slot| ta_sim::UnitId { slot, generation }).collect(),
                    order: ta_sim::Order::Stop, queue: false,
                });
                session.produce_tick();
            }
            incoming.send(Incoming::test(Some(Msg::Hello { name: "Guest".into(), protocol: PROTOCOL, data_hash: 1, reconnect: Some(token), password: String::new() }))).unwrap();
            Self { session, incoming, frames, queued, _peer: peer }
        }

        fn take(&self) -> Msg {
            let frame = self.frames.try_recv().expect("one accepted frame");
            self.queued.fetch_sub(frame.len(), Ordering::Relaxed);
            bincode::deserialize(&frame[4..]).unwrap()
        }
    }

    #[test]
    fn resume_retries_a_small_queue_and_includes_ticks_produced_during_transfer() {
        let mut test = ResumeTest::new();
        test.session.poll();
        assert_eq!(test.session.resuming[&2].next_history, 0, "Welcome occupies the queue");
        test.session.poll();
        assert_eq!(test.session.resuming[&2].next_history, 0, "a blocked send does not advance");
        assert!(matches!(test.take(), Msg::Welcome { peer: 2, .. }));
        let mut history = Vec::new();
        let mut resume = None;
        for _ in 0..10 {
            test.session.poll();
            if history.is_empty() {
                test.session.submit(Command::SetStates { player: 0, units: Vec::new(), fire: Some(1), movement: None });
                test.session.produce_tick();
                test.session.produce_tick(); // an empty tick must also count toward upto
                test.session.paused = true;
                test.session.speed = 200;
            }
            // Leave the accepted frame queued for another poll to force another retry.
            test.session.poll();
            match test.take() {
                Msg::History(part) => history.extend(part),
                Msg::Resume { upto, history: last, player, paused, speed, .. } => {
                    history.extend(last);
                    resume = Some((upto, player, paused, speed));
                    break;
                }
                other => panic!("live ticks must wait until after Resume: {other:?}"),
            }
        }
        assert_eq!(resume, Some((7, 1, true, 200)));
        assert_eq!(history, test.session.history, "every command appears once and in order");
        assert!(test.session.resuming.is_empty());
        let Role::Host(host) = &test.session.role else { unreachable!() };
        assert!(host.peers[0].conn.open, "temporary backpressure must not disconnect the peer");
        test.session.produce_tick();
        assert!(matches!(test.take(), Msg::Tick { tick: 8, .. }));
    }

    #[test]
    fn disconnecting_during_resume_discards_the_transfer_cursor() {
        let mut test = ResumeTest::new();
        test.session.poll();
        assert!(test.session.resuming.contains_key(&2));
        test.incoming.send(Incoming::test(None)).unwrap();
        test.session.poll();
        assert!(test.session.resuming.is_empty());
        assert_eq!(test.session.departed, ["Guest"]);
        assert!(matches!(test.take(), Msg::Welcome { .. }));
        assert!(matches!(test.frames.try_recv(), Err(mpsc::TryRecvError::Disconnected)));
    }

    #[test]
    fn a_sender_cannot_build_an_unbounded_unread_queue() {
        let (mut conn, mut peer) = connection();
        let frame = encode(&Msg::Bye);
        let flood = frame.repeat(MAX_INCOMING_FRAMES + 1);
        peer.write_all(&flood).unwrap(); // less than 20 KiB, with no large-allocation repro
        let deadline = Instant::now() + crate::PATIENCE;
        while !conn.failed.load(Ordering::Acquire) && Instant::now() < deadline { thread::sleep(Duration::from_millis(1)); }
        assert!(conn.failed.load(Ordering::Acquire));
        assert!(conn.incoming.load(Ordering::Relaxed) <= MAX_INCOMING_BYTES);
        assert!(conn.poll().len() <= MAX_POLL_MESSAGES);
        let budget = conn.incoming.clone();
        drop(conn);
        assert_eq!(budget.load(Ordering::Relaxed), 0, "dropping an unread queue releases all its charges");
    }

    /// A large frame comes as fast as the link lets it: a returning player's history part over
    /// a host's slow uplink took longer than ten seconds, and was cut off as a dribbler's was,
    /// every time. One dribbling its bytes is still cut off.
    #[test]
    fn a_slow_link_delivers_a_large_frame_and_a_dribbler_is_still_cut_off() {
        // (A history part has more than a minute, a frame of a hello's size fourteen seconds.)
        assert!(frame_time(crate::BATCH_BYTES as usize) > Duration::from_secs(60));
        assert!(frame_time(MAX_HELLO_FRAME) <= Duration::from_secs(14));
        let (mut slow, mut writer) = connection();
        let (mut dribbled, mut dribbler) = connection();
        let portrait = vec![7u8; crate::BATCH_BYTES as usize];
        let frame = encode(&Msg::Portrait(portrait.clone()));
        // A megabyte over eleven seconds (longer on a busy machine: it has more than a minute).
        let sender = thread::spawn(move || {
            for chunk in frame.chunks(frame.len().div_ceil(48)) {
                writer.write_all(chunk).unwrap();
                thread::sleep(Duration::from_millis(230));
            }
            writer
        });
        // Two kilobytes announced, a byte every quarter of a second.
        let stop = Arc::new(AtomicBool::new(false));
        let dripping = stop.clone();
        let drip = thread::spawn(move || {
            dribbler.write_all(&2048u32.to_le_bytes()).unwrap();
            while !dripping.load(Ordering::Acquire) && dribbler.write_all(&[0]).is_ok() {
                thread::sleep(Duration::from_millis(250));
            }
        });
        let started = Instant::now();
        let mut delivered = Vec::new();
        let mut dribbler_cut = None;
        while (delivered.is_empty() || dribbler_cut.is_none()) && started.elapsed() < crate::PATIENCE {
            delivered.extend(slow.poll());
            assert!(slow.open, "the slow link was cut off after {:?}", started.elapsed());
            assert!(dribbled.poll().is_empty(), "the dribbled frame never comes");
            dribbler_cut = dribbler_cut.or((!dribbled.open).then(|| started.elapsed()));
            thread::sleep(Duration::from_millis(20));
        }
        stop.store(true, Ordering::Release);
        drip.join().unwrap();
        let _writer = sender.join().unwrap();
        assert!(matches!(delivered.as_slice(), [Msg::Portrait(png)] if *png == portrait), "the slow frame comes whole");
        assert!(dribbler_cut.is_some(), "the dribbler is cut off");
    }

    #[test]
    fn malformed_frames_and_trailing_bytes_are_rejected() {
        let mut frame = bincode::serialize(&Msg::Bye).unwrap();
        frame.push(0);
        assert!(decode(&frame).is_err());
        // Commands vector claims an impossible length, but supplies no commands.
        let mut frame = bincode::serialize(&Msg::Commands(Vec::new())).unwrap();
        frame[4..12].copy_from_slice(&u64::MAX.to_le_bytes());
        assert!(decode(&frame).is_err());
    }

    #[test]
    fn rejected_handshake_cannot_be_followed_by_a_valid_one_in_the_same_read() {
        let mut test = ResumeTest::new();
        let Role::Host(host) = &mut test.session.role else { unreachable!() };
        let peer = &mut host.peers[0];
        // Discard the valid fixture hello, then supply a rejection followed by a valid hello.
        let valid = peer.conn.rx.try_recv().unwrap();
        test.incoming.send(Incoming::test(Some(Msg::Hello { name: "Guest".into(), protocol: 0, data_hash: 1, reconnect: None, password: String::new() }))).unwrap();
        test.incoming.send(valid).unwrap();
        assert!(host.poll().iter().all(|e| !matches!(e, HostEvent::Joined(..))));
        assert!(host.peers.is_empty());
        assert!(matches!(test.take(), Msg::Reject { .. }));
    }

    #[test]
    fn idle_handshakes_expire_without_consuming_a_peer_slot_forever() {
        let mut test = ResumeTest::new();
        let Role::Host(host) = &mut test.session.role else { unreachable!() };
        host.peers[0].accepted = Instant::now() - HANDSHAKE_TIMEOUT;
        assert!(host.poll().is_empty());
        assert!(host.peers.is_empty());
    }

    #[test]
    fn resume_rejects_invalid_order_overflow_and_excess_accumulated_history() {
        for history in [vec![(0, vec![])], vec![(2, vec![]), (1, vec![])], vec![(1, vec![]), (1, vec![])]] {
            let (mut client, _peer) = client_with(vec![Msg::History(history)]);
            assert!(client.poll().is_empty());
            assert!(!client.is_connected());
        }
        let (mut client, _peer) = client_with(vec![Msg::Resume { start: start(), player: 1, upto: u64::MAX, history: vec![], paused: false, speed: 100 }]);
        assert!(client.poll().is_empty());
        assert!(!client.is_connected());
        let (mut client, _peer) = client_with(vec![Msg::History(vec![(1, vec![Command::Resign { player: 1 }])])]);
        client.history_bytes = MAX_HISTORY_BYTES;
        assert!(client.poll().is_empty());
        assert!(!client.is_connected());
    }

    #[test]
    fn reconnect_tokens_are_random_and_debug_redacted() {
        let first = ReconnectToken::generate().unwrap();
        let second = ReconnectToken::generate().unwrap();
        assert_ne!(first, second);
        assert_eq!(format!("{first:?}"), "ReconnectToken([redacted])");
        assert!(format!("{:?}", Msg::Welcome { peer: 1, reconnect: first }).contains("[redacted]"));
    }

    #[test]
    fn connection_slots_are_bounded_and_timed_out_slots_can_be_reused() {
        let mut host = Host::bind(0, 1).unwrap();
        // (None of them timed out by a busy machine taking its time over the test, and a connection
        // is there to accept a moment after it is made: `accept_waiting`.)
        let poll = |host: &mut Host| {
            for peer in &mut host.peers { peer.accepted = Instant::now(); }
            host.poll();
        };
        let poll_until = |host: &mut Host, peers: usize| {
            let deadline = Instant::now() + crate::PATIENCE;
            while host.peers.len() != peers {
                assert!(Instant::now() < deadline, "{} connections, not {peers}", host.peers.len());
                poll(host);
                thread::sleep(Duration::from_millis(1));
            }
        };
        let mut sockets = Vec::new();
        for n in 1..=MAX_CONNECTIONS {
            sockets.push(TcpStream::connect(("127.0.0.1", host.port)).unwrap());
            poll_until(&mut host, n);
        }
        sockets.push(TcpStream::connect(("127.0.0.1", host.port)).unwrap());
        for _ in 0..10 {
            poll(&mut host);
            assert_eq!(host.peers.len(), MAX_CONNECTIONS, "one more waits");
        }
        host.peers[0].accepted = Instant::now() - HANDSHAKE_TIMEOUT;
        host.poll();
        assert_eq!(host.peers.len(), MAX_CONNECTIONS - 1);
        poll_until(&mut host, MAX_CONNECTIONS);
    }

    /// Peer numbers go round past every connection that ever came (failed ones too), short of
    /// 255: the lobby's own for a guest not let in yet, who has no seat to take or leave.
    #[test]
    fn peer_numbers_go_round_short_of_255() {
        let mut host = Host::bind(0, 1).unwrap();
        host.next_peer = 254;
        let mut sockets = Vec::new();
        let mut ids = Vec::new();
        for _ in 0..2 {
            sockets.push(TcpStream::connect(("127.0.0.1", host.port)).unwrap());
            let deadline = Instant::now() + crate::PATIENCE;
            while host.peers.len() < sockets.len() && Instant::now() < deadline {
                host.poll();
                thread::sleep(Duration::from_millis(2));
            }
            let new = host.peers.iter().map(|p| p.id).find(|id| !ids.contains(id));
            ids.push(new.expect("the connection is taken"));
        }
        assert_eq!(ids, [254, 1]);
    }

    #[test]
    fn exhausting_host_history_disables_rejoin_without_stopping_live_ticks() {
        let mut test = ResumeTest::new();
        test.session.poll();
        assert!(matches!(test.take(), Msg::Welcome { .. }));
        test.session.history_bytes = MAX_HISTORY_BYTES;
        test.session.submit(Command::Resign { player: 0 });
        test.session.produce_tick();
        assert!(!test.session.reconnect_available);
        assert!(test.session.history.is_empty() && test.session.resuming.is_empty());
        assert_eq!(test.session.notices.last(), Some(&crate::Notice::ReconnectLimit));
        assert!(matches!(test.take(), Msg::ReconnectUnavailable));
        test.session.poll();
        let Role::Host(host) = &test.session.role else { unreachable!() };
        assert!(host.rejoin.is_empty(), "a later departure cannot reenable incomplete history");
        test.session.produce_tick();
        assert_eq!(test.session.take_tick(7), Some(vec![]), "the active match continues");
    }

    #[test]
    fn connection_drains_queued_messages_before_closing_after_failure() {
        let (mut client, _peer) = client_with(vec![Msg::Reject { reason: Refusal::Password }]);
        // Simulate read_loop setting `failed = true` right after queueing Reject + EOF.
        client.conn.failed.store(true, Ordering::Release);
        assert!(client.is_connected(), "connection stays open until queued messages are polled");
        client.wait_for_answer(Duration::from_millis(200)).unwrap();
        assert_eq!(client.rejected, Some(Refusal::Password));

        // Simulate a message arriving between the poll loop observing Empty and the `failed` re-check.
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let socket = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        let _accepted = listener.accept().unwrap();
        let (tx, rx) = mpsc::sync_channel(4);
        let (out_tx, _out_rx) = mpsc::sync_channel(4);
        tx.send(Incoming::test(Some(Msg::Reject { reason: Refusal::Started }))).unwrap();
        let mut conn = Connection {
            socket,
            outgoing: Some(out_tx),
            queued: Arc::new(AtomicUsize::new(0)),
            failed: Arc::new(AtomicBool::new(true)),
            rx,
            incoming: Arc::new(AtomicUsize::new(0)),
            pending: None,
            open: true,
            welcomed: Arc::new(AtomicBool::new(false)),
        };
        conn.close_if_failed();
        assert!(conn.open, "deferred final message must keep connection open");
        assert!(matches!(conn.poll().as_slice(), [Msg::Reject { reason: Refusal::Started }]));
        assert!(!conn.open, "connection must close once deferred message is drained");
    }

    #[test]
    fn multiple_stale_reconnects_in_one_poll_and_arriving_stale_reconnect_stay_consistent() {
        let mut host = Host::bind(0, 1).unwrap();
        let token = ReconnectToken::generate().unwrap();
        host.credentials.insert("ann".into(), token);
        host.accepting = false;

        let make_peer = |id: u8, greeted: bool, msgs: Vec<Msg>| {
            let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
            let port = listener.local_addr().unwrap().port();
            let socket = TcpStream::connect(("127.0.0.1", port)).unwrap();
            let _accepted = listener.accept().unwrap();
            let (tx, rx) = mpsc::sync_channel(16);
            let (out_tx, out_rx) = mpsc::sync_channel(16);
            for m in msgs {
                tx.send(Incoming::test(Some(m))).unwrap();
            }
            let conn = Connection {
                socket,
                outgoing: Some(out_tx),
                queued: Arc::new(AtomicUsize::new(0)),
                failed: Arc::new(AtomicBool::new(false)),
                rx,
                incoming: Arc::new(AtomicUsize::new(0)),
                pending: None,
                open: true,
                welcomed: Arc::new(AtomicBool::new(greeted)),
            };
            (Peer { name: if greeted { "Ann".into() } else { String::new() }, greeted, ..Peer::new(id, conn) }, tx, out_rx)
        };
        let hello = || Msg::Hello { name: "Ann".into(), protocol: PROTOCOL, data_hash: 1, reconnect: Some(token), password: String::new() };

        // Case 1: two stale reconnects arrive in the same poll while peer 1 is still connected.
        let (p1, _tx1, _out1) = make_peer(1, true, vec![]);
        let (p2, _tx2, _out2) = make_peer(2, false, vec![hello()]);
        let (p3, _tx3, _out3) = make_peer(3, false, vec![hello()]);
        host.peers = vec![p1, p2, p3];
        let events = host.poll();
        assert_eq!(host.peers.len(), 1, "only one surviving connection for Ann");
        let winner = host.peers[0].id;
        assert!(winner == 2 || winner == 3);
        let summary: Vec<(&str, u8)> = events.iter().map(|e| match e {
            HostEvent::Left(id, _) => ("left", *id),
            HostEvent::Joined(id, _) => ("joined", *id),
            HostEvent::Message(id, _) => ("msg", *id),
        }).collect();
        assert_eq!(summary, vec![("left", 1), ("joined", winner)]);

        // Case 2: Ann is still in `rejoin` (arriving) when her arriving connection goes stale.
        host.rejoin.push("Ann".into());
        let (p4, _tx4, _out4) = make_peer(4, false, vec![hello()]);
        host.peers.push(p4);
        let events = host.poll();
        assert_eq!(host.peers.len(), 1);
        assert_eq!(host.peers[0].id, 4);
        assert!(matches!(events.as_slice(), [HostEvent::Left(old, _), HostEvent::Joined(4, _)] if *old == winner));
    }
}
