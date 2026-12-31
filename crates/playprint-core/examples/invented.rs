//! Invented data for a validation: stores, pictures drawn here, and a database
//! whose sessions end today. Nothing comes from this PC.
//!
//!   cargo run --release -p playprint-core --example invented -- <empty folder>
//!
//! It writes `playprint.db` and `magasins`, to give to `PLAYPRINT_TEST_STORES`.
//! The first two games have no picture there, and AppIDs that Steam knows: they
//! are the only ones a validation may ask for.

use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use image::{Rgb, RgbImage};
use playprint_core::engine::{Change, GameId};
use playprint_core::path::normalize;
use playprint_core::sources::SourceId;
use playprint_core::store::{FoundTitle, Store};

const MINUTE: i64 = 60_000;
const DAY: i64 = 24 * 60 * MINUTE;

/// AppID, name, folder, and which pictures Steam would keep.
const GAMES: [(u32, &str, &str, bool, bool); 6] = [
    (49_520, "Comète Zéro", "Comete Zero", false, false),
    (
        1_055_540,
        "L'Île aux Merles",
        "Ile aux Merles",
        false,
        false,
    ),
    (900_001, "Lune Rousse", "Lune Rousse", true, true),
    (900_002, "Hiver Pâle", "Hiver Pale", true, false),
    (
        900_003,
        "Étoile & Potager",
        "Etoile et Potager",
        false,
        false,
    ),
    (900_004, "Pas Encore Joué", "Pas Encore Joue", true, true),
];

fn main() -> Result<(), Box<dyn Error>> {
    let folder = std::env::args().nth(1).ok_or("Which folder?")?;
    let folder = std::path::absolute(folder)?;
    let stores = folder.join("magasins");
    let database = folder.join("playprint.db");
    if stores.exists() || database.exists() {
        return Err("This folder already holds invented data.".into());
    }
    let now = i64::try_from(SystemTime::now().duration_since(UNIX_EPOCH)?.as_millis())?;

    let mut found = Vec::new();
    for game in GAMES {
        found.push(install(&stores.join("Steam"), game)?);
    }
    let libraries = format!(
        "\"libraryfolders\"\n{{\n\t\"0\"\n\t{{\n\t\t\"path\"\t\t\"{}\"\n\t}}\n}}\n",
        stores.join("Steam").to_string_lossy().replace('\\', "\\\\")
    );
    fs::write(
        stores.join(r"Steam\steamapps\libraryfolders.vdf"),
        libraries,
    )?;

    let mut store = Store::open(&database)?;
    store.finish_first_launch(true, None, None)?;
    store.apply_titles(SourceId::Steam, &found, true, now - 40 * DAY)?;
    let ids = GAMES.map(|(_, name, ..)| id_of(&store, name));
    let [comet, island, moon, winter, star, _] = ids.map(Option::unwrap_or_default);
    // Days ago, minutes played.
    for (game, played) in [
        (comet, [(1, 84), (2, 47), (4, 131), (9, 62), (20, 95)]),
        (moon, [(0, 38), (3, 112), (5, 26), (12, 74), (33, 150)]),
        (island, [(2, 55), (6, 40), (8, 33), (15, 21), (16, 90)]),
        (winter, [(4, 18), (10, 64), (11, 45), (25, 30), (38, 77)]),
    ] {
        for (days, minutes) in played {
            let start = now - days * DAY - 180 * MINUTE;
            play(&mut store, game, &[(start, minutes * MINUTE)])?;
        }
    }
    // One with an interruption, one too short to count.
    let start = now - DAY - 400 * MINUTE;
    let parts = [(start, 25 * MINUTE), (start + 26 * MINUTE, 40 * MINUTE)];
    play(&mut store, star, &parts)?;
    play(&mut store, star, &[(now - 7 * DAY, 12_000)])?;
    store.set_ignored(winter, true)?;
    println!(
        "{} games, {} sessions",
        GAMES.len(),
        store.sessions()?.len()
    );
    Ok(())
}

fn id_of(store: &Store, name: &str) -> Option<GameId> {
    let games = store.games().ok()?;
    Some(games.iter().find(|game| game.name == name)?.id)
}

fn play(store: &mut Store, game: GameId, parts: &[(i64, i64)]) -> Result<(), Box<dyn Error>> {
    let mut changes = vec![Change::Open { game }];
    for &(start_utc_ms, duration) in parts {
        changes.push(Change::StartSegment { start_utc_ms });
        changes.push(Change::Extend {
            end_utc_ms: start_utc_ms + duration,
            duration_ms: duration.unsigned_abs(),
        });
    }
    changes.push(Change::Close);
    Ok(store.apply(&changes)?)
}

/// The files Steam would leave, and what the detection will say about them.
fn install(
    steam: &Path,
    (app, name, folder, cover, wide): (u32, &str, &str, bool, bool),
) -> Result<FoundTitle, Box<dyn Error>> {
    let place: PathBuf = steam.join(r"steamapps\common").join(folder);
    fs::create_dir_all(&place)?;
    let file = place.join("jeu.exe");
    fs::write(&file, "An invented game.")?;
    fs::write(
        steam.join(format!(r"steamapps\appmanifest_{app}.acf")),
        format!(
            "\"AppState\"\n{{\n\t\"appid\"\t\t\"{app}\"\n\t\"name\"\t\t\"{name}\"\n\
             \t\"StateFlags\"\t\t\"4\"\n\t\"installdir\"\t\t\"{folder}\"\n}}\n"
        ),
    )?;
    let pictures = steam.join(r"appcache\librarycache").join(app.to_string());
    fs::create_dir_all(&pictures)?;
    if cover {
        draw(600, 900, app).save(pictures.join("library_600x900.jpg"))?;
    }
    if wide {
        draw(1920, 620, app).save(pictures.join("library_hero.jpg"))?;
    }
    let (folder, file) = (place.to_string_lossy(), file.to_string_lossy());
    Ok(FoundTitle {
        id: app.to_string(),
        name: name.into(),
        folder_key: normalize(&folder),
        file_keys: vec![normalize(&file)],
        folder: folder.into(),
        file: Some(file.into()),
        known: false,
        programs: vec!["jeu.exe".into()],
    })
}

/// Bands of one colour: enough to tell a picture, its crop and its game.
fn draw(width: u32, height: u32, app: u32) -> RgbImage {
    let colours = [[196, 84, 58], [58, 118, 196], [92, 158, 84], [150, 92, 180]];
    let [red, green, blue] = colours[app as usize % colours.len()];
    RgbImage::from_fn(width, height, |x, y| {
        let band = u8::try_from((x + y) / 90 % 4).unwrap_or(0) * 14;
        Rgb([red, green, blue].map(|part: u8| part.saturating_add(band)))
    })
}
