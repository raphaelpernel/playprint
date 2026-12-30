//! Steam: `libraryfolders.vdf`, then one `appmanifest_*.acf` per title.

use std::path::{Path, PathBuf};

use super::vdf::{self, Block};
use super::{
    Files, Found, Place, Scan, SourceId, SourceState, Title, Unreadable, clean_name, folder,
    read_text,
};
use crate::path::normalize;

/// `StateFlags`: every file is there. Absent during a first download.
const FULLY_INSTALLED: u64 = 4;

/// Well-known entries that are not games and whose name does not tell.
const NOT_GAMES: &[&str] = &[
    "228980",  // Steamworks Common Redistributables
    "250820",  // SteamVR
    "365670",  // Blender
    "431960",  // Wallpaper Engine
    "629520",  // Soundpad
    "1905180", // OBS Studio
];

pub fn scan(steam: Option<&Path>) -> Scan {
    let Some(steam) = steam else {
        return Scan::empty(SourceId::Steam, SourceState::Missing);
    };
    if Place::of(steam) == Place::Network {
        return Scan::of(SourceId::Steam, Vec::new(), 0, 1);
    }
    // Steam is known to Windows but its folder is not there: unplugged drive.
    if Place::of(steam) != Place::Local || !steam.is_dir() {
        return Scan::empty(SourceId::Steam, SourceState::Unreadable);
    }
    let mut titles: Vec<Title> = Vec::new();
    let (mut unread, mut network) = (0, 0);
    let others = libraries(&steam.join(r"steamapps\libraryfolders.vdf"));
    unread += usize::from(others.is_none());

    let mut seen = Vec::new();
    for library in std::iter::once(steam.to_path_buf()).chain(others.unwrap_or_default()) {
        let key = normalize(&library.to_string_lossy());
        if seen.contains(&key) {
            continue;
        }
        seen.push(key);
        let apps = library.join("steamapps");
        match Place::of(&apps) {
            Place::Local => {}
            Place::Network => {
                network += 1;
                continue;
            }
            Place::Unknown => {
                unread += 1;
                continue;
            }
        }
        let Ok(files) = apps.read_dir() else {
            unread += usize::from(apps.exists());
            continue;
        };
        for file in files.flatten() {
            let name = file.file_name().to_string_lossy().to_lowercase();
            if !name.starts_with("appmanifest_") || !name.ends_with(".acf") {
                continue;
            }
            match title(&file.path(), &apps) {
                Ok(Found::Game(title)) if titles.iter().all(|known| known.id != title.id) => {
                    titles.push(title);
                }
                Ok(Found::Network) => network += 1,
                Ok(_) => {}
                Err(Unreadable) => unread += 1,
            }
        }
    }
    Scan::of(SourceId::Steam, titles, unread, network)
}

fn libraries(file: &Path) -> Option<Vec<PathBuf>> {
    let file = vdf::parse(&read_text(file)?)?;
    let entries = file.block("libraryfolders")?;
    let folders = entries.0.iter().filter_map(|(key, value)| {
        key.parse::<u32>().ok()?;
        match value {
            vdf::Value::Block(library) => library.text("path"),
            // Before 2021.
            vdf::Value::Text(path) => Some(path.as_str()),
        }
    });
    Some(folders.map(PathBuf::from).collect())
}

fn title(manifest: &Path, apps: &Path) -> Result<Found, Unreadable> {
    let file = read_text(manifest)
        .and_then(|text| vdf::parse(&text))
        .ok_or(Unreadable)?;
    let app: &Block = file.block("AppState").ok_or(Unreadable)?;
    let text = |key| app.text(key).ok_or(Unreadable);
    let id = text("appid")?;
    let flags: u64 = text("StateFlags")?.parse().map_err(|_| Unreadable)?;
    let name = clean_name(text("name")?).ok_or(Unreadable)?;
    let install = text("installdir")?;
    // Anything but one plain name would lead out of the title's own folder.
    if !id.bytes().all(|c| c.is_ascii_digit())
        || id.is_empty()
        || install.trim_matches(['.', ' ']).is_empty()
        || install.contains(['/', '\\', ':'])
    {
        return Err(Unreadable);
    }
    if flags & FULLY_INSTALLED == 0 || is_not_a_game(id, &name) {
        return Ok(Found::Nothing);
    }
    let folder = apps.join("common").join(install);
    match Place::of(&folder) {
        Place::Local => {}
        Place::Network => return Ok(Found::Network),
        Place::Unknown => return Err(Unreadable),
    }
    if !folder.is_dir() {
        return Ok(Found::Nothing);
    }
    Ok(Found::Game(Title {
        id: id.to_owned(),
        name,
        files: Files::Folder(folder::list(&folder)),
        folder,
        hint: None,
    }))
}

fn is_not_a_game(id: &str, name: &str) -> bool {
    let name = name.to_lowercase();
    // "Proton 9.0" is a tool; "Proton Pulse" is a game.
    let proton = name.strip_prefix("proton ").is_some_and(|rest| {
        rest.starts_with(|c: char| c.is_ascii_digit())
            || ["experimental", "hotfix", "next", "- experimental"].contains(&rest)
            || rest.ends_with("runtime")
    });
    proton
        || NOT_GAMES.contains(&id)
        || [
            "steam linux runtime",
            "steamworks ",
            "steamvr",
            "source sdk",
        ]
        .iter()
        .any(|start| name.starts_with(start))
        || ["dedicated server", "soundtrack", " sdk", "authoring tools"]
            .iter()
            .any(|end| name.ends_with(end))
}

#[cfg(test)]
mod tests {
    use tempfile::TempDir;

    use super::*;
    use crate::sources::place::tests::{junction, refused};
    use crate::sources::tests::{free_drive, write};

    fn manifest(id: &str, name: &str, folder: &str, flags: u32) -> String {
        format!(
            "\"AppState\"\n{{\n\t\"appid\"\t\t\"{id}\"\n\t\"name\"\t\t\"{name}\"\n\t\"StateFlags\"\t\t\"{flags}\"\n\t\"installdir\"\t\t\"{folder}\"\n\t\"UserConfig\"\n\t{{\n\t}}\n}}\n"
        )
    }

    fn install(library: &Path, id: &str, name: &str, folder: &str) {
        write(
            library,
            &format!(r"steamapps\appmanifest_{id}.acf"),
            &manifest(id, name, folder, 4),
        );
        write(
            library,
            &format!(r"steamapps\common\{folder}\game.exe"),
            "x",
        );
    }

    fn library_file(steam: &Path, folders: &[&str]) {
        let mut text = String::from("\"libraryfolders\"\n{\n");
        for (index, folder) in folders.iter().enumerate() {
            let folder = folder.replace('\\', r"\\");
            text += &format!(
                "\t\"{index}\"\n\t{{\n\t\t\"path\"\t\t\"{folder}\"\n\t\t\"apps\"\n\t\t{{\n\t\t\t\"10\"\t\t\"5\"\n\t\t}}\n\t}}\n"
            );
        }
        write(steam, r"steamapps\libraryfolders.vdf", &(text + "}\n"));
    }

    /// Steam and a second library, as on two drives.
    fn two_libraries() -> (TempDir, PathBuf, PathBuf) {
        let root = TempDir::new().unwrap();
        let (steam, second) = (root.path().join("Steam"), root.path().join("Second É"));
        library_file(
            &steam,
            &[&steam.to_string_lossy(), &second.to_string_lossy()],
        );
        install(&steam, "10", "Étoile & Épée", "Etoile");
        install(&second, "20", "Hollow Quest", "Hollow Quest");
        (root, steam, second)
    }

    fn names(scan: &Scan) -> Vec<&str> {
        let mut names: Vec<_> = scan.titles.iter().map(|t| t.name.as_str()).collect();
        names.sort();
        names
    }

    #[test]
    fn finds_the_titles_of_every_library() {
        let (_root, steam, second) = two_libraries();
        let scan = scan(Some(&steam));
        assert_eq!(scan.state, SourceState::Ready);
        assert_eq!(names(&scan), ["Hollow Quest", "Étoile & Épée"]);
        let hollow = scan.titles.iter().find(|t| t.id == "20").unwrap();
        assert_eq!(hollow.folder, second.join(r"steamapps\common\Hollow Quest"));
        let Files::Folder(listing) = &hollow.files else {
            panic!("a folder is expected");
        };
        assert_eq!(listing.files[0].path, "game.exe");
    }

    #[test]
    fn the_older_list_of_libraries_is_read_too() {
        let (_root, steam, second) = two_libraries();
        let second = second.to_string_lossy().replace('\\', r"\\");
        let text = format!(
            "\"LibraryFolders\"\n{{\n\"TimeNextStatsReport\" \"5\"\n\"1\" \"{second}\"\n}}"
        );
        write(&steam, r"steamapps\libraryfolders.vdf", &text);
        assert_eq!(scan(Some(&steam)).titles.len(), 2);
    }

    #[test]
    fn what_is_not_an_installed_game_is_left_out() {
        let (_root, steam, _) = two_libraries();
        for (id, name) in [
            ("228980", "Steamworks Common Redistributables"),
            ("31", "Proton 9.0 (Beta)"),
            ("32", "Proton Experimental"),
            ("33", "Proton EasyAntiCheat Runtime"),
            ("34", "Steam Linux Runtime 3.0 (sniper)"),
            ("35", "Hollow Quest Dedicated Server"),
            ("250820", "SteamVR"),
        ] {
            install(&steam, id, name, name);
        }
        install(&steam, "40", "Proton Pulse", "Proton Pulse");
        write(
            &steam,
            r"steamapps\appmanifest_41.acf",
            &manifest("41", "En cours", "Etoile", 1026),
        );
        write(
            &steam,
            r"steamapps\appmanifest_42.acf",
            &manifest("42", "Absent", "Absent", 4),
        );
        let scan = scan(Some(&steam));
        assert_eq!(
            names(&scan),
            ["Hollow Quest", "Proton Pulse", "Étoile & Épée"]
        );
        assert_eq!(scan.state, SourceState::Ready);
    }

    #[test]
    fn a_damaged_entry_affects_only_itself() {
        let (_root, steam, _) = two_libraries();
        let bad = |id: u32, text: &str| {
            write(&steam, &format!(r"steamapps\appmanifest_{id}.acf"), text);
        };
        for (id, folder) in [
            (50, ""),
            (51, ".."),
            (52, r"C:\\Windows"),
            (53, r"..\\.."),
            (54, "."),
        ] {
            bad(id, &manifest(&id.to_string(), "Piège", folder, 4));
        }
        bad(55, "");
        bad(56, "\"AppState\"\n{\n\t\"appid\"\t\t\"56\"\n\t\"na");
        bad(57, "\0\0\0\0");
        bad(58, &manifest("58", "", "Etoile", 4));
        let scan = scan(Some(&steam));
        assert_eq!(scan.titles.len(), 2);
        assert_eq!(scan.state, SourceState::Partial { unread: 9 });
    }

    #[test]
    fn a_damaged_or_missing_list_keeps_the_main_library() {
        let (_root, steam, _) = two_libraries();
        for text in ["", "\"other\" { }", "\"libraryfolders\" {"] {
            write(&steam, r"steamapps\libraryfolders.vdf", text);
            let scan = scan(Some(&steam));
            assert_eq!(names(&scan), ["Étoile & Épée"]);
            assert_eq!(scan.state, SourceState::Partial { unread: 1 });
        }
        std::fs::remove_file(steam.join(r"steamapps\libraryfolders.vdf")).unwrap();
        assert_eq!(scan(Some(&steam)).state, SourceState::Partial { unread: 1 });
    }

    #[test]
    fn an_unplugged_library_is_told_and_a_deleted_one_is_not() {
        let (root, steam, second) = two_libraries();
        let main = steam.to_string_lossy();
        library_file(&steam, &[&main, &format!(r"{}SteamLibrary", free_drive())]);
        assert_eq!(scan(Some(&steam)).state, SourceState::Partial { unread: 1 });
        library_file(
            &steam,
            &[&main, &root.path().join("deleted").to_string_lossy()],
        );
        assert_eq!(scan(Some(&steam)).state, SourceState::Ready);
        // The same library, spelled twice.
        library_file(&steam, &[&main.to_uppercase(), &second.to_string_lossy()]);
        assert_eq!(scan(Some(&steam)).titles.len(), 2);
    }

    #[test]
    fn without_steam_there_is_nothing_to_say() {
        assert_eq!(scan(None).state, SourceState::Missing);
        let gone = PathBuf::from(format!(r"{}Steam", free_drive()));
        assert_eq!(scan(Some(&gone)).state, SourceState::Unreadable);
    }

    #[test]
    fn a_library_on_the_network_affects_only_itself() {
        let (_root, steam, second) = two_libraries();
        let main = steam.to_string_lossy();
        for path in refused(&second) {
            library_file(&steam, &[&main, &path]);
            let scan = scan(Some(&steam));
            assert_eq!(names(&scan), ["Étoile & Épée"], "{path}");
            assert_eq!((scan.state, scan.network), (SourceState::Ready, 1));
            assert!(!scan.is_complete());
        }
        let local = format!(r"\\?\{}", second.display());
        library_file(&steam, &[&main, &local]);
        let scan = scan(Some(&steam));
        assert_eq!((scan.titles.len(), scan.network), (2, 0));
        assert!(scan.is_complete());
    }

    #[test]
    fn a_game_linked_to_the_network_affects_only_itself() {
        let (_root, steam, _) = two_libraries();
        install(&steam, "30", "Lune", "Lune");
        let folder = steam.join(r"steamapps\common\Lune");
        std::fs::remove_dir_all(&folder).unwrap();
        junction(&folder, r"\??\UNC\nas\Lune");
        let scan = scan(Some(&steam));
        assert_eq!((scan.titles.len(), scan.network), (2, 1));
    }

    #[test]
    fn steam_itself_on_the_network_is_not_opened() {
        let (_root, steam, _) = two_libraries();
        for path in refused(&steam) {
            let scan = scan(Some(Path::new(&path)));
            assert_eq!((scan.titles.len(), scan.network), (0, 1), "{path}");
        }
    }
}
