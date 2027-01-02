//! Which game an executable stands for. Nothing else decides it.
//!
//! At each observation, in this order: the files of ignored games, the files
//! the player chose, the files known to be a game, then the files decided
//! inside the folder of a detected title. See `decide` for that last step.
//! Before all that: a program of a launcher stands for no game, see `launcher_of`.

use std::collections::{HashMap, HashSet};

use crate::engine::GameId;
use crate::path::{is_inside, normalize};
use crate::sources::{Exe, Listing};

/// Keys are normalized paths, see `path::normalize`.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Rules {
    pub ignored: HashSet<String>,
    pub exact: HashMap<String, GameId>,
    pub known: HashMap<String, GameId>,
    pub folders: HashMap<String, GameId>,
    /// Detected games whose file also belongs to another detected game.
    /// Nothing counts for them until the player chooses.
    pub shared: HashSet<GameId>,
    /// Games whose chosen file is a launcher's, and every spelling of that
    /// file. Both were resolved when it was chosen: nothing asks the disk.
    pub launchers: HashMap<GameId, &'static str>,
    launcher_keys: HashSet<String>,
}

/// What a game says about files, before games are compared.
#[derive(Debug, Default)]
pub struct Claim {
    pub game: GameId,
    pub ignored: bool,
    /// Files the player chose.
    pub chosen: Vec<String>,
    /// The installed title behind this game, if any.
    pub title: Option<TitleClaim>,
}

#[derive(Debug)]
pub struct TitleClaim {
    pub folder: String,
    pub files: Vec<String>,
    /// Recognised by name and place, without looking at the other files.
    pub known: bool,
}

impl Rules {
    pub fn find(&self, key: &str) -> Option<GameId> {
        let launcher = self.launcher_keys.contains(key) || launcher_of(&[key]).is_some();
        if launcher || self.ignored.contains(key) {
            return None;
        }
        self.exact
            .get(key)
            .or_else(|| self.known.get(key))
            .or_else(|| self.folders.get(key))
            .copied()
    }

    pub fn build(claims: &[Claim]) -> Self {
        let mut rules = Self::default();
        for claim in claims {
            if let Some(launcher) = launcher_of(&claim.chosen) {
                rules.launchers.insert(claim.game, launcher);
                rules.launcher_keys.extend(claim.chosen.iter().cloned());
            }
            for key in &claim.chosen {
                if claim.ignored {
                    rules.ignored.insert(key.clone());
                } else {
                    rules.exact.insert(key.clone(), claim.game);
                }
            }
        }
        // An ignored title claims nothing, so its files count for nobody,
        // unless another title was found in the same folder.
        let active = claims.iter().filter(|claim| !claim.ignored);
        let titles: Vec<_> = active
            .filter_map(|claim| Some((claim, claim.title.as_ref()?)))
            .collect();
        // Once answered, a title only stands for the file the player chose.
        let open: Vec<_> = titles
            .iter()
            .filter(|(claim, title)| !title.known && claim.chosen.is_empty())
            .collect();
        for (claim, title) in &titles {
            if title.known {
                let files = title.files.iter().cloned();
                rules.known.extend(files.map(|key| (key, claim.game)));
            }
        }
        for (claim, title) in &open {
            let shared = title.files.iter().any(|key| {
                open.iter()
                    .any(|(other, place)| other.game != claim.game && is_inside(key, &place.folder))
            });
            if shared {
                rules.shared.insert(claim.game);
            } else {
                let files = title.files.iter().cloned();
                rules.folders.extend(files.map(|key| (key, claim.game)));
            }
        }
        rules
    }
}

/// Which file of an installed title is the game.
#[derive(Debug, PartialEq, Eq)]
pub enum Decision {
    Game(String),
    /// Plausible files, the most likely first. Maybe none.
    Ask(Vec<String>),
}

/// Real games are at least this much bigger than the program that starts them.
const STARTER_RATIO: u64 = 10;

/// 1. Launchers and helpers are never the game.
/// 2. Tools are not, if anything else is there.
/// 3. A starter gives way to the real game deeper in the folder.
/// 4. If exactly one file is left, it is the game. Otherwise, ask.
///
/// `hint` is the file the store starts. It can be a launcher, so it only comes
/// first in the question.
pub fn decide(listing: &Listing, hint: Option<&str>) -> Decision {
    let paths: HashSet<String> = listing
        .files
        .iter()
        .map(|file| file.path.to_lowercase())
        .collect();
    let mut files: Vec<&Exe> = listing
        .files
        .iter()
        .filter(|file| !is_helper(&file.path) && !is_unity_data(&file.path, &paths))
        .collect();
    if files.iter().any(|file| !is_tool(&file.path)) {
        files.retain(|file| !is_tool(&file.path));
    }
    if listing.complete
        && let Some(game) = the_only_game(&files)
    {
        return Decision::Game(game.path.clone());
    }
    let hint = hint.map(str::to_lowercase);
    files.sort_by_key(|file| {
        (
            hint.as_deref() != Some(&file.path.to_lowercase()),
            file.path.matches('\\').count(),
            std::cmp::Reverse(file.size),
        )
    });
    Decision::Ask(files.into_iter().map(|file| file.path.clone()).collect())
}

fn the_only_game<'a>(files: &[&'a Exe]) -> Option<&'a Exe> {
    if let [only] = files {
        return Some(only);
    }
    let unreal: Vec<_> = files.iter().filter(|file| is_unreal(&file.path)).collect();
    if let [game] = unreal[..]
        && files
            .iter()
            .all(|file| file == game || is_above(file, game))
    {
        return Some(game);
    }
    let game = files.iter().max_by_key(|file| file.size)?;
    let starts = |file: &Exe| {
        is_above(file, game)
            && file.size.saturating_mul(STARTER_RATIO) <= game.size
            && (base_name(&file.path) == base_name(&game.path) || is_in_programs(&game.path))
    };
    (game.size > 0 && files.iter().all(|file| file == game || starts(file))).then_some(game)
}

/// `Name\Binaries\Win64\Name-Win64-Shipping.exe`, as Unreal Engine lays it out.
fn is_unreal(path: &str) -> bool {
    let path = path.to_lowercase();
    let mut parts = path.rsplit('\\');
    let file = parts.next().unwrap_or_default();
    let platform = parts.next().unwrap_or_default();
    file.ends_with("-shipping.exe")
        && platform.starts_with("win")
        && parts.next() == Some("binaries")
}

/// `file` lies in a folder that contains the folder of `game`.
fn is_above(file: &Exe, game: &Exe) -> bool {
    let (above, below) = (folder_of(&file.path), folder_of(&game.path));
    above.len() < below.len() && (above.is_empty() || is_inside(&below, &above))
}

fn is_in_programs(path: &str) -> bool {
    const NAMES: [&str; 12] = [
        "bin", "bin64", "bin32", "binx64", "binaries", "x64", "x86", "x8664", "win64", "win32",
        "winx64", "windows",
    ];
    folder_of(path)
        .split('\\')
        .any(|part| NAMES.contains(&compact(part).as_str()))
}

fn folder_of(path: &str) -> String {
    let folder = path.rsplit_once('\\').map_or("", |(folder, _)| folder);
    folder.to_lowercase()
}

/// `X_Data\...` beside `X.exe`: what Unity ships with the game.
fn is_unity_data(path: &str, all: &HashSet<String>) -> bool {
    let path = path.to_lowercase();
    path.match_indices("_data\\")
        .any(|(at, _)| all.contains(&format!("{}.exe", &path[..at])))
}

/// The programs of Steam, Battle.net and Epic Games themselves: the launcher,
/// the file, and the folder it has to be in, empty when the name says enough.
const LAUNCHER_PROGRAMS: [(&str, &str, &str); 23] = [
    ("Steam", "steam.exe", ""),
    ("Steam", "steamservice.exe", ""),
    ("Steam", "steamwebhelper.exe", ""),
    ("Steam", "steamerrorreporter.exe", ""),
    ("Steam", "steamerrorreporter64.exe", ""),
    ("Steam", "gameoverlayui.exe", ""),
    ("Steam", "gameoverlayui64.exe", ""),
    ("Steam", "streaming_client.exe", ""),
    ("Steam", "steamsysinfo.exe", ""),
    ("Battle.net", "battle.net.exe", ""),
    ("Battle.net", "battle.net launcher.exe", ""),
    ("Battle.net", "battle.net helper.exe", ""),
    ("Battle.net", "blizzardbrowser.exe", ""),
    ("Battle.net", "blizzarderror.exe", ""),
    ("Battle.net", "agent.exe", r"\battle.net\agent\"),
    ("Epic Games", "epicgameslauncher.exe", ""),
    ("Epic Games", "epicwebhelper.exe", ""),
    ("Epic Games", "epiconlineservices.exe", ""),
    ("Epic Games", "epiconlineserviceshost.exe", ""),
    ("Epic Games", "epiconlineservicesuserhelper.exe", ""),
    ("Epic Games", "eosoverlayrenderer-win64-shipping.exe", ""),
    (
        "Epic Games",
        "crashreportclient.exe",
        r"\epic games\launcher\",
    ),
    (
        "Epic Games",
        "unrealcefsubprocess.exe",
        r"\epic games\launcher\",
    ),
];

/// The launcher this program belongs to, if it is one of a launcher's. Such a
/// program is not a game, even when the player made a game of it: it is never
/// counted, shown as played, nor in the way of an update. Only the program says
/// so, never the name of the game.
///
/// `spellings` are all the paths known for one program, as `path::keys_for`
/// gives them: through a link or with short names, the folder of its launcher
/// may only show in one of them.
pub fn launcher_of<S: AsRef<str>>(spellings: &[S]) -> Option<&'static str> {
    let mut spellings = spellings.iter();
    spellings.find_map(|path| launcher_at(path.as_ref()))
}

fn launcher_at(path: &str) -> Option<&'static str> {
    let path = normalize(path);
    let (folder, file) = path.rsplit_once('\\')?;
    let folder = format!("\\{folder}\\");
    LAUNCHER_PROGRAMS
        .iter()
        .find(|(_, name, place)| *name == file && folder.contains(place))
        .map(|(launcher, ..)| *launcher)
}

/// Stores, launchers, updaters, installers, crash reporters, anti-cheat and
/// other helpers: never a game, whatever folder they are in.
pub fn is_helper(path: &str) -> bool {
    /// Anywhere in the name, once reduced to letters and digits.
    const PARTS: [&str; 38] = [
        "launcher",
        "updater",
        "autoupdate",
        "patcher",
        "uninstall",
        "installer",
        "helper",
        "crashhandler",
        "crashreport",
        "crashpad",
        "crashdump",
        "crashsender",
        "crashmonitor",
        "crashclient",
        "createdump",
        "errorreport",
        "bugreport",
        "bugsplat",
        "anticheat",
        "battleye",
        "punkbuster",
        "protectedgame",
        "redist",
        "prereq",
        "directx",
        "dotnetfx",
        "netframework",
        "windowsdesktopruntime",
        "subprocess",
        "webengine",
        "webview",
        "cefsharp",
        "gameoverlay",
        "eosoverlay",
        "blizzardbrowser",
        "blizzarderror",
        "voiceproxy",
        "ubisoftconnect",
    ];
    const NAMES: [&str; 28] = [
        "install",
        "update",
        "updates",
        "patch",
        "cleanup",
        "touchup",
        "oalinst",
        "steam",
        "steamservice",
        "epicwebhelper",
        "battlenet",
        "upc",
        "uplay",
        "eadesktop",
        "ealaunch",
        "origin",
        "galaxyclient",
        "goggalaxy",
        "galaxyclientservice",
        "riotclientservices",
        "riotclientux",
        "rockstarservice",
        "socialclub",
        "playgtav",
        "playrdr2",
        "beservice",
        "beservicex64",
        "pbsvc",
    ];
    /// Wrappers that start the game under an anti-cheat.
    const ENDS: [&str; 6] = ["_be", "_eac", "_eos", "-be", "-eac", "-eos"];
    const FOLDERS: [&str; 15] = [
        "commonredist",
        "redist",
        "redists",
        "redistributable",
        "redistributables",
        "installer",
        "installers",
        "prerequisites",
        "prereqs",
        "vcredist",
        "directx",
        "dotnet",
        "easyanticheat",
        "battleye",
        "anticheat",
    ];
    let name = stem(path);
    let plain = compact(&name);
    PARTS.iter().any(|part| plain.contains(part))
        || NAMES.contains(&plain.as_str())
        || plain.ends_with("setup")
        || plain
            .strip_prefix("unins")
            .is_some_and(|rest| rest.bytes().all(|c| c.is_ascii_digit()))
        || ENDS.iter().any(|end| name.ends_with(end))
        || folder_of(path)
            .split('\\')
            .any(|part| FOLDERS.contains(&compact(part).as_str()))
}

/// Programs that often come with a game. A game may bear such a name too, so
/// they only give way to something more likely.
fn is_tool(path: &str) -> bool {
    const WORDS: [&str; 25] = [
        "server",
        "servers",
        "dedicated",
        "editor",
        "config",
        "configurator",
        "configuration",
        "settings",
        "benchmark",
        "tool",
        "tools",
        "converter",
        "compiler",
        "viewer",
        "sdk",
        "modkit",
        "java",
        "javaw",
        "python",
        "pythonw",
        "node",
        "ffmpeg",
        "curl",
        "diagnostics",
        "report",
    ];
    const FOLDERS: [&str; 5] = ["jre", "jdk", "runtime", "tools", "sdk"];
    words(file_name(path))
        .iter()
        .any(|word| WORDS.contains(&word.as_str()))
        || folder_of(path)
            .split('\\')
            .any(|part| FOLDERS.contains(&part))
}

/// The name without what tells the platform: `Name-Win64-Shipping` is `name`.
fn base_name(path: &str) -> String {
    const PLATFORM: [&str; 9] = [
        "win", "windows", "x", "64", "32", "86", "shipping", "final", "release",
    ];
    let mut words = words(file_name(path));
    words.retain(|word| !PLATFORM.contains(&word.as_str()));
    words.concat()
}

fn file_name(path: &str) -> &str {
    let file = path.rsplit('\\').next().unwrap_or_default();
    match file.len().checked_sub(4) {
        Some(end) if file.is_char_boundary(end) && file[end..].eq_ignore_ascii_case(".exe") => {
            &file[..end]
        }
        _ => file,
    }
}

fn stem(path: &str) -> String {
    file_name(path).to_lowercase()
}

fn compact(text: &str) -> String {
    let kept = text.chars().filter(|c| c.is_alphanumeric());
    kept.flat_map(char::to_lowercase).collect()
}

/// `MyGameEditor_x64` gives my, game, editor, x, 64.
fn words(text: &str) -> Vec<String> {
    let mut words: Vec<String> = Vec::new();
    let mut before: Option<char> = None;
    for c in text.chars() {
        if c.is_alphanumeric() {
            let starts = before.is_none_or(|last| {
                !last.is_alphanumeric()
                    || (last.is_lowercase() && c.is_uppercase())
                    || last.is_ascii_digit() != c.is_ascii_digit()
            });
            if starts {
                words.push(String::new());
            }
            if let Some(word) = words.last_mut() {
                word.extend(c.to_lowercase());
            }
        }
        before = Some(c);
    }
    words
}

#[cfg(test)]
mod tests {
    use super::*;

    const KB: u64 = 1_000;
    const MB: u64 = 1_000_000;

    fn listing(files: &[(&str, u64)]) -> Listing {
        let exe = |(path, size): &(&str, u64)| Exe {
            path: (*path).to_owned(),
            size: *size,
        };
        Listing {
            files: files.iter().map(exe).collect(),
            complete: true,
        }
    }

    fn game(files: &[(&str, u64)]) -> Option<String> {
        match decide(&listing(files), None) {
            Decision::Game(file) => Some(file),
            Decision::Ask(_) => None,
        }
    }

    fn title(folder: &str, files: &[&str]) -> Option<TitleClaim> {
        Some(TitleClaim {
            folder: folder.into(),
            files: files.iter().map(|file| (*file).into()).collect(),
            known: false,
        })
    }

    #[test]
    fn the_order_is_ignored_chosen_known_then_folders() {
        let key = |name: &str| format!(r"c:\{name}.exe");
        let mut rules = Rules::default();
        for name in ["a", "b", "c", "d"] {
            rules.folders.insert(key(name), 4);
        }
        for name in ["a", "b", "c"] {
            rules.known.insert(key(name), 3);
        }
        for name in ["a", "b"] {
            rules.exact.insert(key(name), 2);
        }
        rules.ignored.insert(key("a"));
        let found = ["a", "b", "c", "d", "e"].map(|name| rules.find(&key(name)));
        assert_eq!(found, [None, Some(2), Some(3), Some(4), None]);
    }

    #[test]
    fn helpers_never_count() {
        for file in [
            "Launcher.exe",
            "Game_Launcher_x64.exe",
            "World of Warcraft Launcher.exe",
            "UnityCrashHandler64.exe",
            "CrashReportClient.exe",
            "crashpad_handler.exe",
            "EasyAntiCheat_EOS_Setup.exe",
            "start_protected_game.exe",
            "BEService_x64.exe",
            "Game_BE.exe",
            "FooClient-Win64-Shipping_EAC_EOS.exe",
            "UE4PrereqSetup_x64.exe",
            "vc_redist.x64.exe",
            "DXSETUP.exe",
            "unins000.exe",
            "Uninstall.exe",
            "Game Updater.exe",
            "notification_helper.exe",
            "QtWebEngineProcess.exe",
            "steam.exe",
            "Battle.net.exe",
            "EpicGamesLauncher.exe",
            r"_CommonRedist\anything.exe",
            r"__Installer\DLC\x\Any.exe",
            r"EasyAntiCheat\Any.exe",
        ] {
            assert!(is_helper(file), "{file}");
        }
        for file in [
            "game.exe",
            "Crash Bandicoot.exe",
            "Patch Quest.exe",
            "CrashDrive3.exe",
            "Steamworld Dig.exe",
            "Uninsured.exe",
            "Setup Simulator.exe",
            "Beat.exe",
            r"Redistribution Wars\Wars.exe",
        ] {
            assert!(!is_helper(file), "{file}");
        }
    }

    #[test]
    fn the_programs_of_the_launchers_are_known_by_name_and_place() {
        for (path, launcher) in [
            (r"D:\Boutiques\Steam.exe", "Steam"),
            (r"c:\x\steam\bin\cef\steamwebhelper.exe", "Steam"),
            (r"c:\x\gameoverlayui64.exe", "Steam"),
            (r"c:\x\Battle.net\Battle.net.exe", "Battle.net"),
            (r"c:\x\Battle.net Launcher.exe", "Battle.net"),
            (
                r"c:\data\Battle.net\Agent\Agent.1234\Agent.exe",
                "Battle.net",
            ),
            (r"c:\x\EpicGamesLauncher.exe", "Epic Games"),
            (r"c:\x\EOSOverlayRenderer-Win64-Shipping.exe", "Epic Games"),
            (
                r"c:\x\Epic Games\Launcher\Engine\Binaries\Win64\UnrealCEFSubProcess.exe",
                "Epic Games",
            ),
        ] {
            assert_eq!(launcher_of(&[path]), Some(launcher), "{path}");
        }
        for path in [
            r"c:\lune\lune.exe",
            r"c:\lune\Agent.exe",
            r"c:\x\Battle.net\Agent.exe",
            r"c:\x\Epic Games\Lune\CrashReportClient.exe",
            r"c:\x\Steam\steamapps\common\Lune\UnrealCEFSubProcess.exe",
            r"c:\lune\Steam Tycoon.exe",
            r"c:\lune\steamboat.exe",
            r"c:\lune\Battle.net Story.exe",
            // A title is not a program.
            r"c:\steam.exe\lune.exe",
        ] {
            assert_eq!(launcher_of(&[path]), None, "{path}");
        }
    }

    #[test]
    fn a_folder_with_one_plausible_file_needs_no_question() {
        let expected = Some("Game.exe".to_owned());
        assert_eq!(game(&[("Game.exe", 0)]), expected);
        assert_eq!(
            game(&[
                ("Game.exe", 700 * KB),
                ("UnityCrashHandler64.exe", MB),
                (r"Game_Data\StreamingAssets\sync.exe", 28 * MB),
                (r"_CommonRedist\vcredist\2019\VC_redist.x64.exe", 15 * MB),
            ]),
            expected
        );
        // Tools give way, unless there is nothing else.
        let tools = [
            ("Game.exe", 300 * KB),
            (r"Extras\local-server.exe", 4 * MB),
            ("GameEditor.exe", 90 * MB),
            (r"jre\bin\javaw.exe", 90 * MB),
        ];
        assert_eq!(game(&tools), expected);
        let server = Some("ServerSimulator.exe".to_owned());
        assert_eq!(game(&[("ServerSimulator.exe", MB)]), server);
    }

    #[test]
    fn a_starter_gives_way_to_the_real_game() {
        let shipping = r"Foo\Binaries\Win64\Bar-Win64-Shipping.exe";
        for size in [0, 200 * MB] {
            let files = [
                ("Foo.exe", 200 * KB),
                (shipping, size),
                (r"Engine\Binaries\Win64\CrashReportClient.exe", 26 * MB),
            ];
            assert_eq!(game(&files).as_deref(), Some(shipping));
        }
        for real in [
            r"bin\x64\Other.exe",
            r"Data\Win64\Other.exe",
            r"Content\Game.exe",
        ] {
            let files = [("Game.exe", 500 * KB), (real, 60 * MB)];
            assert_eq!(game(&files).as_deref(), Some(real), "{real}");
        }
    }

    #[test]
    fn a_doubt_is_a_question() {
        for files in [
            &[][..],
            &[("Launcher.exe", MB)],
            // Two variants of the same game.
            &[("Game_x64.exe", 45 * MB), ("Game_Vulkan_x64.exe", 44 * MB)],
            // Deeper, but not much bigger.
            &[("Game.exe", 10 * MB), (r"bin\Game.exe", 60 * MB)],
            // Much bigger, but nothing says it is the same thing.
            &[("Game.exe", 300 * KB), (r"video\encode.exe", 80 * MB)],
            // Side by side.
            &[(r"bin\a.exe", KB), (r"bin\b.exe", 80 * MB)],
            // Another folder, which does not contain the bigger one.
            &[(r"bi\a.exe", KB), (r"bin\b.exe", 80 * MB)],
            &[
                (r"A\Binaries\Win64\A-Win64-Shipping.exe", MB),
                (r"B\Binaries\Win64\B-Win64-Shipping.exe", MB),
            ],
        ] {
            assert_eq!(game(files), None, "{files:?}");
        }
        // Something may have been missed.
        let mut partial = listing(&[("Game.exe", MB)]);
        partial.complete = false;
        assert_eq!(
            decide(&partial, None),
            Decision::Ask(vec!["Game.exe".into()])
        );
    }

    #[test]
    fn the_question_starts_with_the_most_likely_files() {
        let files = listing(&[
            (r"bin\Deep.exe", 90 * MB),
            ("Small.exe", 2 * MB),
            ("Large.exe", 30 * MB),
            (r"bin\Listed.exe", MB),
        ]);
        let Decision::Ask(asked) = decide(&files, Some(r"BIN\listed.exe")) else {
            panic!("a question is expected");
        };
        let expected = [r"bin\Listed.exe", "Large.exe", "Small.exe", r"bin\Deep.exe"];
        assert_eq!(asked, expected);
    }

    #[test]
    fn two_titles_with_the_same_file_count_nothing_until_one_is_ignored_or_answered() {
        let folder = r"d:\games\game";
        let file = r"d:\games\game\game.exe";
        let mut claims = [1, 2].map(|game| Claim {
            game,
            title: title(folder, &[file]),
            ..Claim::default()
        });
        let rules = Rules::build(&claims);
        assert_eq!((rules.find(file), rules.shared.len()), (None, 2));

        claims[0].ignored = true;
        let rules = Rules::build(&claims);
        assert_eq!((rules.find(file), rules.shared.len()), (Some(2), 0));

        claims[0].ignored = false;
        claims[0].chosen = vec![file.into()];
        assert_eq!(Rules::build(&claims).find(file), Some(1));
    }

    #[test]
    fn a_folder_inside_another_title_is_a_doubt_but_a_longer_name_is_not() {
        let build = |outer: &str| {
            Rules::build(&[
                Claim {
                    game: 1,
                    title: title(outer, &[]),
                    ..Claim::default()
                },
                Claim {
                    game: 2,
                    title: title(r"d:\games\game 2", &[r"d:\games\game 2\two.exe"]),
                    ..Claim::default()
                },
            ])
        };
        let file = r"d:\games\game 2\two.exe";
        assert_eq!(build(r"d:\games\game").find(file), Some(2));
        let nested = build(r"d:\games");
        assert_eq!(nested.find(file), None);
        assert!(nested.shared.contains(&2));
    }

    #[test]
    fn a_choice_replaces_what_was_decided_in_the_folder() {
        let decided = r"d:\g\a.exe";
        let mut claim = Claim {
            game: 1,
            chosen: vec![r"d:\g\b.exe".into()],
            title: title(r"d:\g", &[decided]),
            ..Claim::default()
        };
        let rules = Rules::build(std::slice::from_ref(&claim));
        assert_eq!(rules.find(decided), None);
        assert_eq!(rules.find(r"d:\g\b.exe"), Some(1));
        // The clients of a known game go on counting beside the chosen file.
        claim.title.as_mut().unwrap().known = true;
        let rules = Rules::build(std::slice::from_ref(&claim));
        assert_eq!(rules.find(decided), Some(1));
        claim.ignored = true;
        let rules = Rules::build(&[claim]);
        assert_eq!(rules.find(decided), None);
        assert_eq!(rules.find(r"d:\g\b.exe"), None);
    }

    #[test]
    fn words_follow_case_digits_and_signs() {
        assert_eq!(
            words("MyGameEditor_x64"),
            ["my", "game", "editor", "x", "64"]
        );
        assert_eq!(base_name(r"a\Foo-Win64-Shipping.exe"), "foo");
        assert_eq!(file_name("é.e"), "é.e");
    }
}
