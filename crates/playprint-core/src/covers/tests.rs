//! Invented stores, images made here and a network that only exists here.

use image::ImageFormat;
use tempfile::TempDir;

use super::local::tests::{cached, catalogue};
use super::online::tests::{Fake, results};
use super::picture::tests::picture;
use super::*;
use crate::sources::tests::write;

const NOW: i64 = 1_800_000_000_000;
const MINUTE: i64 = 60_000;
const DAY: i64 = 24 * 60 * MINUTE;
const YES: Consent = Consent {
    download: true,
    confirmed: true,
};

/// The stores and the covers folder of one invented PC.
struct Pc(TempDir);

impl Pc {
    fn new() -> Self {
        Self(TempDir::new().unwrap())
    }

    fn folder(&self) -> PathBuf {
        self.0.path().join("covers")
    }

    fn covers(&self, network: &Fake) -> Covers {
        let caches = Caches::under(self.0.path());
        Covers::new(self.folder(), caches, Box::new(network.clone()))
    }

    fn put(&self, relative: &str, bytes: &[u8]) -> PathBuf {
        let path = self.0.path().join(relative);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, bytes).unwrap();
        path
    }

    fn steam_cache(&self, app: u32, file: &str, width: u32, height: u32) {
        let relative = format!(r"Steam\appcache\librarycache\{app}\{file}");
        self.put(&relative, &picture(width, height, ImageFormat::Jpeg));
    }

    fn battle_net(&self, width: u32, height: u32) {
        let hash = "1".repeat(32);
        let files = [("fenris#FENRIS_KEY_ART", hash.as_str(), "art.jpg")];
        catalogue(self.0.path(), &"a".repeat(32), 1, &files);
        let image = cached(self.0.path(), &hash);
        std::fs::create_dir_all(image.parent().unwrap()).unwrap();
        std::fs::write(image, picture(width, height, ImageFormat::Jpeg)).unwrap();
    }
}

fn steam<'a>(app: &'a str) -> Game<'a> {
    Game {
        id: 1,
        name: "Lune Rouge",
        source: Some((SourceId::Steam, app)),
        consent: YES,
    }
}

fn manual(name: &str) -> Game<'_> {
    Game {
        id: 2,
        name,
        source: None,
        consent: YES,
    }
}

/// Every address of a cover or of a wide image answers with a small picture.
fn online() -> Fake {
    Fake::new(|url| {
        Ok(Reply::Body(if url.contains("storesearch") {
            results(&[("app", "Lune Rouge", 10)])
        } else if url.ends_with("library_hero.jpg") {
            picture(96, 31, ImageFormat::Jpeg)
        } else {
            picture(60, 90, ImageFormat::Jpeg)
        }))
    })
}

fn offline() -> Fake {
    Fake::new(|_| Err(Failed))
}

fn fetch(covers: &Covers, game: &Game, now: i64) -> Art {
    covers.fetch(game, now, &Cancel::default())
}

fn size(image: &Option<Image>) -> Option<(u32, u32, Origin)> {
    image.as_ref().map(|i| (i.width, i.height, i.origin))
}

#[test]
fn the_first_valid_source_wins() {
    let pc = Pc::new();
    let network = online();
    let covers = pc.covers(&network);
    let mine = pc.put("mine.png", &picture(30, 40, ImageFormat::Png));
    pc.steam_cache(10, "library_600x900.jpg", 20, 30);
    pc.steam_cache(10, "library_hero.jpg", 96, 31);
    covers.set_player_image(1, &mine).unwrap();

    let art = fetch(&covers, &steam("10"), NOW);
    assert_eq!(size(&art.cover), Some((30, 40, Origin::Player)));
    assert_eq!(size(&art.wide), Some((96, 31, Origin::SteamCache)));

    covers.remove_player_image(1).unwrap();
    let art = fetch(&covers, &steam("10"), NOW);
    assert_eq!(size(&art.cover), Some((20, 30, Origin::SteamCache)));
    assert_eq!(network.count(), 0);
}

#[test]
fn the_page_gets_the_image_alone_and_never_a_damaged_one() {
    let pc = Pc::new();
    let covers = pc.covers(&offline());
    pc.steam_cache(10, "library_600x900.jpg", 20, 30);
    pc.steam_cache(10, "library_hero.jpg", 96, 31);
    assert_eq!(covers.bytes(1, false), None);
    let art = fetch(&covers, &steam("10"), NOW);
    let (cover, kind) = covers.bytes(1, false).unwrap();
    assert_eq!(kind, "image/jpeg");
    // It ends where the JPEG ends: what is written after it stays here.
    assert!(cover.ends_with(&[0xff, 0xd9]));
    assert!(covers.bytes(1, true).unwrap().0 != cover);
    let mine = pc.put("mine.png", &picture(30, 40, ImageFormat::Png));
    covers.set_player_image(1, &mine).unwrap();
    assert_ne!(
        covers.bytes(1, false).unwrap().0,
        cover,
        "the player's first"
    );
    covers.remove_player_image(1).unwrap();
    std::fs::write(art.cover.unwrap().path, b"damaged").unwrap();
    assert_eq!(covers.bytes(1, false), None);
    assert_eq!(covers.bytes(2, false), None);
}

#[test]
fn a_damaged_cache_file_gives_way_to_the_next_source() {
    let pc = Pc::new();
    let network = online();
    pc.put(
        r"Steam\appcache\librarycache\10\library_600x900.jpg",
        b"damaged",
    );
    let art = fetch(&pc.covers(&network), &steam("10"), NOW);
    assert_eq!(size(&art.cover), Some((60, 90, Origin::SteamOnline)));
}

#[test]
fn battle_net_games_use_its_cache() {
    let pc = Pc::new();
    pc.battle_net(60, 80);
    let network = online();
    let mut game = manual("Diablo IV");
    game.source = Some((SourceId::BattleNet, "diablo4"));
    let art = fetch(&pc.covers(&network), &game, NOW);
    assert_eq!(size(&art.cover), Some((60, 80, Origin::BattleNetCache)));
    assert_eq!((art.wide, network.count()), (None, 0));
}

#[test]
fn nothing_leaves_without_both_permissions() {
    let pc = Pc::new();
    let network = online();
    let covers = pc.covers(&network);
    for (download, confirmed) in [(false, false), (true, false), (false, true)] {
        for mut game in [steam("10"), manual("Lune Rouge")] {
            game.consent = Consent {
                download,
                confirmed,
            };
            let art = fetch(&covers, &game, NOW);
            assert_eq!(art.missing, Some(Missing::NotAllowed));
            assert_eq!((art.cover, art.wide), (None, None));
        }
    }
    assert_eq!(
        Consent::default(),
        Consent {
            download: false,
            confirmed: false
        }
    );
    assert_eq!(network.count(), 0);
    assert!(!pc.folder().exists());
}

#[test]
fn downloaded_once_then_kept_even_offline() {
    let pc = Pc::new();
    let network = online();
    let art = fetch(&pc.covers(&network), &steam("10"), NOW);
    assert_eq!(size(&art.cover), Some((60, 90, Origin::SteamOnline)));
    assert_eq!(size(&art.wide), Some((96, 31, Origin::SteamOnline)));
    assert_eq!(
        art.cover.as_ref().unwrap().path,
        pc.folder().join(r"1\cover.jpg")
    );
    assert_eq!(network.count(), 2);

    let unplugged = offline();
    let covers = pc.covers(&unplugged);
    let mut game = steam("10");
    game.consent = Consent::default();
    assert_eq!(fetch(&covers, &game, NOW + 100 * DAY), art);
    assert_eq!(covers.kept(1), art);
    assert_eq!(unplugged.count(), 0);
    // Only final names are left.
    let mut files: Vec<_> = std::fs::read_dir(pc.folder().join("1"))
        .unwrap()
        .map(|file| file.unwrap().file_name().into_string().unwrap())
        .collect();
    files.sort();
    assert_eq!(files, ["cover.jpg", "state.json", "wide.jpg"]);
}

#[test]
fn a_game_without_appid_is_searched_by_its_identical_title() {
    let pc = Pc::new();
    let network = online();
    let art = fetch(&pc.covers(&network), &manual("LUNE ROUGE®"), NOW);
    assert_eq!(size(&art.cover), Some((60, 90, Origin::SteamOnline)));
    assert_eq!(art.wide, None);
    assert_eq!(network.count(), 2);

    let network = online();
    let other = Game {
        id: 3,
        ..manual("Lune")
    };
    let art = fetch(&pc.covers(&network), &other, NOW);
    assert_eq!(art.missing, Some(Missing::NotFound));
    assert_eq!(network.count(), 1);
}

#[test]
fn a_searched_game_takes_the_steam_cache_before_downloading() {
    let pc = Pc::new();
    pc.steam_cache(10, "library_600x900.jpg", 20, 30);
    let network = online();
    let art = fetch(&pc.covers(&network), &manual("Lune Rouge"), NOW);
    assert_eq!(size(&art.cover), Some((20, 30, Origin::SteamCache)));
    assert_eq!(network.count(), 1);
}

#[test]
fn an_absence_is_remembered_then_asked_again() {
    let pc = Pc::new();
    let network = Fake::new(|url| {
        Ok(if url.contains("storesearch") {
            Reply::Body(results(&[]))
        } else {
            Reply::NotFound
        })
    });
    let count = |game: &Game, now| {
        let art = fetch(&pc.covers(&network), game, now);
        assert_eq!(art.missing, Some(Missing::NotFound));
        network.count()
    };
    assert_eq!(count(&steam("10"), NOW), 2);
    assert_eq!(count(&steam("10"), NOW + 29 * DAY), 2);
    assert_eq!(count(&steam("10"), NOW + 30 * DAY), 4);
    assert_eq!(count(&manual("Lune"), NOW), 5);
    assert_eq!(count(&manual("LUNE™"), NOW + DAY), 5);
    assert_eq!(count(&manual("Lune II"), NOW + DAY), 6);
}

#[test]
fn what_is_not_an_image_is_refused_and_not_asked_again() {
    let pc = Pc::new();
    for reply in [0, 1] {
        let network = Fake::new(move |_| {
            Ok(match reply {
                0 => Reply::Body(b"<html>Sorry</html>".to_vec()),
                _ => Reply::TooLarge,
            })
        });
        let game = Game {
            id: reply + 10,
            ..steam("10")
        };
        let art = fetch(&pc.covers(&network), &game, NOW);
        assert_eq!(art.missing, Some(Missing::Refused));
        fetch(&pc.covers(&network), &game, NOW + DAY);
        assert_eq!(network.count(), 2);
        let folder = pc.folder().join(game.id.to_string());
        assert!(!folder.join("cover.jpg").exists());
    }
}

#[test]
fn a_network_failure_is_tried_again_later_and_less_and_less() {
    let pc = Pc::new();
    let network = offline();
    let covers = pc.covers(&network);
    let tried = |now| {
        let art = fetch(&covers, &steam("10"), now);
        assert_eq!(art.missing, Some(Missing::Unreachable));
        network.count()
    };
    // The wide image waits with the cover.
    assert_eq!(tried(NOW), 1);
    assert_eq!(tried(NOW + 9 * MINUTE), 1);
    assert_eq!(tried(NOW + 10 * MINUTE), 2);
    assert_eq!(tried(NOW + 29 * MINUTE), 2);
    assert_eq!(tried(NOW + 30 * MINUTE), 3);
    // A clock set back does not block for ever.
    assert_eq!(tried(NOW - 10 * DAY), 4);

    let network = online();
    let art = fetch(&pc.covers(&network), &steam("10"), NOW + 100 * DAY);
    assert!(art.cover.is_some() && art.wide.is_some());
}

#[test]
fn a_cancelled_call_asks_nothing_and_remembers_nothing() {
    let pc = Pc::new();
    let network = online();
    let covers = pc.covers(&network);
    let cancel = Cancel::default();
    cancel.cancel();
    let art = covers.fetch(&steam("10"), NOW, &cancel);
    assert_eq!(art.missing, Some(Missing::Cancelled));
    assert_eq!(network.count(), 0);
    assert!(fetch(&covers, &steam("10"), NOW).cover.is_some());
}

#[test]
fn the_players_image_is_copied_replaced_and_removed() {
    let pc = Pc::new();
    let network = online();
    let covers = pc.covers(&network);
    let first = pc.put("first.jpg", &picture(30, 40, ImageFormat::Png));
    let second = pc.put("second.bin", &picture(50, 70, ImageFormat::WebP));
    let kept = covers.set_player_image(1, &first).unwrap();
    std::fs::remove_file(&first).unwrap();
    assert_eq!(covers.kept(1).cover, Some(kept));
    let replaced = covers.set_player_image(1, &second).unwrap();
    assert_eq!(size(&covers.kept(1).cover), Some((50, 70, Origin::Player)));

    for refused in [
        pc.put("text.png", b"not an image"),
        pc.0.path().join("absent.png"),
        pc.0.path().to_path_buf(),
    ] {
        assert_eq!(covers.set_player_image(1, &refused), Err(Missing::Refused));
    }
    assert_eq!(covers.kept(1).cover, Some(replaced));
    covers.remove_player_image(1).unwrap();
    covers.remove_player_image(1).unwrap();
    assert_eq!(covers.kept(1).cover, None);
}

#[test]
fn a_damaged_memory_is_an_empty_one() {
    let pc = Pc::new();
    let network = online();
    let covers = pc.covers(&network);
    let mine = pc.put("mine.png", &picture(30, 40, ImageFormat::Png));
    covers.set_player_image(1, &mine).unwrap();
    write(&pc.folder(), r"1\state.json", "{broken");
    assert_eq!(size(&covers.kept(1).cover), Some((30, 40, Origin::Player)));
    let art = fetch(&covers, &steam("10"), NOW);
    assert!(art.cover.is_some() && art.wide.is_some());
    // What was found is still shown, and not downloaded again.
    write(&pc.folder(), r"1\state.json", "{broken");
    covers.remove_player_image(1).unwrap();
    let asked = network.count();
    let kept = covers.kept(1);
    assert_eq!(size(&kept.wide), Some((96, 31, Origin::Forgotten)));
    assert_eq!(fetch(&covers, &steam("10"), NOW).wide, kept.wide);
    // The cover alone, never downloaded while the player's image was there.
    assert_eq!(network.count(), asked + 1);
}

#[test]
fn a_folder_that_cannot_be_written_is_told_before_any_request() {
    let pc = Pc::new();
    pc.put("covers", b"a file where the folder should be");
    pc.steam_cache(10, "library_600x900.jpg", 20, 30);
    let network = online();
    let covers = pc.covers(&network);
    assert_eq!(
        fetch(&covers, &steam("10"), NOW).missing,
        Some(Missing::NotSaved)
    );
    assert_eq!(
        fetch(&covers, &steam("11"), NOW).missing,
        Some(Missing::NotSaved)
    );
    assert_eq!(network.count(), 0);
}

#[test]
fn what_is_found_is_only_in_memory_until_it_is_published() {
    let pc = Pc::new();
    let covers = pc.covers(&online());
    let refused = || Err(Missing::Cancelled);
    pc.steam_cache(10, "library_600x900.jpg", 60, 90);
    let game = steam("10");
    let found = covers.find(&game, 0, &Cancel::default(), &refused);
    assert!(!pc.folder().exists(), "neither a file nor a folder");
    drop(found);
    assert!(!pc.folder().exists());

    let found = covers.find(&game, 0, &Cancel::default(), &refused);
    // Neither waits for it, nor for a lock that it would hold.
    covers.use_folder(pc.folder());
    covers.delete_all().unwrap();
    assert!(covers.publish(found).cover.is_some());
    assert!(covers.kept(game.id).cover.is_some());
}

#[test]
fn delete_all_removes_what_was_kept_and_nothing_else() {
    let pc = Pc::new();
    let covers = pc.covers(&online());
    covers.delete_all().unwrap();
    let mine = pc.put("mine.png", &picture(30, 40, ImageFormat::Png));
    fetch(&covers, &steam("10"), NOW);
    covers.set_player_image(2, &mine).unwrap();
    write(&pc.folder(), r"2\cover.jpg.99-0.tmp", "half");
    for other in ["notes.txt", r"2\notes.txt", r"backup\cover.jpg"] {
        write(&pc.folder(), other, "x");
    }
    covers.delete_all().unwrap();
    assert!(!pc.folder().join("1").exists());
    let left: Vec<_> = std::fs::read_dir(pc.folder().join("2"))
        .unwrap()
        .map(|file| file.unwrap().file_name())
        .collect();
    assert_eq!(left, ["notes.txt"]);
    assert!(pc.folder().join("notes.txt").exists());
    assert!(pc.folder().join(r"backup\cover.jpg").exists());
    assert!(mine.exists());
}

/// The real network, a few requests in all. Run on demand only:
///
///   cargo test -p playprint-core live_covers -- --ignored --nocapture
///
/// With `PLAYPRINT_LIVE_TITLE`, the title search is tried too.
#[cfg(windows)]
#[test]
#[ignore = "asks Steam"]
fn live_covers_from_steam() {
    use std::sync::Mutex;

    struct Counted(Arc<Mutex<usize>>);
    impl Transport for Counted {
        fn get(&self, url: &str, limit: usize, cancel: &Cancel) -> Result<Reply, Failed> {
            let mut count = self.0.lock().unwrap();
            assert!(*count < 10, "no more than ten requests");
            *count += 1;
            WinHttp.get(url, limit, cancel)
        }
    }

    let pc = Pc::new();
    let count = Arc::new(Mutex::new(0));
    // Invented, empty caches: everything comes from the network.
    let covers = Covers::new(
        pc.folder(),
        Caches::under(pc.0.path()),
        Box::new(Counted(count.clone())),
    );
    let title = std::env::var("PLAYPRINT_LIVE_TITLE").ok();
    let mut games = vec![steam("49520"), steam("1055540")];
    games[1].id = 2;
    if let Some(title) = &title {
        games.push(Game {
            id: 3,
            ..manual(title)
        });
    }
    for game in games {
        let art = fetch(&covers, &game, NOW);
        println!(
            "game {}: cover {:?}, wide {:?}, {:?}, {} requests so far",
            game.id,
            size(&art.cover),
            size(&art.wide),
            art.missing,
            count.lock().unwrap(),
        );
        let cover = art.cover.as_ref().expect("a cover");
        let bytes = std::fs::read(&cover.path).unwrap();
        assert!(picture::clean(&bytes, MAX_BYTES, COVER_BOX).is_some());
        let asked = *count.lock().unwrap();
        assert_eq!(fetch(&covers, &game, NOW + MINUTE), art);
        assert_eq!(*count.lock().unwrap(), asked, "asked twice");
    }
}

fn files_of(pc: &Pc, game: GameId) -> Vec<String> {
    let mut files: Vec<_> = std::fs::read_dir(pc.folder().join(game.to_string()))
        .unwrap()
        .map(|file| file.unwrap().file_name().into_string().unwrap())
        .collect();
    files.sort();
    files
}

/// As a page showing an image may hold it: others may read it, not replace it.
fn held(path: &Path) -> File {
    use std::os::windows::fs::OpenOptionsExt;
    const FILE_SHARE_READ: u32 = 1;
    std::fs::OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_READ)
        .open(path)
        .unwrap()
}

#[test]
fn what_exists_is_replaced_each_time() {
    let pc = Pc::new();
    let covers = pc.covers(&online());
    for (width, format) in [
        (30, ImageFormat::Jpeg),
        (31, ImageFormat::Jpeg),
        (32, ImageFormat::Jpeg),
    ] {
        let mine = pc.put("mine", &picture(width, 40, format));
        covers.set_player_image(1, &mine).unwrap();
    }
    let seen = pc.covers(&online()).kept(1);
    assert_eq!(size(&seen.cover), Some((32, 40, Origin::Player)));

    let shelf = Shelf::new(pc.folder());
    for app in [1, 2] {
        let found = Some(Found {
            title: "lune".into(),
            app,
        });
        let state = State {
            found,
            ..State::default()
        };
        shelf.save_state(1, &state).unwrap();
    }
    let read = Shelf::new(pc.folder()).state(1);
    assert_eq!(read.found.map(|found| found.app), Some(2));
    assert_eq!(files_of(&pc, 1), ["player.jpg", "state.json"]);
}

#[test]
fn an_image_held_by_a_reader_stays_whole_and_the_caller_knows() {
    let pc = Pc::new();
    let covers = pc.covers(&online());
    let first = pc.put("first", &picture(30, 40, ImageFormat::Jpeg));
    let kept = covers.set_player_image(1, &first).unwrap();
    let before = std::fs::read(&kept.path).unwrap();
    // In the same format, then in the other one.
    let see_through = image::DynamicImage::new_rgba8(50, 70);
    let second = pc.0.path().join("second.png");
    see_through.save(&second).unwrap();
    let same = pc.put("same", &picture(31, 40, ImageFormat::Jpeg));

    let reader = held(&kept.path);
    for other in [&same, &second] {
        assert_eq!(covers.set_player_image(1, other), Err(Missing::NotSaved));
        assert_eq!(std::fs::read(&kept.path).unwrap(), before);
        assert_eq!(files_of(&pc, 1), ["player.jpg"]);
    }
    drop(reader);
    covers.set_player_image(1, &second).unwrap();
    assert_eq!(files_of(&pc, 1), ["player.png"]);
}

#[test]
fn a_memory_that_cannot_be_saved_still_holds_for_this_run() {
    for (reply, reason) in [(0, Missing::NotFound), (1, Missing::Unreachable)] {
        let pc = Pc::new();
        // A folder where the file should be.
        std::fs::create_dir_all(pc.folder().join(r"1\state.json")).unwrap();
        let network = Fake::new(move |_| match reply {
            0 => Ok(Reply::NotFound),
            _ => Err(Failed),
        });
        let covers = pc.covers(&network);
        assert_eq!(fetch(&covers, &steam("10"), NOW).missing, Some(reason));
        let asked = network.count();
        assert_eq!(
            fetch(&covers, &steam("10"), NOW + MINUTE).missing,
            Some(reason)
        );
        assert_eq!(network.count(), asked);
    }
}

/// Cut short, then with a few bytes of its pixels changed.
fn damages(path: &Path) -> [Vec<u8>; 3] {
    let whole = std::fs::read(path).unwrap();
    let cut = whole[..whole.len() / 2].to_vec();
    let mut changed = whole.clone();
    for byte in &mut changed[whole.len() / 2..][..8] {
        *byte ^= 0x55;
    }
    // Only the end of the file is missing.
    let tail = whole[..whole.len() - 1].to_vec();
    [cut, changed, tail]
}

#[test]
fn a_damaged_cover_or_wide_image_gives_way_to_the_next_source() {
    for (file, kind) in [("cover.jpg", Kind::Cover), ("wide.jpg", Kind::Wide)] {
        let pc = Pc::new();
        let network = online();
        let covers = pc.covers(&network);
        fetch(&covers, &steam("10"), NOW);
        let path = pc.folder().join("1").join(file);
        let image = |art: Art| match kind {
            Kind::Cover => art.cover,
            Kind::Wide => art.wide,
        };
        for damaged in damages(&path) {
            std::fs::write(&path, &damaged).unwrap();
            let unplugged = offline();
            let away = pc.covers(&unplugged);
            assert_eq!(image(away.kept(1)), None, "{file}");
            assert_eq!(image(fetch(&away, &steam("10"), NOW)), None, "{file}");
            assert_eq!(unplugged.count(), 1);
            // The failure just recorded would delay the next request.
            std::fs::remove_file(pc.folder().join(r"1\state.json")).unwrap();
            assert!(image(fetch(&covers, &steam("10"), NOW)).is_some());
            assert!(image(covers.kept(1)).is_some());
        }
        // The next source can be on this PC.
        pc.steam_cache(10, "library_600x900.jpg", 20, 30);
        pc.steam_cache(10, "library_hero.jpg", 40, 13);
        std::fs::write(&path, &damages(&path)[1]).unwrap();
        let asked = network.count();
        let found = image(fetch(&covers, &steam("10"), NOW));
        assert_eq!(found.unwrap().origin, Origin::SteamCache);
        assert_eq!(network.count(), asked);
    }
}

#[test]
fn a_damaged_image_of_the_player_is_told_and_gives_way() {
    let pc = Pc::new();
    pc.steam_cache(10, "library_600x900.jpg", 20, 30);
    let network = offline();
    let covers = pc.covers(&network);
    let mine = pc.put("mine.png", &picture(30, 40, ImageFormat::Png));
    let path = covers.set_player_image(1, &mine).unwrap().path;
    let whole = std::fs::read(&path).unwrap();
    assert!(!covers.kept(1).player_damaged);
    for damaged in damages(&path) {
        std::fs::write(&path, &damaged).unwrap();
        let kept = covers.kept(1);
        assert!(kept.player_damaged);
        // Never the damaged one: nothing, or what was found before.
        assert!(
            kept.cover
                .is_none_or(|cover| cover.origin == Origin::SteamCache)
        );
        let art = fetch(&covers, &steam("10"), NOW);
        assert!(art.player_damaged);
        assert_eq!(size(&art.cover), Some((20, 30, Origin::SteamCache)));
        // The player's file is theirs to replace or remove: it stays.
        assert!(path.exists());
    }
    std::fs::write(&path, whole).unwrap();
    assert_eq!(size(&covers.kept(1).cover), Some((30, 40, Origin::Player)));
    covers.set_player_image(1, &mine).unwrap();
    assert!(!covers.kept(1).player_damaged);
}

#[test]
fn an_image_that_cannot_be_written_is_not_downloaded_at_each_call() {
    for (blocked, free) in [("cover.jpg", "wide.jpg"), ("wide.jpg", "cover.jpg")] {
        // With and without a memory that can be saved.
        for memory_saved in [true, false] {
            let pc = Pc::new();
            let folder = pc.folder().join("1");
            // A folder where the file should be: the rename is refused.
            std::fs::create_dir_all(folder.join(blocked)).unwrap();
            if !memory_saved {
                std::fs::create_dir_all(folder.join("state.json")).unwrap();
            }
            let network = online();
            let covers = pc.covers(&network);
            let call = |now| {
                let art = fetch(&covers, &steam("10"), now);
                if blocked == "cover.jpg" {
                    assert_eq!(art.missing, Some(Missing::NotSaved));
                    assert!(art.wide.is_some());
                } else {
                    assert!(art.cover.is_some() && art.wide.is_none());
                }
                network.count()
            };
            let what = format!("{blocked}, memory saved: {memory_saved}");
            assert_eq!(call(NOW), 2, "{what}");
            assert_eq!(call(NOW + MINUTE), 2, "{what}");
            assert_eq!(call(NOW + 10 * MINUTE), 3, "{what}");
            assert_eq!(call(NOW + 29 * MINUTE), 3, "{what}");
            std::fs::remove_dir(folder.join(blocked)).unwrap();
            let art = fetch(&covers, &steam("10"), NOW + 30 * MINUTE);
            assert!(art.cover.is_some() && art.wide.is_some(), "{what}");
            assert_eq!(network.count(), 4, "{what}");
            assert!(folder.join(free).is_file());
        }
    }
}

#[test]
fn a_searched_game_that_cannot_be_written_asks_once_and_still_reads_the_cache() {
    let pc = Pc::new();
    let blocked = pc.folder().join(r"2\cover.jpg");
    std::fs::create_dir_all(&blocked).unwrap();
    let network = online();
    let covers = pc.covers(&network);
    for now in [NOW, NOW + MINUTE] {
        let art = fetch(&covers, &manual("Lune Rouge"), now);
        assert_eq!(art.missing, Some(Missing::NotSaved));
        // The search, then the image.
        assert_eq!(network.count(), 2);
    }
    std::fs::remove_dir(&blocked).unwrap();
    pc.steam_cache(10, "library_600x900.jpg", 20, 30);
    let art = fetch(&covers, &manual("Lune Rouge"), NOW + 2 * MINUTE);
    assert_eq!(size(&art.cover), Some((20, 30, Origin::SteamCache)));
    assert_eq!(network.count(), 2);
}

/// Sparse: the zeros take no room on the disk.
fn sparse(file: &File) {
    use std::os::windows::io::AsRawHandle;
    use windows::Win32::Foundation::HANDLE;
    use windows::Win32::System::IO::DeviceIoControl;
    use windows::Win32::System::Ioctl::FSCTL_SET_SPARSE;
    // SAFETY: the file is open and no buffer is given.
    unsafe {
        DeviceIoControl(
            HANDLE(file.as_raw_handle()),
            FSCTL_SET_SPARSE,
            None,
            0,
            None,
            0,
            None,
            None,
        )
    }
    .unwrap();
}

/// A kept file made longer than the limit, and otherwise as it should be:
/// image, zeros, length and checksum. Only its length can refuse it.
fn too_long(path: &Path) {
    use std::io::{Seek, SeekFrom, Write};
    let whole = std::fs::read(path).unwrap();
    let image = &whole[..whole.len() - 20];
    // Just past what can be written here.
    let length = picture::MAX_ENCODED as u64 + 1;
    let sum = image.iter().fold(0xcbf2_9ce4_8422_2325, |sum: u64, byte| {
        (sum ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01b3)
    });
    // A zero byte only multiplies.
    let zeros = (length - image.len() as u64) as u32;
    let sum = sum.wrapping_mul(0x0100_0000_01b3u64.wrapping_pow(zeros));
    let mut file = std::fs::OpenOptions::new().write(true).open(path).unwrap();
    file.set_len(image.len() as u64).unwrap();
    sparse(&file);
    file.set_len(length).unwrap();
    file.seek(SeekFrom::Start(length)).unwrap();
    file.write_all(b"PPCV").unwrap();
    file.write_all(&length.to_le_bytes()).unwrap();
    file.write_all(&sum.to_le_bytes()).unwrap();
}

#[test]
fn a_file_longer_than_anything_written_here_is_refused_unread() {
    let pc = Pc::new();
    let network = online();
    let covers = pc.covers(&network);
    fetch(&covers, &steam("10"), NOW);
    too_long(&pc.folder().join(r"1\cover.jpg"));
    assert_eq!(covers.kept(1).cover, None);
    pc.steam_cache(10, "library_600x900.jpg", 20, 30);
    let art = fetch(&covers, &steam("10"), NOW);
    assert_eq!(size(&art.cover), Some((20, 30, Origin::SteamCache)));

    let mine = pc.put("mine.jpg", &picture(30, 40, ImageFormat::Jpeg));
    too_long(&covers.set_player_image(1, &mine).unwrap().path);
    let art = fetch(&covers, &steam("10"), NOW);
    assert!(art.player_damaged);
    assert_eq!(size(&art.cover), Some((20, 30, Origin::SteamCache)));
}

#[test]
fn two_calls_at_once_on_the_players_image_both_succeed() {
    let pc = Pc::new();
    let covers = pc.covers(&online());
    let jpeg = pc.put("a.jpg", &picture(30, 40, ImageFormat::Jpeg));
    let other = pc.put("b.jpg", &picture(31, 40, ImageFormat::Jpeg));
    let png = pc.0.path().join("c.png");
    image::DynamicImage::new_rgba8(32, 40).save(&png).unwrap();
    for round in 0..200 {
        let second = if round % 2 == 0 { &other } else { &png };
        let start = std::sync::Barrier::new(2);
        std::thread::scope(|scope| {
            let calls = [&jpeg, second].map(|original| {
                let (covers, start) = (&covers, &start);
                scope.spawn(move || {
                    start.wait();
                    covers.set_player_image(1, original)
                })
            });
            for call in calls {
                assert!(call.join().unwrap().is_ok(), "round {round}");
            }
        });
        assert_eq!(files_of(&pc, 1).len(), 1, "round {round}");
        assert!(covers.kept(1).cover.is_some(), "round {round}");
    }
}

#[test]
fn an_image_set_while_everything_is_deleted_is_whole_or_gone() {
    let pc = Pc::new();
    let covers = pc.covers(&online());
    let mine = pc.put("a.jpg", &picture(30, 40, ImageFormat::Jpeg));
    for round in 0..300 {
        covers.set_player_image(1, &mine).unwrap();
        let start = std::sync::Barrier::new(2);
        std::thread::scope(|scope| {
            let set = scope.spawn(|| {
                start.wait();
                covers.set_player_image(1, &mine)
            });
            start.wait();
            // Later or earlier than the image is written.
            std::thread::sleep(std::time::Duration::from_micros(round % 60 * 25));
            covers.delete_all().unwrap_or_else(|error| {
                panic!("round {round}: {error}");
            });
            assert!(set.join().unwrap().is_ok(), "round {round}");
        });
        let kept = covers.kept(1);
        assert!(!kept.player_damaged, "round {round}");
        if pc.folder().join("1").exists() {
            assert_eq!(files_of(&pc, 1), ["player.jpg"], "round {round}");
        }
    }
}

#[test]
fn large_images_are_reduced_when_they_are_kept() {
    let pc = Pc::new();
    pc.steam_cache(10, "library_600x900.jpg", 1500, 2250);
    pc.steam_cache(10, "library_hero.jpg", 2800, 900);
    let covers = pc.covers(&offline());
    let art = fetch(&covers, &steam("10"), NOW);
    assert_eq!(size(&art.cover), Some((1200, 1800, Origin::SteamCache)));
    assert_eq!(size(&art.wide), Some((2560, 823, Origin::SteamCache)));
    let mine = pc.put("mine.png", &picture(1500, 2000, ImageFormat::Png));
    let kept = covers.set_player_image(1, &mine).unwrap();
    assert_eq!((kept.width, kept.height), (1200, 1600));
    assert_eq!(covers.kept(1).cover, Some(kept));
}
