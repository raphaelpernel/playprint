//! Which titles are installed, from the local files of each store.
//!
//! Everything is read only. Each source stands alone: what goes wrong in one
//! is told by its own state and never reaches the others. Which file of a
//! title is the game is not decided here, see `rules`.

use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};

pub mod battle_net;
pub mod epic;
pub mod folder;
pub(crate) mod place;
pub mod steam;
mod vdf;

pub use folder::{Exe, Listing};
use place::Place;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SourceId {
    Steam,
    Epic,
    BattleNet,
}

impl SourceId {
    pub const ALL: [Self; 3] = [Self::Steam, Self::Epic, Self::BattleNet];

    /// Stored in the database: never change one.
    pub fn key(self) -> &'static str {
        match self {
            Self::Steam => "steam",
            Self::Epic => "epic",
            Self::BattleNet => "battlenet",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|source| source.key() == key)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SourceState {
    /// Everything was read.
    Ready,
    /// This store is not on this PC.
    Missing,
    /// Some titles, a list or a drive could not be read.
    Partial { unread: usize },
    /// Nothing could be read.
    Unreadable,
}

#[derive(Debug)]
pub struct Title {
    /// The store's own identifier. For Steam, the AppID.
    pub id: String,
    pub name: String,
    pub folder: PathBuf,
    /// File the store starts, relative to the folder. It may be a launcher.
    pub hint: Option<String>,
    pub files: Files,
}

#[derive(Debug)]
pub enum Files {
    /// Every program found: one of them may be the game.
    Folder(Listing),
    /// Files known to be the game, by their name and their place.
    Known(Vec<PathBuf>),
}

#[derive(Debug)]
pub struct Scan {
    pub source: SourceId,
    pub titles: Vec<Title>,
    pub state: SourceState,
    /// Libraries or games on the network, which were not opened.
    pub network: usize,
}

impl Scan {
    fn empty(source: SourceId, state: SourceState) -> Self {
        Self {
            source,
            titles: Vec::new(),
            state,
            network: 0,
        }
    }

    fn of(source: SourceId, titles: Vec<Title>, unread: usize, network: usize) -> Self {
        let state = match unread {
            0 => SourceState::Ready,
            unread => SourceState::Partial { unread },
        };
        Self {
            source,
            titles,
            state,
            network,
        }
    }

    /// Only then does a title that was not found mean it is not installed.
    pub fn is_complete(&self) -> bool {
        matches!(self.state, SourceState::Ready | SourceState::Missing) && self.network == 0
    }
}

/// What one entry of a store turns out to be.
enum Found {
    Game(Title),
    /// Not opened.
    Network,
    /// An extension, a tool, or something that is not installed.
    Nothing,
}

struct Unreadable;

/// Where the stores keep their files.
#[derive(Debug, Clone)]
pub struct Places {
    pub steam: Option<PathBuf>,
    pub epic_manifests: PathBuf,
    pub battle_net_products: PathBuf,
    pub program_files: Vec<PathBuf>,
}

impl Places {
    #[cfg(windows)]
    pub fn of_this_pc() -> Self {
        let folder = |name| std::env::var_os(name).map(PathBuf::from);
        let data = folder("ProgramData").unwrap_or_else(|| PathBuf::from(r"C:\ProgramData"));
        let programs = ["ProgramFiles(x86)", "ProgramFiles"];
        Self {
            steam: crate::registry::steam_folder(),
            program_files: programs.into_iter().filter_map(folder).collect(),
            ..Self::with_data(&data)
        }
    }

    /// Invented stores, for validations: `Steam`, `ProgramData`, `Programs`.
    pub fn under(root: &Path) -> Self {
        Self {
            steam: Some(root.join("Steam")).filter(|steam| steam.exists()),
            program_files: vec![root.join("Programs")],
            ..Self::with_data(&root.join("ProgramData"))
        }
    }

    fn with_data(data: &Path) -> Self {
        Self {
            steam: None,
            epic_manifests: data.join(r"Epic\EpicGamesLauncher\Data\Manifests"),
            battle_net_products: data.join(r"Battle.net\Agent\product.db"),
            program_files: Vec::new(),
        }
    }
}

pub fn scan_all(places: &Places) -> Vec<Scan> {
    vec![
        steam::scan(places.steam.as_deref()),
        epic::scan(&places.epic_manifests),
        battle_net::scan(&places.battle_net_products, &places.program_files),
    ]
}

/// Real files are far smaller: anything else is not what it claims to be.
const MAX_FILE: u64 = 4 * 1024 * 1024;
const MAX_NAME_CHARS: usize = 120;

fn read_bytes(path: &Path) -> Option<Vec<u8>> {
    if Place::of(path) != Place::Local {
        return None;
    }
    let mut bytes = Vec::new();
    let read = File::open(path)
        .ok()?
        .take(MAX_FILE + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    (read as u64 <= MAX_FILE).then_some(bytes)
}

fn read_text(path: &Path) -> Option<String> {
    String::from_utf8(read_bytes(path)?).ok()
}

/// A name that can be shown on one line, or `None` if nothing is left.
fn clean_name(name: &str) -> Option<String> {
    let name: String = name.chars().filter(|c| !c.is_control()).collect();
    let name: String = name.trim().chars().take(MAX_NAME_CHARS).collect();
    (!name.is_empty()).then_some(name)
}

#[cfg(test)]
pub(crate) mod tests {
    use tempfile::TempDir;

    use super::*;

    pub(crate) fn write(root: &Path, relative: &str, content: &str) {
        let path = root.join(relative);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, content).unwrap();
    }

    /// Root of a drive this PC does not have.
    pub(crate) fn free_drive() -> String {
        ('A'..='Z')
            .rev()
            .map(|letter| format!(r"{letter}:\"))
            .find(|root| !Path::new(root).exists())
            .unwrap()
    }

    #[test]
    fn a_source_that_fails_leaves_the_others_intact() {
        let root = TempDir::new().unwrap();
        let places = Places::under(root.path());
        assert!(
            scan_all(&places)
                .iter()
                .all(|scan| scan.state == SourceState::Missing)
        );
        write(root.path(), r"Steam\steamapps\libraryfolders.vdf", "\0");
        // A file where Epic keeps a folder.
        write(
            root.path(),
            r"ProgramData\Epic\EpicGamesLauncher\Data\Manifests",
            "",
        );
        write(root.path(), r"Programs\Diablo IV\Diablo IV.exe", "x");
        let scans = scan_all(&Places::under(root.path()));
        let states: Vec<_> = scans.iter().map(|scan| scan.state).collect();
        let partial = SourceState::Partial { unread: 1 };
        assert_eq!(
            states,
            [partial, SourceState::Unreadable, SourceState::Ready]
        );
        assert_eq!(scans[2].titles.len(), 1);
    }

    #[test]
    fn a_huge_file_is_refused() {
        let root = TempDir::new().unwrap();
        let path = root.path().join("huge");
        File::create(&path).unwrap().set_len(MAX_FILE + 1).unwrap();
        assert_eq!(read_bytes(&path), None);
    }

    #[test]
    fn names_fit_on_one_line() {
        assert_eq!(clean_name(" A\nB\t").as_deref(), Some("AB"));
        assert_eq!(clean_name(" \n "), None);
        assert_eq!(clean_name(&"é".repeat(500)).unwrap().chars().count(), 120);
    }

    #[test]
    fn stored_keys_come_back() {
        for source in SourceId::ALL {
            assert_eq!(SourceId::from_key(source.key()), Some(source));
        }
    }
}
