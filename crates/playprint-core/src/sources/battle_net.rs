//! World of Warcraft and Diablo IV, and no other Battle.net game.
//!
//! The installation folder comes from Battle.net's own list. Windows' registry
//! is not used: other clients write there. A file counts only by its name and
//! its place in that folder together.

use std::path::{Path, PathBuf};

use super::{Files, Place, Scan, SourceId, SourceState, Title, read_bytes};
use crate::path::normalize;

struct Game {
    id: &'static str,
    name: &'static str,
    /// Start of Battle.net's product codes: `wow`, `wow_classic`, `fenris`...
    code: &'static str,
    /// Folder proposed by the installer, under Program Files.
    folder: &'static str,
    clients: fn(&Path) -> Vec<PathBuf>,
}

const GAMES: [Game; 2] = [
    Game {
        id: "wow",
        name: "World of Warcraft",
        code: "wow",
        folder: "World of Warcraft",
        clients: wow_clients,
    },
    Game {
        id: "diablo4",
        name: "Diablo IV",
        code: "fenris",
        folder: "Diablo IV",
        clients: diablo_clients,
    },
];

pub fn scan(product_list: &Path, program_files: &[PathBuf]) -> Scan {
    let installed = product_list.is_file();
    let products = if installed {
        read_bytes(product_list).and_then(|bytes| products(&bytes))
    } else {
        Some(Vec::new())
    };
    let mut unread = usize::from(products.is_none());
    let products = products.unwrap_or_default();
    let mut network = 0;

    let mut titles = Vec::new();
    for game in GAMES {
        let listed = products
            .iter()
            .filter(|product| product.code.starts_with(game.code))
            .map(|product| PathBuf::from(product.folder.replace('/', "\\")));
        let standard = program_files.iter().map(|root| root.join(game.folder));
        let mut folders: Vec<PathBuf> = Vec::new();
        for folder in listed.chain(standard) {
            let key = |path: &Path| normalize(&path.to_string_lossy());
            if folders.iter().all(|known| key(known) != key(&folder)) {
                folders.push(folder);
            }
        }
        folders.retain(|folder| match Place::of(folder) {
            Place::Network => {
                network += 1;
                false
            }
            _ if !folder.is_absolute() || folder.file_name().is_none() => false,
            Place::Unknown => {
                unread += 1;
                false
            }
            Place::Local => true,
        });

        let mut found = Vec::new();
        let mut home = None;
        for folder in folders {
            let clients = (game.clients)(&folder);
            if !clients.is_empty() {
                home.get_or_insert(folder);
                found.extend(clients);
            }
        }
        if let Some(folder) = home {
            titles.push(Title {
                id: game.id.to_owned(),
                name: game.name.to_owned(),
                folder,
                hint: None,
                files: Files::Known(found),
            });
        }
    }
    if titles.is_empty() && !installed {
        return Scan::empty(SourceId::BattleNet, SourceState::Missing);
    }
    Scan::of(SourceId::BattleNet, titles, unread, network)
}

/// `<folder>\_retail_\Wow.exe`, `<folder>\_classic_\WowClassic.exe`...
fn wow_clients(folder: &Path) -> Vec<PathBuf> {
    let Ok(flavours) = folder.read_dir() else {
        return Vec::new();
    };
    let mut clients: Vec<_> = flavours
        .flatten()
        .filter(|flavour| {
            let name = flavour.file_name();
            let name = name.to_string_lossy();
            name.len() > 2 && name.starts_with('_') && name.ends_with('_')
        })
        .map(|flavour| flavour.path())
        .filter(|flavour| Place::of(flavour) == Place::Local)
        .filter_map(|flavour| flavour.read_dir().ok())
        .flat_map(|files| files.flatten())
        .filter(|file| is_wow_client(&file.file_name().to_string_lossy()))
        .map(|file| file.path())
        .filter(|path| is_local_file(path))
        .collect();
    clients.sort();
    clients
}

fn is_wow_client(file: &str) -> bool {
    let file = file.to_lowercase();
    let Some(name) = file.strip_suffix(".exe") else {
        return false;
    };
    let name = name
        .strip_suffix("-64")
        .or_else(|| name.strip_suffix("-arm64"))
        .unwrap_or(name);
    // The last letter tells a test or a beta client.
    [
        "wow",
        "wowt",
        "wowb",
        "wowclassic",
        "wowclassict",
        "wowclassicb",
    ]
    .contains(&name)
}

/// A link inside the folder may lead to the network.
fn is_local_file(path: &Path) -> bool {
    Place::of(path) == Place::Local && path.is_file()
}

fn diablo_clients(folder: &Path) -> Vec<PathBuf> {
    let client = folder.join("Diablo IV.exe");
    if is_local_file(&client) {
        vec![client]
    } else {
        Vec::new()
    }
}

#[derive(Debug, PartialEq, Eq)]
struct Product {
    code: String,
    folder: String,
}

/// `product.db` is a Protocol Buffers message. Only three fields are read:
/// each product (1), its code (2), and the folder (1) in its settings (3).
fn products(bytes: &[u8]) -> Option<Vec<Product>> {
    let mut products = Vec::new();
    for product in texts(&fields(bytes)?, 1) {
        let product = fields(product)?;
        let settings = texts(&product, 3).next().map(fields);
        let folder = match settings {
            Some(settings) => texts(&settings?, 1).next().map(string),
            None => None,
        };
        let code = texts(&product, 2).next().map(string);
        if let (Some(code), Some(folder)) = (code, folder) {
            products.push(Product { code, folder });
        }
    }
    // A list always names Battle.net itself.
    (!products.is_empty()).then_some(products)
}

fn string(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

fn texts<'a>(fields: &[(u64, &'a [u8])], number: u64) -> impl Iterator<Item = &'a [u8]> {
    fields
        .iter()
        .filter(move |(field, _)| *field == number)
        .map(|(_, bytes)| *bytes)
}

/// The fields that hold bytes, with their numbers. `None` if it is damaged.
fn fields(mut bytes: &[u8]) -> Option<Vec<(u64, &[u8])>> {
    let mut found = Vec::new();
    while !bytes.is_empty() {
        let tag = varint(&mut bytes)?;
        let length = match tag & 7 {
            0 => {
                varint(&mut bytes)?;
                continue;
            }
            1 => 8,
            2 => usize::try_from(varint(&mut bytes)?).ok()?,
            5 => 4,
            _ => return None,
        };
        let (value, rest) = bytes.split_at_checked(length)?;
        bytes = rest;
        if tag & 7 == 2 {
            found.push((tag >> 3, value));
        }
    }
    Some(found)
}

fn varint(bytes: &mut &[u8]) -> Option<u64> {
    let mut value = 0;
    for shift in (0..64).step_by(7) {
        let (first, rest) = bytes.split_first()?;
        *bytes = rest;
        value |= u64::from(first & 0x7f) << shift;
        if first & 0x80 == 0 {
            return Some(value);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use tempfile::TempDir;

    use super::*;
    use crate::sources::place::tests::{junction, refused};
    use crate::sources::tests::{free_drive, write};

    fn field(number: u8, bytes: &[u8]) -> Vec<u8> {
        let mut out = vec![number << 3 | 2, bytes.len() as u8 | 0x80, 0];
        out[2] = (bytes.len() >> 7) as u8;
        out.extend(bytes);
        out
    }

    /// The shape of a real `product.db`, with an invented content.
    fn product_list(products: &[(&str, &str)]) -> Vec<u8> {
        let mut out = Vec::new();
        for (code, folder) in products {
            let mut product = field(1, code.as_bytes());
            product.extend(field(2, code.as_bytes()));
            let mut settings = field(1, folder.as_bytes());
            settings.extend([0x20, 1]);
            product.extend(field(3, &settings));
            out.extend(field(1, &product));
        }
        out
    }

    struct Pc(TempDir);

    impl Pc {
        fn new(products: &[(&str, &str)]) -> Self {
            let pc = Self(TempDir::new().unwrap());
            std::fs::write(pc.list(), product_list(products)).unwrap();
            pc
        }
        fn list(&self) -> PathBuf {
            self.0.path().join("product.db")
        }
        fn folder(&self, name: &str) -> String {
            self.0
                .path()
                .join(name)
                .to_string_lossy()
                .replace('\\', "/")
        }
        fn scan(&self) -> Scan {
            scan(&self.list(), &[self.0.path().join("Program Files (x86)")])
        }
    }

    fn known(scan: &Scan, id: &str) -> Vec<String> {
        let Some(title) = scan.titles.iter().find(|title| title.id == id) else {
            return Vec::new();
        };
        let Files::Known(files) = &title.files else {
            panic!("known files expected");
        };
        let names = files.iter().map(|file| {
            let file = file.strip_prefix(&title.folder).unwrap_or(file);
            file.to_string_lossy().into_owned()
        });
        names.collect()
    }

    #[test]
    fn finds_every_flavour_and_only_the_client() {
        let pc = Pc::new(&[]);
        let list = product_list(&[
            ("bna", &pc.folder("Battle.net")),
            ("wow", &pc.folder("MMO")),
            ("wow_classic", &pc.folder("MMO")),
            ("fenris", &pc.folder("D4")),
        ]);
        std::fs::write(pc.list(), list).unwrap();
        for file in [
            r"MMO\World of Warcraft Launcher.exe",
            r"MMO\Wow.exe",
            r"MMO\_retail_\Wow.exe",
            r"MMO\_retail_\BlizzardError.exe",
            r"MMO\_retail_\Utils\WowVoiceProxy.exe",
            r"MMO\_retail_\Utils\Wow.exe",
            r"MMO\_classic_\WowClassic.exe",
            r"MMO\Data\Wow.exe",
            r"D4\Diablo IV.exe",
            r"D4\Diablo IV Launcher.exe",
            r"Elsewhere\_retail_\Wow.exe",
        ] {
            write(pc.0.path(), file, "x");
        }
        let scan = pc.scan();
        assert_eq!(scan.state, SourceState::Ready);
        assert_eq!(
            known(&scan, "wow"),
            [r"_classic_\WowClassic.exe", r"_retail_\Wow.exe"]
        );
        assert_eq!(known(&scan, "diablo4"), ["Diablo IV.exe"]);
        assert_eq!(scan.titles.len(), 2);
    }

    #[test]
    fn a_damaged_list_leaves_the_standard_folders() {
        let pc = Pc::new(&[]);
        write(
            pc.0.path(),
            r"Program Files (x86)\Diablo IV\Diablo IV.exe",
            "x",
        );
        for bytes in [&b""[..], b"\x0a\xff", b"not a list", &[0xff; 40]] {
            std::fs::write(pc.list(), bytes).unwrap();
            let scan = pc.scan();
            assert_eq!(scan.titles.len(), 1);
            assert_eq!(scan.state, SourceState::Partial { unread: 1 });
        }
        std::fs::remove_file(pc.list()).unwrap();
        let scan = pc.scan();
        assert_eq!((scan.titles.len(), scan.state), (1, SourceState::Ready));
    }

    #[test]
    fn leftovers_and_unplugged_drives_are_not_games() {
        let gone = format!("{}World of Warcraft", free_drive());
        let pc = Pc::new(&[("wow", &gone)]);
        // What an uninstalled game leaves behind.
        write(
            pc.0.path(),
            r"Program Files (x86)\Diablo IV\last_error.txt",
            "x",
        );
        let scan = pc.scan();
        assert!(scan.titles.is_empty());
        assert_eq!(scan.state, SourceState::Partial { unread: 1 });
        std::fs::remove_file(pc.list()).unwrap();
        assert_eq!(pc.scan().state, SourceState::Missing);
    }

    #[test]
    fn a_game_on_the_network_affects_only_itself() {
        let pc = Pc::new(&[]);
        write(pc.0.path(), r"MMO\_retail_\Wow.exe", "x");
        write(pc.0.path(), r"D4\Diablo IV.exe", "x");
        for path in refused(&pc.0.path().join("MMO")) {
            let list = product_list(&[("wow", &path), ("fenris", &pc.folder("D4"))]);
            std::fs::write(pc.list(), list).unwrap();
            let scan = pc.scan();
            assert_eq!(known(&scan, "diablo4"), ["Diablo IV.exe"], "{path}");
            assert!(known(&scan, "wow").is_empty(), "{path}");
            assert_eq!((scan.state, scan.network), (SourceState::Ready, 1));
            assert!(!scan.is_complete());
        }
        let local = format!(r"\\?\{}", pc.0.path().join("MMO").display());
        std::fs::write(pc.list(), product_list(&[("wow", &local)])).unwrap();
        let scan = pc.scan();
        assert_eq!(known(&scan, "wow"), [r"_retail_\Wow.exe"]);
        assert_eq!(scan.network, 0);
    }

    #[test]
    fn a_version_linked_to_the_network_is_not_opened() {
        let pc = Pc::new(&[]);
        write(pc.0.path(), r"MMO\_retail_\Wow.exe", "x");
        let link = pc.0.path().join(r"MMO\_classic_");
        junction(&link, r"\??\UNC\nas\Classic");
        std::fs::write(pc.list(), product_list(&[("wow", &pc.folder("MMO"))])).unwrap();
        assert_eq!(known(&pc.scan(), "wow"), [r"_retail_\Wow.exe"]);
    }
}
