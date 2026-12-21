# The computer players' kit

Computer players for TA Reborn, made as mods. A computer player is a WebAssembly component the
game runs in a sandbox, in lockstep on every computer in the battle: on its turn (every 15 ticks,
half a second of the battle, on the half second's first tick, with the battle's other computer
players made as mods, their turns thought side by side) it reads the battle as its side sees it
and gives its orders, as the game's own computer players do. A mod names it in its
`mod.toml`, and the game offers it for every computer's seat of a skirmish or a multiplayer
battle (docs/MODDING.md, "Computer players of a mod's own").

| Folder | What | Licence |
|---|---|---|
| `wit/` | The contract, `ta-reborn:computer-player@1.2.0`: the world `player` imports `battle` (the catalogue of types and the map's keys, the turn, its own units' kills and its units hit), `queries` (the ground, sight, the rules, building, units), `allowances` (what is left of the call's), `files` (the battle's files under `ai/`), `debug` (marks on the battlefield for its maker), `voice` (what it says in the battle's chat) and `log`, and exports `init` and `think` | MIT OR Apache-2.0 |
| `ta-reborn-ai/` | The kit: the contract made Rust, the battle as `ta_ai_api` reads it (`Battle`, `Queries`, `Command`), a `ComputerPlayer` trait and `export_computer_player!` | MIT OR Apache-2.0 |
| `examples/simple/` | A small computer player: builds extractors, a factory and power, sends its army in waves (`wave=n`) | MIT OR Apache-2.0 |
| `starter/` | The starter kit: the game's own computer player (`crates/ta_ai`), built as a module. Built as it is, it plays as the game's own does, move for move, on a module's turns (`difficulty=easy\|normal\|hard`, `persona=balanced\|rush\|turtle\|tech\|air\|naval\|random`) | GPL-3.0-or-later, as the game |
| `ta42/` | TA42 AI, the computer player that comes with TA Reborn as a mod (`assets/mods/ta42`): the starter kit taken further, by nl-saw's design (zones and a ledger of their threats, demand-led building, zone forces, retreat and repair, the map's AI profile, styles, its voice). The example to read for a whole computer player; its README tells what it adds | GPL-3.0-or-later, as the game |
| `tests/misbehave/` | A module that misbehaves as its options say, for the game's tests | MIT OR Apache-2.0 |

## Writing one

```rust
use ta_reborn_ai::{Battle, Command, ComputerPlayer, Options};

struct Mine { player: u8 }

impl ComputerPlayer for Mine {
    fn new(player: u8, _options: &Options, _battle: &Battle) -> Result<Self, String> {
        Ok(Mine { player })
    }

    fn think(&mut self, battle: &Battle) -> Vec<Command> {
        Vec::new()
    }
}

ta_reborn_ai::export_computer_player!(Mine);
```

A `cdylib` crate depending on `ta-reborn-ai`, as `examples/simple` does. `new` sees the battle
as it starts (its catalogue of unit, weapon and feature types, the map through its queries) and
may refuse to play, with a reason; `think` gives the turn's orders, every one of them the
player's own.

### Veterans and hits

Its own units carry their kills and experience (`u.kills`, `u.xp`, and the rank its player sees,
`u.rank()`: 0 to 3, veteran from about one kill of its worth, elite from six); its allies' and the
enemy's carry none, as a player sees no other's ranks. `battle.hits` lists its units hit since
its last think (on its first, since the battle began), the last hit each took: when, the weapon
type that hit it (none for a fall or its own end), and who fired, where its side may know (a unit
of its side, an enemy's in sight or a radar or sonar contact; none for one hidden from it). A unit
destroyed since is among them, the hit that ended it, though no longer among its units
(`battle.unit(hit.unit)` finds none).

```rust
for hit in battle.hits {
    if let Some(attacker) = hit.attacker.and_then(|a| battle.unit(a)) {
        // (In sight: its type, its health.)
    } else if let Some(contact) = hit.attacker.and_then(|a| battle.contacts.iter().find(|c| c.id == a)) {
        // (On radar: where it is.)
    }
}
```

### The map's keys and the battle's files

`battle.map_keys` holds the map's own keys as its OTA file writes them, its header's and those of
the battle's schema (its start positions and specials left out), the keys in lower case:
`get("ComputerMetal")` reads one (the schema's first, case ignored), `ai_profile()` the profile
the map names for TA's computer players (`AIProfile`) and `ai_profile_file()` its file. The files
under `ai/` of the battle's content (the game's install, TA Reborn's own files and the mods turned
on, as the game reads every file: of one several have, the last mod's) are the module's to read,
whole: TA's AI profiles, tables of the mod's own.

```rust
fn new(player: u8, _options: &Options, battle: &Battle) -> Result<Self, String> {
    // TA's limits for the map, when its profile is there ("Limit ARMVULC 1", a line each; the
    // `plan` lines above them say for which difficulty).
    let mut limits = Vec::new();
    if let Some(bytes) = battle.map_keys.ai_profile_file().and_then(|path| battle.read_ai_file(&path).ok()) {
        for line in String::from_utf8_lossy(&bytes).lines() {
            if let [word, unit, n] = line.split_whitespace().collect::<Vec<_>>()[..]
                && word.eq_ignore_ascii_case("limit")
            {
                limits.push((unit.to_ascii_uppercase(), n.parse::<i32>().unwrap_or(0)));
            }
        }
    }
    Ok(Mine { player, limits })
}
```

`battle.ai_files()` lists them (`ai/default.txt`: in lower case, in order); `read_ai_file` reads
one by such a path, its case ignored, and says why it did not (`FileError::Missing`, `Outside`
`ai/`, `TooLarge`: past 16 MiB, `TooMuch`: past the 32 MiB a computer player may read in a
battle, each file counted once however often it is read). `ta_reborn_ai::files::{paths, read}` are the same. The game's own
computer players are given neither (code shared with them reads none): a module alone reads them.

### Marks for you, its maker

`battle.mark` draws on the battlefield what the computer player is about, for you to see: dots,
lines and circles laid on the ground, and words. The game shows them over the battlefield and the
minimap when it runs with `TA_AI_DEBUG=1`, each think's (or the start's) until the next think,
and in the view's corner how each computer player of a mod is doing (its thinks, its last think's
share of its allowances, its memory and marks, or why it stopped). They change nothing in the
battle, and nobody sees them without the switch.

```rust
use ta_reborn_ai::mark::colours;
use ta_reborn_ai::{Fx, Mark};

fn think(&mut self, battle: &Battle) -> Vec<Command> {
    battle.mark(Mark::circle(self.home, Fx::from_int(160), colours::GREEN));
    battle.mark(Mark::label(self.home, format!("{} ready", self.ready), colours::GREEN));
    if let Some(target) = self.target {
        battle.mark(Mark::line(self.home, target, colours::RED));
    }
    Vec::new()
}
```

A think keeps 1,024 marks at most (those past it are left out) and a label's first 64 bytes; a
colour is `0xRRGGBB`. A place lower than the ground is drawn on it. The marks are handed to the
game once, as the think ends, charged as a call and a unit of work for every mark and every 16
bytes of words. `ta_reborn_ai::mark` is the same; the game's own computer players draw none (code
shared with them marks nothing there). `examples/simple` marks its home, the deposits it means to
take, its builders' ways and its last wave's.

### Its voice

A computer player may speak in the battle's chat, each player hearing it in their own language.
`battle.answer` answers an ally's signal as the game's own computer players do, the game wording
it ("Understood: my next attack goes there."); `battle.say` says a line of its own, which its
mod's `mod.toml` gives by a key, `{name}` a blank it fills:

```toml
[computer_player.lines]
ready = "Ready. Signal me to attack somewhere (Alt+drag on the map) and my next wave goes there."
wave = "Sending a wave of {count} at the enemy."
```

```rust
use ta_reborn_ai::{Answer, Audience, Blank, SignalKind};

// (Its allies' signals since its last think: `battle.signals`, oldest first.)
for s in battle.signals.iter().filter(|s| s.tick >= self.heard_from && s.player != self.player) {
    if s.kind == SignalKind::Attack {
        self.called = Some((s.player, s.at));
        battle.answer(Answer::WillAttack { to: s.player });
    }
}
battle.say(Audience::Allies, "wave", &[("count", Blank::Number(12))]);
```

A line goes to one ally (`Audience::Ally(p)`), its allies or everyone (an enemy's lines to
everyone are heard as each player's ENEMY TRANSMISSIONS setting says); its blanks take numbers,
unit types (`Blank::UnitType`: the type's name as each player's language has it) and players
(`Blank::Player`: "You", a name, "AI (Hard)"). The mod's `lang/` translate the lines as they do its
other words, each translation keeping its blanks. A think (or the start) says at most 4 things,
answers and lines together, and a computer player 12 in a minute of battle (`voice::SAID_A_CALL`,
`SAID_A_MINUTE`): the rest are not heard, and the game logs how many. A key its manifest does not
have is not heard either (the log and `ta-tools soak` say so); a key or a blank's name of other
characters than letters, digits, `-` and `_`, or more than 8 blanks, likewise. Naming a unit type
or a player the battle has not stops it, as an order naming one does. Each is charged as a call.

A computer player that acts on its allies' signals as the game's own do says so in its manifest,
`follows_signals = true`: the game then greets its allies for it at the start and tells them how
to signal it, as it does for its own (the starter kit does; `examples/simple` follows only the
signal to attack, and says so in its own words). One with lines of its own speaks for itself: TA
Reborn's enemy personas say nothing for it. `ta_reborn_ai::{answer, say}` are the same as the
battle's; the game's own computer players say nothing through them (their answers the game takes
from them itself).

## Making, building and trying one

`ta-tools`, which ships with the game, makes a project and builds it, with Rust and its
WebAssembly target installed (<https://rustup.rs>, then `rustup target add
wasm32-unknown-unknown`):

```
ta-tools ai new my-ai --name "My AI"
ta-tools ai build my-ai
ta-tools soak --mod my-ai/mod --ai my-ai
```

`ai new` makes a folder holding a Rust project (`Cargo.toml`, `src/lib.rs`: the example, or with
`--from starter` the starter kit), its own copy of this kit (`kit/`, with the lock file the game
builds it with) and the mod it plays in (`mod/mod.toml`, naming the computer player and its
options). `ai build` builds it for WebAssembly, makes the module a component of the contract
(with the `wit-component` crate: no other tool needed), loads it as the game does and writes it
into the mod (`mod/ai/<name>.wasm`). `soak` plays a battle with it against the game's own
computer player, with no window, tells how it went (its thinks, how long they took, how much of
their allowances they used; with `--details`, the time the game took answering each kind of
question it asked, and what was left, its own) and plays it again to prove it plays the same. Then install the mod
(copy `mod/` into the game's mods folder, or `ta-tools mod pack my-ai/mod` for a package) and
choose it for a seat on the skirmish page or in a multiplayer lobby.

A project made from the example is yours to license as you like (the kit is MIT OR Apache-2.0);
one made from the starter kit is the game's own computer player changed, and so GPL-3.0-or-later.

In the game's repository, `cargo build --release` in `sdk/` builds the kit, the example, the
starter kit and the test module (`.cargo/config.toml` builds for `wasm32-unknown-unknown`, with
an 8 MiB stack in the module's memory and WebAssembly's SIMD instructions on), and `cargo run -p ta_ai_host --example componentize --
<module.wasm> <component.wasm>` makes one a component. `TA_AI_MODULE=<component.wasm>[:k=v,k=v]`
makes every computer player of a `--map` battle that module (`TA_AI_MODULE_PLAYERS=1,2`: those
players), its options those after the colon, with the slot's `difficulty` and `persona` unless
they name their own:

```
TA_AI_MODULE=scratch/starter.wasm:persona=rush cargo run -p ta_game -- --map "Coast To Coast"
```

## The rules

- **The same on every computer.** Nothing outside the battle reaches a module: no clock, no
  files but the battle's own under `ai/` (every computer of a multiplayer battle has the same: the
  lobby compares them), no network, no randomness but the battle's seed, no threads. WebAssembly's arithmetic is
  exact, floats too (the game makes NaNs canonical, and functions such as `sin` are compiled into
  the module), so a module decides the same everywhere; the battle's own numbers are fixed point
  (`Fx`, 65536 to 1.0).
- **Its side's view.** A module sees its own units and its allies' whole, the enemy's in sight as a
  player sees them, those on radar or sonar alone as contacts, every feature, and the map; its
  questions are answered as a player of its side would learn the answers. Units come sparse, with
  the number of unit slots; features come once, then as they change. The ground's regions never
  change once the battle has loaded: the kit keeps them a row of the map at a time as first asked
  (`battle.world.component`), so mapping the whole ground costs a call a row, not a call a cell;
  `battle.world.component_row` hands a kept row over whole, for sweeps of the whole map.
- **Versions.** `wit/` names the contract's version. A later one adds to an earlier one and
  changes nothing in it: the game runs a module made with an earlier kit of the same first number
  as it was (1.0's plays on 1.2, on its own turns: from 1.2 on, every module thinks on the half
  second's first tick, its turn thought beside the others'), and a module made for a later version
  than the game's is not offered (the mod check says to update TA Reborn). The kit asks for what it was made with, and
  `ta-tools ai new` copies the game's own kit, so a project made with a game's `ta-tools` runs on
  that game and every later one of the same first number.
- **Allowances.** Each think may burn 1,000,000,000 fuel (WebAssembly instructions, about) and
  ask the game for 40,000,000 units of work (about a map cell looked at: each query costs a call
  and what it may look at, charged before it looks, a search every cell within its radius, a
  clear shot a look every 16 pixels of the way for each of the unit's weapons; the way's blockers
  cost what their searches look at, charged as they look); a start, four times as
  much. They are about four times what the starter kit's heaviest think took (four hard computer
  players half an hour into a battle on Red River). Memory is held to 512 MiB, all of a module's
  memories together. Calls nest at most 24,576 slots deep, counted the same on every computer:
  each function that calls others counts a slot for each of its parameters and locals and each
  value on its operand stack at its highest, and 16 more (several hundred ordinary frames; the
  starter kit takes 819 at the most: keep recursion bounded). A think gives at most 4,096
  commands naming 65,536 units all told; a call hands the game at most 16 MiB; 64 log lines a
  call (1,024 bytes each) reach the game's log, the rest counted. `ta_reborn_ai::allowance()` (or
  `battle.allowance()`) tells what is left of the call's, fuel and work, the same on every computer
  (asking is charged as a call): a search that goes on as long as there is time can stop in time.
  Reading a file is charged a unit of work for every 16 bytes of it, and listing them, of their
  paths.
- **Its code runs from `init` on.** A component whose core module has a start function is
  refused (the game and the mod check say so): what a start function would do, do in `new`. The
  kit's modules have none.
- **Failing.** A module that panics, runs past an allowance, nests its calls past the stack's,
  names a unit type, weapon, feature or weapon slot the battle has not, or orders another
  player's units is stopped for good, the same tick on every computer, and the game's own
  computer player plays on in its place: at the seat's difficulty where the module has an option
  `difficulty` chosen `easy`, `normal` or `hard`, at normal otherwise. Its log says why.

The game's side is `crates/ta_ai_host` (docs/ARCHITECTURE.md, "Computer players made as mods").
Its tests build this kit (`target/ai-modules`), run the misbehaving module, play the example, and
play the starter kit against the game's own on a made-up battle and on the installed game's maps,
command for command and checksum for checksum.
