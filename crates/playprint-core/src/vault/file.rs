//! The backup file: a mark, a header, a database, then the player's pictures.
//!
//! ```text
//! mark       16 bytes
//! format     u32
//! made       i64, UTC milliseconds
//! length     u64, of the body
//! checksum   u64, of the body then of `length` and `made`
//! body       database: u64 length, bytes
//!            pictures: u32 count, then for each: i64 game, u64 length, bytes
//! ```
//!
//! Numbers are little-endian. The file holds no path that anything opens: a
//! picture is named by the number of its game.

use std::fs::File;
use std::io::{self, BufReader, BufWriter, ErrorKind, Read, Seek, SeekFrom, Write};
use std::path::Path;

use super::VaultError;
use crate::covers::MAX_PICTURE;
use crate::engine::GameId;

const MARK: &[u8; 16] = b"PLAYPRINT BACKUP";
const FORMAT: u32 = 1;
const HEADER: u64 = 16 + 4 + 8 + 8 + 8;
/// Hundreds of pictures and a lifetime of sessions stay far below.
pub(super) const MAX_FILE: u64 = 1024 * 1024 * 1024;
const MAX_DATABASE: u64 = 256 * 1024 * 1024;

/// FNV-1a, as for the covers: it tells an accident, not a forger. What a forger
/// writes is checked like everything else, after.
struct Sum(u64);

impl Sum {
    fn new() -> Self {
        Self(0xcbf2_9ce4_8422_2325)
    }

    fn add(&mut self, bytes: &[u8]) {
        self.0 = bytes.iter().fold(self.0, |sum, byte| {
            (sum ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01b3)
        });
    }

    fn end(mut self, length: u64, made_utc_ms: i64) -> u64 {
        self.add(&length.to_le_bytes());
        self.add(&made_utc_ms.to_le_bytes());
        self.0
    }
}

struct Body<W> {
    to: W,
    sum: Sum,
    length: u64,
}

impl<W: Write> Body<W> {
    fn put(&mut self, bytes: &[u8]) -> io::Result<()> {
        self.sum.add(bytes);
        self.length += bytes.len() as u64;
        self.to.write_all(bytes)
    }
}

/// Which pictures a file holds, each with a checksum of its own.
pub(super) type Pictures = Vec<(GameId, u64)>;

pub(super) fn sum_of(picture: &[u8]) -> u64 {
    let mut sum = Sum::new();
    sum.add(picture);
    sum.0
}

/// Fills a new file, whole and on the disk when this returns. Answers the
/// pictures that must be found in it.
pub(super) fn write(
    to: File,
    made_utc_ms: i64,
    database: &Path,
    pictures: &[GameId],
    read_picture: impl Fn(GameId) -> Result<Option<Vec<u8>>, VaultError>,
    between: impl Fn() -> io::Result<()>,
) -> Result<Pictures, VaultError> {
    let mut body = Body {
        to: BufWriter::new(to),
        sum: Sum::new(),
        length: 0,
    };
    // Its checksum is only known at the end: until then this is not a backup.
    body.to.write_all(&[0; HEADER as usize])?;
    let mut from = File::open(database)?;
    let size = from.metadata()?.len();
    if size > MAX_DATABASE {
        return Err(VaultError::TooMuch);
    }
    body.put(&size.to_le_bytes())?;
    let mut part = vec![0; 64 * 1024];
    let mut left = size;
    while left > 0 {
        let room = part.len().min(left as usize);
        from.read_exact(&mut part[..room])?;
        body.put(&part[..room])?;
        left -= room as u64;
    }
    between()?;
    body.put(&(pictures.len() as u32).to_le_bytes())?;
    let mut written = Pictures::new();
    for game in pictures {
        // One that the player took back meanwhile is an empty place.
        let picture = read_picture(*game)?.unwrap_or_default();
        if !picture.is_empty() {
            written.push((*game, sum_of(&picture)));
        }
        body.put(&game.to_le_bytes())?;
        body.put(&(picture.len() as u64).to_le_bytes())?;
        body.put(&picture)?;
        if HEADER + body.length > MAX_FILE {
            return Err(VaultError::TooMuch);
        }
    }
    let Body { to, sum, length } = body;
    let mut file = to.into_inner().map_err(io::IntoInnerError::into_error)?;
    file.seek(SeekFrom::Start(0))?;
    file.write_all(MARK)?;
    file.write_all(&FORMAT.to_le_bytes())?;
    file.write_all(&made_utc_ms.to_le_bytes())?;
    file.write_all(&length.to_le_bytes())?;
    file.write_all(&sum.end(length, made_utc_ms).to_le_bytes())?;
    file.sync_all()?;
    Ok(written)
}

/// Copies `source` whole into `copy`, if it is a backup and nothing in it
/// changed since it was written. Returns when it was made.
pub(super) fn take(source: &Path, copy: &Path) -> Result<i64, VaultError> {
    let read = |error: io::Error| match error.kind() {
        ErrorKind::NotFound => VaultError::Missing,
        ErrorKind::UnexpectedEof => VaultError::Damaged,
        _ => VaultError::Unreadable(error),
    };
    let about = source.metadata().map_err(read)?;
    if !about.is_file() {
        return Err(VaultError::NotABackup);
    }
    let mut from = BufReader::with_capacity(64 * 1024, File::open(source).map_err(read)?);
    let mut mark = [0; MARK.len()];
    from.read_exact(&mut mark)
        .map_err(|error| match error.kind() {
            ErrorKind::UnexpectedEof => VaultError::NotABackup,
            _ => VaultError::Unreadable(error),
        })?;
    if mark == [0; MARK.len()] && about.len() > HEADER {
        return Err(VaultError::Damaged);
    }
    if mark != *MARK {
        return Err(VaultError::NotABackup);
    }
    // Before anything else: the rest of a newer file may be anything.
    let format = u32::from_le_bytes(array(&mut from).map_err(read)?);
    if format > FORMAT {
        return Err(VaultError::Newer);
    }
    let made_utc_ms = i64::from_le_bytes(array(&mut from).map_err(read)?);
    let length = u64::from_le_bytes(array(&mut from).map_err(read)?);
    let expected = u64::from_le_bytes(array(&mut from).map_err(read)?);
    if about.len() > MAX_FILE {
        return Err(VaultError::TooLarge);
    }
    if format != FORMAT || length.checked_add(HEADER) != Some(about.len()) {
        return Err(VaultError::Damaged);
    }
    let mut to = File::create(copy)?;
    let mut sum = Sum::new();
    let mut part = vec![0; 64 * 1024];
    let mut left = length;
    while left > 0 {
        let room = part.len().min(left as usize);
        from.read_exact(&mut part[..room]).map_err(read)?;
        sum.add(&part[..room]);
        to.write_all(&part[..room])?;
        left -= room as u64;
    }
    if sum.end(length, made_utc_ms) != expected {
        return Err(VaultError::Damaged);
    }
    Ok(made_utc_ms)
}

/// The body that `take` copied, read in order.
pub(super) struct Parts {
    from: BufReader<File>,
    left: u64,
}

impl Parts {
    pub fn open(copy: &Path) -> Result<Self, VaultError> {
        let file = File::open(copy)?;
        let left = file.metadata()?.len();
        Ok(Self {
            from: BufReader::new(file),
            left,
        })
    }

    pub fn database(&mut self, to: &Path) -> Result<(), VaultError> {
        let size = u64::from_le_bytes(self.array()?);
        if size > MAX_DATABASE {
            return Err(VaultError::TooLarge);
        }
        self.spend(size)?;
        let mut file = File::create(to)?;
        let copied = io::copy(&mut self.from.by_ref().take(size), &mut file)?;
        if copied == size {
            Ok(())
        } else {
            Err(VaultError::Damaged)
        }
    }

    pub fn count(&mut self) -> Result<u32, VaultError> {
        Ok(u32::from_le_bytes(self.array()?))
    }

    pub fn picture(&mut self) -> Result<(GameId, Vec<u8>), VaultError> {
        let game = i64::from_le_bytes(self.array()?);
        let size = u64::from_le_bytes(self.array()?);
        if size > MAX_PICTURE as u64 {
            return Err(VaultError::Damaged);
        }
        self.spend(size)?;
        // Not more than what the file really has left.
        let mut bytes = vec![0; size as usize];
        self.from.read_exact(&mut bytes)?;
        Ok((game, bytes))
    }

    /// Nothing may follow the last picture.
    pub fn end(self) -> Result<(), VaultError> {
        if self.left == 0 {
            Ok(())
        } else {
            Err(VaultError::Damaged)
        }
    }

    fn array<const N: usize>(&mut self) -> Result<[u8; N], VaultError> {
        self.spend(N as u64)?;
        Ok(array(&mut self.from)?)
    }

    fn spend(&mut self, size: u64) -> Result<(), VaultError> {
        self.left = self.left.checked_sub(size).ok_or(VaultError::Damaged)?;
        Ok(())
    }
}

fn array<const N: usize>(from: &mut impl Read) -> io::Result<[u8; N]> {
    let mut bytes = [0; N];
    from.read_exact(&mut bytes)?;
    Ok(bytes)
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    /// A file as `write` makes it, around any body and format.
    pub fn sealed(format: u32, made_utc_ms: i64, body: &[u8]) -> Vec<u8> {
        let mut sum = Sum::new();
        sum.add(body);
        let length = body.len() as u64;
        let mut bytes = MARK.to_vec();
        bytes.extend(format.to_le_bytes());
        bytes.extend(made_utc_ms.to_le_bytes());
        bytes.extend(length.to_le_bytes());
        bytes.extend(sum.end(length, made_utc_ms).to_le_bytes());
        bytes.extend(body);
        bytes
    }

    pub fn body(database: &[u8], pictures: &[(GameId, Vec<u8>)]) -> Vec<u8> {
        let mut bytes = (database.len() as u64).to_le_bytes().to_vec();
        bytes.extend(database);
        bytes.extend((pictures.len() as u32).to_le_bytes());
        for (game, picture) in pictures {
            bytes.extend(game.to_le_bytes());
            bytes.extend((picture.len() as u64).to_le_bytes());
            bytes.extend(picture);
        }
        bytes
    }
}
