//! Whether someone seems to be playing on this PC, in one word: no name and no
//! path ever leaves it. Store files are read as the app does, nothing is kept.
//!
//!   cargo run --release -p playprint-core --example playing
//!
//! - `game`: a window belongs to a program of an installed game;
//! - `launcher`: a store or a launcher is in front;
//! - `unknown`: Windows refuses to say what a window is, as a protected game does;
//! - `nobody`.
#[cfg(windows)]
fn main() {
    use playprint_core::observe::{Foreground, Observer};
    use playprint_core::open_windows;
    use playprint_core::path::{is_inside, normalize};
    use playprint_core::rules::is_helper;
    use playprint_core::sources::{Files, Places, scan_all};
    use playprint_core::windows::WindowsObserver;

    let open = open_windows::list();
    let keys: Vec<_> = open
        .windows
        .iter()
        .filter(|window| !window.helper)
        .map(|window| normalize(&window.path))
        .collect();
    let titles = scan_all(&Places::of_this_pc())
        .into_iter()
        .flat_map(|scan| scan.titles);
    let playing = titles.into_iter().any(|title| match &title.files {
        Files::Known(files) => files
            .iter()
            .any(|file| keys.contains(&normalize(&file.to_string_lossy()))),
        Files::Folder(_) => {
            let folder = normalize(&title.folder.to_string_lossy());
            keys.iter().any(|key| is_inside(key, &folder))
        }
    });
    let front = WindowsObserver.foreground();
    println!(
        "{}",
        match front {
            _ if playing => "game",
            Foreground::Process { path, .. } if is_helper(&path) => "launcher",
            Foreground::Denied => "unknown",
            _ if open.refused > 0 => "unknown",
            _ => "nobody",
        }
    );
}

#[cfg(not(windows))]
fn main() {}
