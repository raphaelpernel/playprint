//! The images Steam and Battle.net already keep on this PC.
//!
//! Read only, inside their cache folders only, links under them not followed.

use std::fs::{DirEntry, File, FileType};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use serde_json::Value;

use super::{Cancel, Kind};
use crate::sources::place::Place;

/// Entries looked at in one folder, at most.
const MAX_ENTRIES: usize = 256;
/// Files of Battle.net's cache looked at, at most.
const MAX_CACHE_FILES: usize = 20_000;
/// A catalogue is a few tens of kilobytes.
const MAX_CATALOGUE: u64 = 512 * 1024;
const MAX_CATALOGUE_BYTES: u64 = 64 * 1024 * 1024;

#[derive(Debug, Clone)]
pub struct Caches {
    /// Steam's own folder.
    pub steam: Option<PathBuf>,
    /// `<local application data>\Battle.net\Cache`.
    pub battle_net: PathBuf,
}

impl Caches {
    #[cfg(windows)]
    pub fn of_this_pc() -> Self {
        let local = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
        Self {
            steam: crate::registry::steam_folder(),
            // Without the variable the path is incomplete, so never opened.
            battle_net: local.unwrap_or_default().join(r"Battle.net\Cache"),
        }
    }

    /// No store at all: an incomplete path is never opened.
    pub fn none() -> Self {
        Self {
            steam: None,
            battle_net: PathBuf::new(),
        }
    }

    /// Invented stores, for validations: `Steam` and `LocalAppData`.
    pub fn under(root: &Path) -> Self {
        Self {
            steam: Some(root.join("Steam")),
            battle_net: root.join(r"LocalAppData\Battle.net\Cache"),
        }
    }

    /// Files Steam keeps for this AppID, the best first.
    pub(super) fn steam_images(&self, app: u32, kind: Kind) -> Vec<PathBuf> {
        let Some(steam) = &self.steam else {
            return Vec::new();
        };
        let names: &[&str] = match kind {
            Kind::Cover => &[
                "library_600x900_french.jpg",
                "library_600x900.jpg",
                "library_capsule_french.jpg",
                "library_capsule.jpg",
            ],
            Kind::Wide => &["library_hero_french.jpg", "library_hero.jpg"],
        };
        let app = steam.join(r"appcache\librarycache").join(app.to_string());
        if !is_folder(&app) {
            return Vec::new();
        }
        // Newer Steam puts each file in a subfolder with an unreadable name.
        let mut folders: Vec<_> = entries(&app)
            .into_iter()
            .filter(|path| is_folder(path))
            .collect();
        folders.sort();
        folders.insert(0, app);
        names
            .iter()
            .flat_map(|name| folders.iter().map(move |folder| folder.join(name)))
            .filter(|path| is_file(path))
            .collect()
    }

    /// Images Battle.net's catalogues name for a supported game, the best
    /// first: `product` is the game's identifier in `sources::battle_net`.
    pub(super) fn battle_net_images(&self, product: &str, cancel: &Cancel) -> Vec<PathBuf> {
        let (code, main) = match product {
            "wow" => ("world_of_warcraft#", "WOW_KEY_ART"),
            "diablo4" => ("fenris#", "FENRIS_KEY_ART"),
            _ => return Vec::new(),
        };
        let mut found = Vec::new();
        let mut left = MAX_CATALOGUE_BYTES;
        let mut files = 0;
        // The place is asked once: under it, only real folders and files are
        // entered, and they cannot lead elsewhere.
        if Place::of(&self.battle_net) != Place::Local {
            return Vec::new();
        }
        // `Cache\ab\cd\abcd...`, without extension.
        for first in real(&self.battle_net, FileType::is_dir) {
            for second in real(&first.path(), FileType::is_dir) {
                for entry in real(&second.path(), FileType::is_file) {
                    files += 1;
                    if files > MAX_CACHE_FILES || left == 0 || cancel.is_cancelled() {
                        return self.ordered(found);
                    }
                    let Ok(about) = entry.metadata() else {
                        continue;
                    };
                    if about.len() > MAX_CATALOGUE.min(left) {
                        continue;
                    }
                    let Some(bytes) = catalogue_bytes(&entry.path()) else {
                        continue;
                    };
                    left = left.saturating_sub(bytes.len() as u64);
                    let written = about.modified().unwrap_or(SystemTime::UNIX_EPOCH);
                    for (key, hash) in named_images(&bytes, code) {
                        let retail = key.starts_with(main);
                        found.push((retail, written, key, hash));
                    }
                }
            }
        }
        self.ordered(found)
    }

    /// The retail game first, then the newest catalogue, then the key.
    fn ordered(&self, mut found: Vec<(bool, SystemTime, String, String)>) -> Vec<PathBuf> {
        found.sort_by(|a, b| b.cmp(a));
        let mut images = Vec::new();
        for (_, _, _, hash) in found {
            let folder = self.battle_net.join(&hash[..2]);
            let inner = folder.join(&hash[2..4]);
            let image = inner.join(&hash);
            if !images.contains(&image)
                && is_folder(&folder)
                && is_folder(&inner)
                && is_file(&image)
            {
                images.push(image);
            }
        }
        images
    }
}

/// `(key, hash)` of every key art of this product in the `default` language:
/// `files > default > fenris#FENRIS_KEY_ART > hash`.
fn named_images(catalogue: &[u8], code: &str) -> Vec<(String, String)> {
    let Ok(catalogue) = serde_json::from_slice::<Value>(catalogue) else {
        return Vec::new();
    };
    let Some(files) = catalogue["files"]["default"].as_object() else {
        return Vec::new();
    };
    files
        .iter()
        .filter_map(|(key, file)| {
            let key = key.strip_prefix(code)?;
            let hash = file["hash"].as_str()?;
            // Anything but a hash could name a file elsewhere.
            let is_hash = (32..=64).contains(&hash.len())
                && hash.bytes().all(|c| matches!(c, b'0'..=b'9' | b'a'..=b'f'));
            let name = file["name"].as_str().unwrap_or_default();
            let chinese = name.contains("zhCN") || name.contains("zhTW");
            (key.contains("KEY_ART") && is_hash && !chinese)
                .then(|| (key.to_owned(), hash.to_owned()))
        })
        .collect()
}

fn entries(folder: &Path) -> Vec<PathBuf> {
    let Ok(entries) = folder.read_dir() else {
        return Vec::new();
    };
    entries
        .take(MAX_ENTRIES)
        .flatten()
        .map(|entry| entry.path())
        .collect()
}

/// Entries of a folder that are of this type themselves: a link is neither.
fn real(folder: &Path, wanted: fn(&FileType) -> bool) -> Vec<DirEntry> {
    let Ok(entries) = folder.read_dir() else {
        return Vec::new();
    };
    let mut entries: Vec<_> = entries
        .take(MAX_ENTRIES)
        .flatten()
        .filter(|entry| entry.file_type().is_ok_and(|kind| wanted(&kind)))
        .collect();
    entries.sort_by_key(DirEntry::file_name);
    entries
}

/// A real folder of this PC: a link could lead out of the cache.
fn is_folder(path: &Path) -> bool {
    Place::of(path) == Place::Local && path.symlink_metadata().is_ok_and(|entry| entry.is_dir())
}

fn is_file(path: &Path) -> bool {
    Place::of(path) == Place::Local && path.symlink_metadata().is_ok_and(|entry| entry.is_file())
}

/// The whole file if it starts as a JSON object: most files are images.
fn catalogue_bytes(file: &Path) -> Option<Vec<u8>> {
    let mut file = File::open(file).ok()?;
    let mut bytes = vec![0];
    file.read_exact(&mut bytes).ok()?;
    if bytes != b"{" {
        return None;
    }
    file.take(MAX_CATALOGUE).read_to_end(&mut bytes).ok()?;
    Some(bytes)
}

/// The content of a local file of `limit` bytes at most.
pub(super) fn read(path: &Path, limit: u64) -> Option<Vec<u8>> {
    if Place::of(path) != Place::Local {
        return None;
    }
    let mut bytes = Vec::new();
    let read = File::open(path)
        .ok()?
        .take(limit + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    (read as u64 <= limit).then_some(bytes)
}

#[cfg(test)]
pub(super) mod tests {
    use std::time::Duration;

    use tempfile::TempDir;

    use super::*;
    use crate::sources::place::tests::{junction, refused};
    use crate::sources::tests::write;

    const CACHE: &str = r"LocalAppData\Battle.net\Cache";

    /// An invented catalogue, written `minutes` after the others.
    pub(in crate::covers) fn catalogue(
        root: &Path,
        hash: &str,
        minutes: u64,
        files: &[(&str, &str, &str)],
    ) {
        let entries: serde_json::Map<String, Value> = files
            .iter()
            .map(|(key, hash, name)| {
                let file = serde_json::json!({ "hash": hash, "name": name });
                ((*key).to_owned(), file)
            })
            .collect();
        let text = serde_json::json!({ "files": {
            "default": entries,
            "zhCN": { "fenris#FENRIS_KEY_ART": { "hash": "c".repeat(32) } },
        }});
        let path = cached(root, hash);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, text.to_string()).unwrap();
        let time = SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000 + minutes * 60);
        let file = File::options().write(true).open(&path).unwrap();
        file.set_modified(time).unwrap();
    }

    pub(in crate::covers) fn cached(root: &Path, hash: &str) -> PathBuf {
        root.join(CACHE)
            .join(&hash[..2])
            .join(&hash[2..4])
            .join(hash)
    }

    fn names(root: &Path, images: Vec<PathBuf>) -> Vec<String> {
        images
            .iter()
            .map(|path| {
                let path = path.strip_prefix(root).unwrap();
                path.to_string_lossy().into_owned()
            })
            .collect()
    }

    #[test]
    fn steam_files_are_found_in_every_layout_french_first() {
        let root = TempDir::new().unwrap();
        let cache = r"Steam\appcache\librarycache\10";
        for file in [
            r"library_600x900.jpg",
            r"library_hero_blur.jpg",
            r"header.jpg",
            r"bbb\library_600x900_french.jpg",
            r"aaa\library_capsule.jpg",
            r"aaa\library_hero.jpg",
            r"aaa\deeper\library_hero.jpg",
        ] {
            write(root.path(), &format!(r"{cache}\{file}"), "x");
        }
        let caches = Caches::under(root.path());
        let under = root.path().join(cache);
        assert_eq!(
            names(&under, caches.steam_images(10, Kind::Cover)),
            [
                r"bbb\library_600x900_french.jpg",
                "library_600x900.jpg",
                r"aaa\library_capsule.jpg"
            ]
        );
        assert_eq!(
            names(&under, caches.steam_images(10, Kind::Wide)),
            [r"aaa\library_hero.jpg"]
        );
        assert!(caches.steam_images(11, Kind::Cover).is_empty());
    }

    #[test]
    fn steam_links_and_network_folders_are_not_opened() {
        let root = TempDir::new().unwrap();
        write(root.path(), r"elsewhere\library_600x900.jpg", "x");
        write(
            root.path(),
            r"Steam\appcache\librarycache\10\header.jpg",
            "x",
        );
        let link = root.path().join(r"Steam\appcache\librarycache\10\sub");
        let elsewhere = root.path().join("elsewhere");
        junction(&link, &format!(r"\??\{}", elsewhere.display()));
        let app = root.path().join(r"Steam\appcache\librarycache\20");
        junction(&app, &format!(r"\??\{}", elsewhere.display()));
        let mut caches = Caches::under(root.path());
        assert!(caches.steam_images(10, Kind::Cover).is_empty());
        assert!(caches.steam_images(20, Kind::Cover).is_empty());
        for path in refused(&root.path().join("Steam")) {
            caches.steam = Some(PathBuf::from(&path));
            assert!(caches.steam_images(10, Kind::Cover).is_empty(), "{path}");
        }
    }

    #[test]
    fn battle_net_prefers_the_retail_game_then_the_newest_catalogue() {
        let root = TempDir::new().unwrap();
        let [old, new, classic, gone] = ["1", "2", "3", "4"].map(|digit| digit.repeat(32));
        for hash in [&old, &new, &classic] {
            std::fs::create_dir_all(cached(root.path(), hash).parent().unwrap()).unwrap();
            std::fs::write(cached(root.path(), hash), "x").unwrap();
        }
        let wow = "world_of_warcraft#";
        let key = |name: &str| format!("{wow}{name}");
        catalogue(
            root.path(),
            &"a".repeat(32),
            1,
            &[
                (&key("WOW_KEY_ART"), &old, "art.jpg"),
                (&key("WOW_KEY_ART_LATER"), &gone, "art.jpg"),
            ],
        );
        catalogue(
            root.path(),
            &"b".repeat(32),
            2,
            &[(&key("WOW_KEY_ART_NEXT"), &new, "art.jpg")],
        );
        catalogue(
            root.path(),
            &"d".repeat(32),
            3,
            &[(&key("WOW_CLASSIC_KEY_ART"), &classic, "art.jpg")],
        );
        let caches = Caches::under(root.path());
        let cancel = Cancel::default();
        let expected: Vec<_> = [&new, &old, &classic]
            .map(|hash| cached(root.path(), hash))
            .into();
        assert_eq!(caches.battle_net_images("wow", &cancel), expected);
        assert!(caches.battle_net_images("diablo4", &cancel).is_empty());
        assert!(caches.battle_net_images("other", &cancel).is_empty());
        cancel.cancel();
        assert!(caches.battle_net_images("wow", &cancel).is_empty());
    }

    #[test]
    fn battle_net_leaves_out_chinese_art_and_names_that_are_not_hashes() {
        let root = TempDir::new().unwrap();
        let chinese = "c".repeat(32);
        std::fs::create_dir_all(cached(root.path(), &chinese).parent().unwrap()).unwrap();
        std::fs::write(cached(root.path(), &chinese), "x").unwrap();
        write(root.path(), "secret", "x");
        for (index, (hash, name)) in [
            (chinese.as_str(), "art_zhCN.jpg"),
            (r"..\..\..\..\secret", "art.jpg"),
            ("é234567890123456789012345678901", "art.jpg"),
            ("ab", "art.jpg"),
        ]
        .into_iter()
        .enumerate()
        {
            catalogue(
                root.path(),
                &format!("{index}f").repeat(16),
                1,
                &[("fenris#FENRIS_KEY_ART", hash, name)],
            );
        }
        write(root.path(), &format!(r"{CACHE}\aa\bb\broken"), "{_KEY_ART");
        let caches = Caches::under(root.path());
        assert!(
            caches
                .battle_net_images("diablo4", &Cancel::default())
                .is_empty()
        );
    }

    #[test]
    fn battle_net_does_not_follow_links_under_its_cache() {
        let root = TempDir::new().unwrap();
        let other = TempDir::new().unwrap();
        let hash = "1".repeat(32);
        let files = [("fenris#FENRIS_KEY_ART", hash.as_str(), "art.jpg")];
        catalogue(other.path(), &"a".repeat(32), 1, &files);
        std::fs::create_dir_all(cached(other.path(), &hash).parent().unwrap()).unwrap();
        std::fs::write(cached(other.path(), &hash), "x").unwrap();
        for folder in ["aa", "11"] {
            let link = root.path().join(CACHE).join(folder);
            let target = other.path().join(CACHE).join(folder);
            junction(&link, &format!(r"\??\{}", target.display()));
        }
        let images = Caches::under(root.path()).battle_net_images("diablo4", &Cancel::default());
        assert!(images.is_empty());
    }

    #[test]
    fn without_any_store_nothing_is_looked_for() {
        let none = Caches::none();
        assert!(none.steam_images(900_001, Kind::Cover).is_empty());
        assert_ne!(Place::of(&none.battle_net), Place::Local);
    }

    #[test]
    fn a_battle_net_cache_on_the_network_is_not_opened() {
        let root = TempDir::new().unwrap();
        let mut caches = Caches::under(root.path());
        for path in refused(root.path()) {
            caches.battle_net = PathBuf::from(&path);
            let images = caches.battle_net_images("diablo4", &Cancel::default());
            assert!(images.is_empty(), "{path}");
        }
    }
}
