//! Exact comparison of Windows paths.

use std::io::{self, ErrorKind};
use std::path::Path;

/// Comparison key of an absolute Windows path: same file spelling, same key.
pub fn normalize(path: &str) -> String {
    let path = path.replace('/', "\\");
    let (prefix, rest) = if let Some(rest) = strip_prefix_ignore_case(&path, r"\\?\UNC\") {
        (r"\\", rest)
    } else if let Some(rest) = path.strip_prefix(r"\\?\") {
        ("", rest)
    } else if let Some(rest) = path.strip_prefix(r"\\") {
        (r"\\", rest)
    } else {
        ("", path.as_str())
    };

    let mut parts: Vec<&str> = Vec::new();
    for part in rest.split('\\') {
        match part {
            "" | "." => {}
            // The drive (or server) is never popped.
            ".." => {
                if parts.len() > 1 {
                    parts.pop();
                }
            }
            part => parts.push(part),
        }
    }
    format!("{prefix}{}", parts.join("\\")).to_lowercase()
}

/// Every key under which Windows may report this file: as chosen, and with
/// junctions, links and short names resolved.
pub fn keys_for(path: &Path) -> io::Result<Vec<String>> {
    let canonical = normalize(&path.canonicalize()?.to_string_lossy());
    let chosen = normalize(&std::path::absolute(path)?.to_string_lossy());
    let mut keys = vec![canonical];
    if !keys.contains(&chosen) {
        keys.push(chosen);
    }
    Ok(keys)
}

/// Whether a file or folder lies in `folder`. Both are normalized paths, and
/// `Game` does not contain `Game 2`.
pub fn is_inside(key: &str, folder: &str) -> bool {
    key.strip_prefix(folder)
        .is_some_and(|rest| rest.len() > 1 && rest.starts_with('\\'))
}

/// Whether `path` is a junction or another link: what is in it is somewhere
/// else, and a link that leads nowhere is still one.
pub(crate) fn is_link(path: &Path) -> io::Result<bool> {
    match path.symlink_metadata() {
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(false),
        about => Ok(about?.is_symlink()),
    }
}

fn strip_prefix_ignore_case<'a>(text: &'a str, prefix: &str) -> Option<&'a str> {
    let head = text.get(..prefix.len())?;
    head.eq_ignore_ascii_case(prefix)
        .then(|| &text[prefix.len()..])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spellings_of_one_file_share_a_key() {
        let key = r"c:\games\a\game.exe";
        for spelling in [
            r"C:\Games\A\Game.exe",
            "C:/Games/A/Game.exe",
            r"\\?\c:\games\a\GAME.EXE",
            r"C:\Games\B\..\A\.\game.exe",
            r"C:\Games\\A\game.exe",
        ] {
            assert_eq!(normalize(spelling), key, "{spelling}");
        }
    }

    #[test]
    fn different_files_have_different_keys() {
        let key = normalize(r"C:\Games\A\game.exe");
        for other in [
            r"C:\Games\AB\game.exe",
            r"D:\Games\A\game.exe",
            r"C:\Games\A\game.exe.exe",
            r"C:\Games\A\sub\game.exe",
        ] {
            assert_ne!(normalize(other), key, "{other}");
        }
    }

    #[test]
    fn network_paths_keep_their_server() {
        assert_eq!(normalize(r"\\?\UNC\Nas\Jeux\a.exe"), r"\\nas\jeux\a.exe");
        assert_eq!(normalize(r"\\NAS\jeux\a.exe"), r"\\nas\jeux\a.exe");
    }

    #[test]
    fn accents_fold_case_and_parents_stop_at_the_drive() {
        assert_eq!(normalize(r"C:\ÉPÉE\Été.exe"), r"c:\épée\été.exe");
        assert_eq!(normalize(r"C:\..\..\a.exe"), r"c:\a.exe");
    }

    #[test]
    fn a_folder_ends_at_its_boundary() {
        let folder = normalize(r"D:\Games\Game\");
        let inside = |path| is_inside(&normalize(path), &folder);
        assert!(inside(r"d:\games\GAME\bin\a.exe"));
        assert!(!inside(r"D:\Games\Game 2\a.exe"));
        assert!(!inside(r"D:\Games\Game"));
        assert!(!inside(r"D:\Games\Game\..\a.exe"));
        assert!(!inside(r"E:\Games\Game\a.exe"));
    }

    #[test]
    fn a_missing_file_has_no_keys() {
        assert!(keys_for(Path::new(r"C:\does-not-exist-playprint\a.exe")).is_err());
    }
}
