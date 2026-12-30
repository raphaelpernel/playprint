//! Epic Games: one `.item` file (JSON) per installed title.

use std::path::{Path, PathBuf};

use serde_json::Value;

use super::{
    Files, Found, Place, Scan, SourceId, SourceState, Title, Unreadable, clean_name, folder,
    read_text,
};

pub fn scan(manifests: &Path) -> Scan {
    let files = match manifests.read_dir() {
        Ok(files) => files,
        Err(_) if manifests.exists() => {
            return Scan::empty(SourceId::Epic, SourceState::Unreadable);
        }
        Err(_) => return Scan::empty(SourceId::Epic, SourceState::Missing),
    };
    let mut titles: Vec<Title> = Vec::new();
    let (mut unread, mut network) = (0, 0);
    for file in files.flatten() {
        let path = file.path();
        if !path
            .extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case("item"))
        {
            continue;
        }
        match title(&path) {
            Ok(Found::Game(title)) if titles.iter().all(|known| known.id != title.id) => {
                titles.push(title);
            }
            Ok(Found::Network) => network += 1,
            Ok(_) => {}
            Err(Unreadable) => unread += 1,
        }
    }
    Scan::of(SourceId::Epic, titles, unread, network)
}

fn title(manifest: &Path) -> Result<Found, Unreadable> {
    let text = read_text(manifest).ok_or(Unreadable)?;
    let item: Value =
        serde_json::from_str(text.trim_start_matches('\u{feff}')).map_err(|_| Unreadable)?;
    let text = |key: &str| item.get(key).and_then(Value::as_str);
    let id = text("AppName")
        .filter(|id| !id.is_empty())
        .ok_or(Unreadable)?;
    let name = text("DisplayName").and_then(clean_name).ok_or(Unreadable)?;
    let folder = PathBuf::from(
        text("InstallLocation")
            .ok_or(Unreadable)?
            .replace('/', "\\"),
    );
    let place = Place::of(&folder);
    // A drive alone would make a game of everything on it.
    if place != Place::Network
        && (!folder.is_absolute()
            || folder.components().any(|part| part.as_os_str() == "..")
            || folder.file_name().is_none())
    {
        return Err(Unreadable);
    }

    let extension = text("MainGameAppName").is_some_and(|main| !main.is_empty() && main != id);
    let categories = item.get("AppCategories").and_then(Value::as_array);
    let game = categories.is_none_or(|all| all.is_empty() || all.iter().any(|one| one == "games"));
    let unfinished = item.get("bIsIncompleteInstall") == Some(&Value::Bool(true));
    if extension || !game || unfinished {
        return Ok(Found::Nothing);
    }
    match place {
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
        hint: text("LaunchExecutable")
            .map(|file| file.replace('/', "\\"))
            // Only compared with the files found in the folder, never opened.
            .filter(|file| !file.is_empty()),
    }))
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    use tempfile::TempDir;

    use super::*;
    use crate::sources::place::tests::refused;
    use crate::sources::tests::{free_drive, write};

    fn item(root: &Path, id: &str) -> Value {
        json!({
            "FormatVersion": 0,
            "bIsIncompleteInstall": false,
            "LaunchExecutable": "Bin/Start.exe",
            "DisplayName": "Étoile & Épée",
            "InstallLocation": root.join("Etoile").to_string_lossy().replace('\\', "/"),
            "AppName": id,
            "MainGameAppName": id,
            "AppCategories": ["public", "games", "applications"],
        })
    }

    fn save(root: &Path, file: &str, item: &Value) {
        write(root, &format!(r"Manifests\{file}.item"), &item.to_string());
    }

    fn store() -> TempDir {
        let root = TempDir::new().unwrap();
        write(root.path(), r"Etoile\Bin\Start.exe", "x");
        save(root.path(), "one", &item(root.path(), "Star"));
        root
    }

    fn read(root: &TempDir) -> Scan {
        scan(&root.path().join("Manifests"))
    }

    #[test]
    fn reads_the_name_the_folder_and_the_listed_file() {
        let root = store();
        write(root.path(), r"Manifests\Pending\two.item", "{");
        write(root.path(), r"Manifests\notes.txt", "{");
        let scan = read(&root);
        assert_eq!(scan.state, SourceState::Ready);
        let [title] = &scan.titles[..] else {
            panic!("one title expected");
        };
        assert_eq!(
            (title.id.as_str(), title.name.as_str()),
            ("Star", "Étoile & Épée")
        );
        assert_eq!(title.folder, root.path().join("Etoile"));
        assert_eq!(title.hint.as_deref(), Some(r"Bin\Start.exe"));
    }

    #[test]
    fn extensions_engines_and_unfinished_installations_are_left_out() {
        let root = store();
        let change = |file: &str, key: &str, value: Value| {
            let mut item = item(root.path(), file);
            item[key] = value;
            save(root.path(), file, &item);
        };
        change("dlc", "MainGameAppName", json!("Star"));
        change("engine", "AppCategories", json!(["public", "engines"]));
        change("download", "bIsIncompleteInstall", json!(true));
        change(
            "deleted",
            "InstallLocation",
            json!(root.path().join("deleted")),
        );
        let scan = read(&root);
        assert_eq!((scan.titles.len(), scan.state), (1, SourceState::Ready));
    }

    #[test]
    fn a_damaged_manifest_affects_only_itself() {
        let root = store();
        for (file, text) in [
            ("a", ""),
            ("b", "{\"AppName\": \"x\""),
            ("c", "[]"),
            ("d", "\0"),
        ] {
            write(root.path(), &format!(r"Manifests\{file}.item"), text);
        }
        for (index, (key, value)) in [
            ("InstallLocation", json!("C:\\")),
            ("InstallLocation", json!("")),
            ("InstallLocation", json!(r"Games\Relative")),
            ("InstallLocation", json!(r"C:\Games\..\..")),
            ("InstallLocation", json!(format!("{}Games", free_drive()))),
            ("DisplayName", json!(12)),
            ("AppName", json!(null)),
        ]
        .into_iter()
        .enumerate()
        {
            let mut item = item(root.path(), "bad");
            item[key] = value;
            save(root.path(), &format!("bad{index}"), &item);
        }
        let scan = read(&root);
        assert_eq!(scan.titles.len(), 1);
        assert_eq!(scan.state, SourceState::Partial { unread: 11 });
    }

    #[test]
    fn a_manifest_with_the_bare_minimum_is_enough() {
        let root = store();
        let folder = root.path().join("Etoile");
        let text = json!({ "AppName": "Bare", "DisplayName": "Nu", "InstallLocation": folder });
        write(
            root.path(),
            r"Manifests\bare.item",
            &format!("\u{feff}{text}"),
        );
        let scan = read(&root);
        assert_eq!((scan.titles.len(), scan.state), (2, SourceState::Ready));
    }

    #[test]
    fn without_epic_there_is_nothing_to_say() {
        let root = TempDir::new().unwrap();
        assert_eq!(read(&root).state, SourceState::Missing);
    }

    #[test]
    fn a_game_on_the_network_affects_only_itself() {
        let root = store();
        for path in refused(&root.path().join("Etoile")) {
            let mut item = item(root.path(), "Far");
            item["InstallLocation"] = json!(path);
            save(root.path(), "far", &item);
            let scan = read(&root);
            assert_eq!(scan.titles.len(), 1, "{path}");
            assert_eq!(scan.titles[0].id, "Star");
            assert_eq!((scan.state, scan.network), (SourceState::Ready, 1));
            assert!(!scan.is_complete());
        }
        let mut item = item(root.path(), "Far");
        item["InstallLocation"] = json!(format!(r"\\?\{}", root.path().join("Etoile").display()));
        save(root.path(), "far", &item);
        let scan = read(&root);
        assert_eq!((scan.titles.len(), scan.network), (2, 0));
    }

    /// The listed program is only compared with the files of the folder.
    #[test]
    fn a_listed_program_on_the_network_is_never_a_file_to_open() {
        let root = store();
        for path in refused(&root.path().join(r"Etoile\Bin\Start.exe")) {
            let mut item = item(root.path(), "Star");
            item["LaunchExecutable"] = json!(path);
            save(root.path(), "one", &item);
            let scan = read(&root);
            let Files::Folder(listing) = &scan.titles[0].files else {
                panic!("a folder is expected");
            };
            let decision = crate::rules::decide(listing, scan.titles[0].hint.as_deref());
            let expected = crate::rules::Decision::Game(r"Bin\Start.exe".into());
            assert_eq!((decision, scan.network), (expected, 0), "{path}");
        }
    }
}
