//! ZIP files of our own making (`mod pack`): each file deflated where that makes it smaller, else
//! stored (TA's archives and pictures are compressed already), its CRC-32 and sizes in its header;
//! names in UTF-8 with `/` between folders, as every unpacker reads them. No ZIP64: a package is
//! held to 65,535 files and 4 GiB, as far past what a mod is as the launcher's own limits.
//! [`extract`] reads such a file back, where no unpacker of the system's is found.

use std::fs::File;
use std::io::{BufWriter, Read, Seek, SeekFrom, Write};
use std::path::Path;

use anyhow::{Context, Result, bail};

const LOCAL: u32 = 0x0403_4b50;
const CENTRAL: u32 = 0x0201_4b50;
const END: u32 = 0x0605_4b50;
/// Bit 11 of the flags: the name is UTF-8.
const UTF8: u16 = 1 << 11;
const STORED: u16 = 0;
const DEFLATED: u16 = 8;

/// A file to pack: its name in the ZIP (`units/sprinter.fbi`) and where it is on disk.
pub struct Entry<'a> {
    pub name: String,
    pub source: &'a Path,
}

/// What [`write`] put in the ZIP: each file's name, size and packed size, in order.
pub struct Written {
    pub files: Vec<(String, u64, u64)>,
}

/// Writes `entries` (names unique, in the order given) as a ZIP at `out`.
pub fn write(out: &Path, entries: &[Entry]) -> Result<Written> {
    if entries.len() > 0xFFFF {
        bail!("{} files: a package holds 65,535 at most", entries.len());
    }
    let file = File::create(out).with_context(|| out.display().to_string())?;
    let mut zip = BufWriter::new(file);
    let mut central = Vec::new();
    let mut written = Written { files: Vec::new() };
    for entry in entries {
        let (packed, size) = add(&mut zip, &mut central, entry).with_context(|| entry.source.display().to_string())?;
        written.files.push((entry.name.clone(), size, packed));
    }
    let at = position(&mut zip)?;
    zip.write_all(&central)?;
    let mut end = Vec::with_capacity(22);
    put32(&mut end, END);
    put16(&mut end, 0);
    put16(&mut end, 0);
    put16(&mut end, entries.len() as u16);
    put16(&mut end, entries.len() as u16);
    put32(&mut end, central.len() as u32);
    put32(&mut end, at);
    put16(&mut end, 0);
    zip.write_all(&end)?;
    let end_at = zip.stream_position()?;
    let file = zip.into_inner().map_err(|e| e.into_error())?;
    // (A file stored after its deflated try leaves that try's tail behind it, when it is last.)
    file.set_len(end_at)?;
    file.sync_all()?;
    Ok(written)
}

/// Adds one file at the end of `zip`, its directory entry to `central`: its packed size and its
/// size.
fn add(zip: &mut BufWriter<File>, central: &mut Vec<u8>, entry: &Entry) -> Result<(u64, u64)> {
    let meta = std::fs::metadata(entry.source)?;
    if meta.len() >= u32::MAX as u64 {
        bail!("{} bytes: a file of a package is less than 4 GiB", meta.len());
    }
    let (time, date) = dos_time(meta.modified().ok());
    let flags = if entry.name.is_ascii() { 0 } else { UTF8 };
    let header_at = zip.stream_position()?;
    let at = u32::try_from(header_at).ok().filter(|&at| at < u32::MAX).context("the package passes 4 GiB")?;
    let mut header = Vec::with_capacity(30 + entry.name.len());
    put32(&mut header, LOCAL);
    put16(&mut header, 20);
    put16(&mut header, flags);
    put16(&mut header, DEFLATED);
    put16(&mut header, time);
    put16(&mut header, date);
    // (The CRC and the sizes, once known.)
    put32(&mut header, 0);
    put32(&mut header, 0);
    put32(&mut header, 0);
    put16(&mut header, entry.name.len() as u16);
    put16(&mut header, 0);
    header.extend_from_slice(entry.name.as_bytes());
    zip.write_all(&header)?;
    let data_at = zip.stream_position()?;
    // Deflated, unless it is of a kind compressed already; stored where deflating did not help.
    let mut method = STORED;
    let (mut crc, mut size) = (0, 0);
    if !compressed_already(&entry.name) {
        let mut encoder = flate2::write::DeflateEncoder::new(&mut *zip, flate2::Compression::best());
        (crc, size) = copy(entry.source, &mut encoder)?;
        encoder.finish()?;
        if zip.stream_position()? - data_at < size {
            method = DEFLATED;
        } else {
            zip.seek(SeekFrom::Start(data_at))?;
        }
    }
    if method == STORED {
        (crc, size) = copy(entry.source, &mut *zip)?;
    }
    let end = zip.stream_position()?;
    let packed = end - data_at;
    if end >= u32::MAX as u64 {
        bail!("the package passes 4 GiB");
    }
    zip.seek(SeekFrom::Start(header_at + 8))?;
    zip.write_all(&method.to_le_bytes())?;
    zip.seek(SeekFrom::Start(header_at + 14))?;
    let mut sums = Vec::with_capacity(12);
    put32(&mut sums, crc);
    put32(&mut sums, packed as u32);
    put32(&mut sums, size as u32);
    zip.write_all(&sums)?;
    zip.seek(SeekFrom::Start(end))?;

    put32(central, CENTRAL);
    // (Made by: version 2.0, on MS-DOS's file attributes, as every unpacker reads them.)
    put16(central, 20);
    put16(central, 20);
    put16(central, flags);
    put16(central, method);
    put16(central, time);
    put16(central, date);
    put32(central, crc);
    put32(central, packed as u32);
    put32(central, size as u32);
    put16(central, entry.name.len() as u16);
    put16(central, 0);
    put16(central, 0);
    put16(central, 0);
    put16(central, 0);
    put32(central, 0);
    put32(central, at);
    central.extend_from_slice(entry.name.as_bytes());
    Ok((packed, size))
}

/// Copies the file at `source` into `to`: its CRC-32 and its size.
fn copy(source: &Path, to: &mut impl Write) -> Result<(u32, u64)> {
    let mut file = File::open(source)?;
    let mut crc = flate2::Crc::new();
    let mut size = 0u64;
    let mut buffer = vec![0u8; 1 << 16];
    loop {
        let n = file.read(&mut buffer)?;
        if n == 0 {
            break;
        }
        crc.update(&buffer[..n]);
        size += n as u64;
        to.write_all(&buffer[..n])?;
    }
    Ok((crc.sum(), size))
}

/// Whether a file of this name is compressed already: TA's archives, pictures, sounds and
/// packages (deflating them again gains nothing).
fn compressed_already(name: &str) -> bool {
    let extension = name.rsplit_once('.').map_or(String::new(), |(_, e)| e.to_ascii_lowercase());
    ["hpi", "ufo", "ccx", "gpf", "gp3", "png", "jpg", "jpeg", "gif", "ogg", "mp3", "flac", "zip", "7z", "rar"].contains(&extension.as_str())
}

/// A time as MS-DOS writes it, the time and the date (UTC: the ZIP format knows no zone); before
/// 1980, or none, the first moment it can write.
fn dos_time(time: Option<std::time::SystemTime>) -> (u16, u16) {
    let seconds = time.and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs());
    let days = (seconds / 86_400) as i64;
    let (year, month, day) = civil_from_days(days);
    if year < 1980 {
        return (0, (1 << 5) | 1);
    }
    let year = year.min(2107);
    let in_day = seconds % 86_400;
    let time = ((in_day / 3600) << 11) | (((in_day % 3600) / 60) << 5) | ((in_day % 60) / 2);
    let date = (((year - 1980) as u64) << 9) | ((month as u64) << 5) | day as u64;
    (time as u16, date as u16)
}

/// The date `days` after 1 January 1970: year, month (1 to 12), day (1 to 31).
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let year = yoe + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

fn position(zip: &mut BufWriter<File>) -> Result<u32> {
    let at = zip.stream_position()?;
    u32::try_from(at).ok().filter(|&at| at < u32::MAX).context("the package passes 4 GiB")
}

fn put16(out: &mut Vec<u8>, value: u16) {
    out.extend_from_slice(&value.to_le_bytes());
}

fn put32(out: &mut Vec<u8>, value: u32) {
    out.extend_from_slice(&value.to_le_bytes());
}

/// Unpacks a ZIP [`write`] made into `into` (an empty folder): each file at its name, its CRC
/// checked. Names that would leave the folder are refused.
pub fn extract(zip: &Path, into: &Path) -> Result<()> {
    let bytes = std::fs::read(zip).with_context(|| zip.display().to_string())?;
    let u16_at = |at: usize| -> Result<u16> { Ok(u16::from_le_bytes(bytes.get(at..at + 2).context("a damaged ZIP")?.try_into()?)) };
    let u32_at = |at: usize| -> Result<u32> { Ok(u32::from_le_bytes(bytes.get(at..at + 4).context("a damaged ZIP")?.try_into()?)) };
    let end = (0..bytes.len().saturating_sub(21)).rev().find(|&at| u32_at(at).is_ok_and(|v| v == END)).context("not a ZIP")?;
    let count = u16_at(end + 10)? as usize;
    let mut at = u32_at(end + 16)? as usize;
    for _ in 0..count {
        anyhow::ensure!(u32_at(at)? == CENTRAL, "a damaged ZIP directory");
        let method = u16_at(at + 10)?;
        let crc = u32_at(at + 16)?;
        let packed = u32_at(at + 20)? as usize;
        let size = u32_at(at + 24)? as usize;
        let (name_len, extra_len, comment_len) = (u16_at(at + 28)? as usize, u16_at(at + 30)? as usize, u16_at(at + 32)? as usize);
        let local = u32_at(at + 42)? as usize;
        let name = std::str::from_utf8(bytes.get(at + 46..at + 46 + name_len).context("a damaged ZIP directory")?)?.to_string();
        at += 46 + name_len + extra_len + comment_len;
        anyhow::ensure!(u32_at(local)? == LOCAL, "{name}: a damaged ZIP entry");
        let data_at = local + 30 + u16_at(local + 26)? as usize + u16_at(local + 28)? as usize;
        let data = bytes.get(data_at..data_at + packed).with_context(|| format!("{name}: a damaged ZIP entry"))?;
        let content = match method {
            STORED => data.to_vec(),
            DEFLATED => {
                let mut out = Vec::with_capacity(size);
                flate2::read::DeflateDecoder::new(data).read_to_end(&mut out)?;
                out
            }
            other => bail!("{name}: packed by method {other}"),
        };
        let mut sum = flate2::Crc::new();
        sum.update(&content);
        anyhow::ensure!(content.len() == size && sum.sum() == crc, "{name}: its contents do not match its CRC");
        anyhow::ensure!(!name.is_empty() && name.split('/').all(|part| !part.is_empty() && part != "." && part != ".." && !part.contains(['\\', ':'])), "{name}: not a name inside the package");
        let path = into.join(&name);
        if let Some(folder) = path.parent() {
            std::fs::create_dir_all(folder)?;
        }
        std::fs::write(&path, content)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A ZIP holds each file as it was, deflated when that helps and stored when not, with names in
    /// any script, and reads back so: here, and with the system's unpacker where there is one
    /// (the one the launcher unpacks packages with).
    #[test]
    fn a_zip_reads_back_as_written() {
        let root = std::env::temp_dir().join(format!("ta_zip_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("in")).unwrap();
        let text = "[UNITINFO]\r\n\t{\r\n\tUnitName=TEST;\r\n\t}\r\n".repeat(200);
        // (Bytes deflating makes larger: a stretch of noise.)
        let mut state = 12345u32;
        let noise: Vec<u8> = (0..5000).map(|_| { state = state.wrapping_mul(1_103_515_245).wrapping_add(12345); (state >> 16) as u8 }).collect();
        let files: [(&str, Vec<u8>); 4] = [("units/test.fbi", text.into_bytes()), ("noise.bin", noise), ("docs/读我.txt", "hello".into()), ("empty.txt", Vec::new())];
        for (i, (_, bytes)) in files.iter().enumerate() {
            std::fs::write(root.join("in").join(i.to_string()), bytes).unwrap();
        }
        let sources: Vec<std::path::PathBuf> = (0..files.len()).map(|i| root.join("in").join(i.to_string())).collect();
        let entries: Vec<Entry> = files.iter().zip(&sources).map(|((name, _), source)| Entry { name: name.to_string(), source }).collect();
        let zip = root.join("test.zip");
        let written = write(&zip, &entries).unwrap();
        assert!(written.files[0].2 < written.files[0].1 / 10, "text is deflated: {:?}", written.files[0]);
        assert_eq!(written.files[1].1, written.files[1].2, "noise is stored");
        extract(&zip, &root.join("out")).unwrap();
        for (name, bytes) in &files {
            assert_eq!(&std::fs::read(root.join("out").join(name)).unwrap(), bytes, "{name}");
        }
        if let Some(unpacker) = ta_vfs::package::Unpacker::find() {
            unpacker.unpack(&zip, &root.join("system")).unwrap();
            for (name, bytes) in &files {
                assert_eq!(&std::fs::read(root.join("system").join(name)).unwrap(), bytes, "{name} unpacked by {}", unpacker.name());
            }
        }
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn times_are_written_as_ms_dos_writes_them() {
        let at = |seconds: u64| dos_time(Some(std::time::UNIX_EPOCH + std::time::Duration::from_secs(seconds)));
        // 2026-12-11 13:45:30 UTC.
        assert_eq!(at(1_796_996_730), ((13 << 11) | (45 << 5) | 15, (46 << 9) | (12 << 5) | 11));
        assert_eq!(at(0), (0, (1 << 5) | 1), "before 1980: its first day");
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(civil_from_days(11_016), (2000, 2, 29));
    }
}
