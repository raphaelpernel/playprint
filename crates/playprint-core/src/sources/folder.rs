//! The programs inside the folder of one installed game.

use std::collections::VecDeque;
use std::path::{Path, PathBuf};

use super::Place;

const MAX_DEPTH: usize = 16;
const MAX_ENTRIES: usize = 50_000;

/// `path` is relative to the folder of the game, with backslashes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Exe {
    pub path: String,
    pub size: u64,
}

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Listing {
    pub files: Vec<Exe>,
    /// False if a limit was reached or a folder could not be read.
    pub complete: bool,
}

/// Breadth first, so that a limit cuts the deepest files. Links and junctions
/// are not followed: they could lead anywhere. A folder on the network is not
/// opened: a stored one may have become so since it was found.
pub fn list(folder: &Path) -> Listing {
    let mut listing = Listing {
        files: Vec::new(),
        complete: true,
    };
    if Place::of(folder) != Place::Local {
        listing.complete = false;
        return listing;
    }
    let mut entries = 0;
    let mut folders = VecDeque::from([(PathBuf::from(folder), String::new(), 0)]);
    while let Some((path, relative, depth)) = folders.pop_front() {
        let Ok(content) = path.read_dir() else {
            listing.complete = false;
            continue;
        };
        for entry in content {
            entries += 1;
            if entries > MAX_ENTRIES {
                listing.complete = false;
                return listing;
            }
            let Ok(entry) = entry else {
                listing.complete = false;
                continue;
            };
            let Ok(kind) = entry.file_type() else {
                listing.complete = false;
                continue;
            };
            let name = entry.file_name();
            let name = name.to_string_lossy();
            if kind.is_dir() {
                if depth < MAX_DEPTH {
                    folders.push_back((entry.path(), format!("{relative}{name}\\"), depth + 1));
                } else {
                    listing.complete = false;
                }
            } else if kind.is_file() && name.to_lowercase().ends_with(".exe") {
                listing.files.push(Exe {
                    path: format!("{relative}{name}"),
                    size: entry.metadata().map_or(0, |data| data.len()),
                });
            }
        }
    }
    listing
}

#[cfg(test)]
mod tests {
    use tempfile::TempDir;

    use super::*;
    use crate::sources::place::tests::refused;
    use crate::sources::tests::write;

    #[test]
    fn lists_programs_with_their_size() {
        let folder = TempDir::new().unwrap();
        write(folder.path(), r"Game.EXE", "abc");
        write(folder.path(), r"bin\x64\real.exe", "abcdef");
        write(folder.path(), r"readme.txt", "");
        let listing = list(folder.path());
        assert!(listing.complete);
        let found: Vec<_> = listing
            .files
            .iter()
            .map(|file| (file.path.as_str(), file.size))
            .collect();
        assert_eq!(found, [("Game.EXE", 3), (r"bin\x64\real.exe", 6)]);
    }

    #[test]
    fn says_when_it_could_not_see_everything() {
        let folder = TempDir::new().unwrap();
        write(
            folder.path(),
            r"1\2\3\4\5\6\7\8\9\a\b\c\d\e\f\g\h\deep.exe",
            "",
        );
        let listing = list(folder.path());
        assert!(!listing.complete && listing.files.is_empty());
        assert!(!list(&folder.path().join("absent")).complete);
    }

    #[test]
    fn a_folder_on_the_network_is_not_listed() {
        let folder = TempDir::new().unwrap();
        write(folder.path(), "game.exe", "x");
        for path in refused(folder.path()) {
            let listing = list(Path::new(&path));
            assert!(!listing.complete && listing.files.is_empty(), "{path}");
        }
    }
}
