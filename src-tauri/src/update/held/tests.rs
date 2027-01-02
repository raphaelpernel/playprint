use std::fs;
use std::os::windows::process::CommandExt;
use std::process::{Child, Command, Stdio};
use std::sync::Barrier;

use super::*;
use crate::update::github::arguments;

const LONG: Duration = Duration::from_secs(20);

/// A program of Windows that shows nothing.
fn harmless(name: &str) -> Vec<u8> {
    let system = std::env::var("SystemRoot").unwrap();
    fs::read(format!(r"{system}\System32\{name}")).unwrap()
}

fn quiet(program: impl AsRef<std::ffi::OsStr>) -> Command {
    let mut command = Command::new(program);
    command.creation_flags(CREATE_NO_WINDOW.0);
    command.stdout(Stdio::null()).stderr(Stdio::null());
    command
}

/// Stands for the Playprint whose end the setup waits for.
struct Playprint(Child);

impl Playprint {
    fn open() -> Self {
        let mut ping = quiet("ping");
        Self(ping.args(["-n", "60", "127.0.0.1"]).spawn().unwrap())
    }

    fn handle(&self) -> OwnedHandle {
        let pid = self.0.id();
        // SAFETY: the handle is only owned here.
        unsafe {
            let own = OpenProcess(PROCESS_SYNCHRONIZE, false, pid).unwrap();
            OwnedHandle::from_raw_handle(own.0)
        }
    }

    fn end(&mut self) {
        let _ = self.0.kill();
        self.0.wait().unwrap();
    }
}

impl Drop for Playprint {
    fn drop(&mut self) {
        self.end();
    }
}

/// `cmd`, in place of the setup.
fn shell(arguments: impl FnOnce(&Signals) -> String) -> Running {
    let held = Held::write("essai.exe", &harmless("cmd.exe")).unwrap();
    let tell = |signals: &Signals| format!("/d /c {}", arguments(signals));
    held.start(&own_process().unwrap(), tell).unwrap()
}

/// Sets the event of this number, in the program that runs it.
fn set(ready: usize) -> String {
    let own = format!("[Microsoft.Win32.SafeHandles.SafeWaitHandle]::new([IntPtr]{ready},$false)");
    format!("$e=[Threading.ManualResetEvent]::new($false);$e.SafeWaitHandle={own};$e.Set()")
}

fn script(steps: &str) -> String {
    format!("powershell -NoProfile -Command \"{steps}\"")
}

#[track_caller]
fn wait_for_end(running: &Running) -> u32 {
    // SAFETY: the process is open.
    unsafe { WaitForSingleObject(handle(&running.process), millis(LONG)) };
    running.ended().expect("still there")
}

#[test]
fn what_is_held_cannot_be_changed_and_still_runs() {
    let program = harmless("cmd.exe");
    let held = Held::write("essai.exe", &program).unwrap();
    assert!(held.read().unwrap() == program);
    let (path, folder) = (held.path.clone(), held.path.parent().unwrap().to_path_buf());
    assert!(fs::write(&path, "autre").is_err());
    assert!(OpenOptions::new().append(true).open(&path).is_err());
    assert!(fs::remove_file(&path).is_err());
    assert!(fs::rename(&path, folder.join("autre.exe")).is_err());
    let elsewhere = folder.with_extension("autre");
    assert!(fs::rename(&folder, elsewhere).is_err());

    let running = held.start(&own_process().unwrap(), |_| "/d /c exit 7".into());
    let running = running.unwrap();
    assert_eq!(running.wait_until_ready(LONG), Err(Stop::Ended(7)));
    assert!(fs::read(&path).unwrap() == program);
    // Not started, or refused: nothing is left.
    drop(running);
    assert!(!folder.exists());
}

#[test]
fn what_is_not_a_program_does_not_start() {
    let held = Held::write("essai.exe", b"rien").unwrap();
    let started = held.start(&own_process().unwrap(), |_| String::new());
    assert!(started.is_err());
}

#[test]
fn a_setup_that_is_never_ready_ends_with_all_that_it_started() {
    let since = Instant::now();
    let running = shell(|_| "ping -n 60 127.0.0.1".into());
    let folder = running._held.path.parent().unwrap().to_path_buf();
    let patience = Duration::from_secs(1);
    assert_eq!(running.wait_until_ready(patience), Err(Stop::Silent));
    assert!(since.elapsed() >= patience);
    assert!(
        count_of(&running.job).unwrap() >= 2,
        "it started another program"
    );
    let job = running.job.try_clone().unwrap();
    drop(running);
    assert_eq!(count_of(&job).unwrap(), 0);
    assert!(since.elapsed() < LONG && !folder.exists());
}

#[test]
fn a_setup_ready_in_time_is_authorized_and_one_ready_late_is_not() {
    let late = |signals: &Signals| {
        script(&format!(
            "Start-Sleep 2;{};Start-Sleep 30",
            set(signals.ready)
        ))
    };
    let mut running = shell(late);
    let early = running.wait_until_ready(Duration::from_millis(500));
    assert_eq!(early, Err(Stop::Silent));
    // The same one, with more patience.
    assert_eq!(running.wait_until_ready(LONG), Ok(()));
    assert_eq!(running.authorize(Instant::now(), || ()), Ok(()));
    // The decision is taken once.
    assert!(!take(&running.decision));
    running.is_authorized = false;
}

#[test]
fn a_setup_that_died_is_never_authorized() {
    // Before it was ready, right after, and once it was seen ready.
    let mut before = shell(|_| "exit 3".into());
    assert_eq!(before.wait_until_ready(LONG), Err(Stop::Ended(3)));
    assert_eq!(before.authorize(Instant::now(), || ()), Err(Stop::Ended(3)));

    let mut after = shell(|signals| script(&format!("{};exit 9", set(signals.ready))));
    assert_eq!(wait_for_end(&after), 9);
    assert_eq!(after.wait_until_ready(LONG), Err(Stop::Ended(9)));
    assert_eq!(after.authorize(Instant::now(), || ()), Err(Stop::Ended(9)));

    let mut seen = shell(|signals| script(&format!("{};Start-Sleep 30", set(signals.ready))));
    assert_eq!(seen.wait_until_ready(LONG), Ok(()));
    seen.end().unwrap();
    assert_eq!(seen.authorize(Instant::now(), || ()), Err(Stop::Ended(1)));
}

#[test]
fn a_setup_that_dies_as_it_is_authorized_keeps_playprint_open() {
    let mut running = shell(|signals| script(&format!("{};Start-Sleep 30", set(signals.ready))));
    assert_eq!(running.wait_until_ready(LONG), Ok(()));
    let (job, process) = (
        running.job.try_clone().unwrap(),
        running.process.try_clone().unwrap(),
    );
    // SAFETY: both handles are open.
    let decided = running.authorize(Instant::now(), || unsafe {
        TerminateJobObject(handle(&job), 1).unwrap();
        WaitForSingleObject(handle(&process), millis(LONG));
    });
    assert_eq!(decided, Err(Stop::Ended(1)));
}

#[test]
fn the_sign_of_another_program_does_not_count() {
    let running = shell(|_| "ping -n 60 127.0.0.1".into());
    // It knows the number, which means nothing outside the setup.
    let number = running.ready.as_raw_handle().expose_provenance();
    let mut other = quiet("powershell");
    let set = set(number);
    other
        .args(["-NoProfile", "-Command", &set])
        .status()
        .unwrap();
    let early = running.wait_until_ready(Duration::from_millis(100));
    assert_eq!(early, Err(Stop::Silent));
}

#[test]
fn the_decision_is_only_given_once() {
    for _ in 0..5_000 {
        let decision = event(true).unwrap();
        let start = Barrier::new(2);
        let side = || {
            start.wait();
            take(&decision)
        };
        let both = thread::scope(|scope| {
            let other = scope.spawn(side);
            [side(), other.join().unwrap()]
        });
        assert_ne!(both[0], both[1]);
        assert!(!take(&decision));
    }
}

/// The steps of the real setup (`installer/hooks.nsh`), compiled by Tauri's NSIS
/// into a program that shows nothing and only writes in its folder.
struct Probe {
    folder: TempDir,
    program: Vec<u8>,
    /// Stands for the Playprint that is installed: says that it was opened.
    installed: Vec<u8>,
}

impl Probe {
    /// `None` where Tauri has not brought NSIS yet.
    fn new(authorization: u32, closing: u32) -> Option<Self> {
        let tools = PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("tauri");
        let found = |folder: &Path, start: &str, end: &str| {
            let all = fs::read_dir(folder).ok()?.map(|entry| entry.unwrap());
            all.filter(|entry| entry.file_name().to_string_lossy().starts_with(start))
                .map(|entry| entry.path().join(end))
                .find(|path| path.exists())
        };
        let makensis = found(&tools, "NSIS", "makensis.exe")?;
        let plugins = found(&tools.join("NSIS-plugins"), "", r"Plugins\x86-unicode")?;
        let folder = tempfile::tempdir().unwrap();
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let make = |name: &str, script: &Path, defines: &[(&str, String)]| {
            let out = folder.path().join(name);
            let mut make = quiet(&makensis);
            make.arg("/V1").arg(format!("/DOUT={}", out.display()));
            make.args(
                defines
                    .iter()
                    .map(|(name, value)| format!("/D{name}={value}")),
            );
            assert!(make.arg(script).status().unwrap().success(), "{name}");
            fs::read(out).unwrap()
        };
        let defines = [
            ("PLUGINS", plugins.display().to_string()),
            (
                "HOOKS",
                root.join(r"installer\hooks.nsh").display().to_string(),
            ),
            ("PRODUCTNAME", "Playprint".into()),
            ("MAINBINARYNAME", "playprint".into()),
            ("WINDOWSUNINSTKEY", r"Software\playprint-probe-none".into()),
            ("AUTHORIZATION_MS", authorization.to_string()),
            ("CLOSING_MS", closing.to_string()),
        ];
        let program = make("probe.exe", &root.join(r"..\release\probe.nsi"), &defines);
        let opened = folder.path().join("opened.nsi");
        let lines = [
            "Unicode true",
            "SilentInstall silent",
            "RequestExecutionLevel user",
            "OutFile \"${OUT}\"",
            "Section",
            "FileOpen $0 \"$EXEDIR\\opened.txt\" a",
            "FileSeek $0 0 END",
            "FileWrite $0 \"x\"",
            "FileClose $0",
            "SectionEnd",
        ];
        fs::write(&opened, lines.join("\r\n")).unwrap();
        let installed = make("installed.exe", &opened, &[]);
        Some(Self {
            folder,
            program,
            installed,
        })
    }

    /// Started as the real one, for a Playprint installed in a new folder.
    fn start(&self, playprint: &Playprint, name: &str) -> (Running, PathBuf) {
        let place = self.folder.path().join(name);
        fs::create_dir(&place).unwrap();
        fs::write(place.join("playprint.exe"), &self.installed).unwrap();
        let held = Held::write("essai.exe", &self.program).unwrap();
        let tell = |signals: &Signals| format!("{} /D={}", arguments(signals), place.display());
        let running = held.start(&playprint.handle(), tell).unwrap();
        (running, place)
    }
}

fn files(place: &Path) -> Vec<String> {
    let all = fs::read_dir(place).unwrap().map(|entry| entry.unwrap());
    let mut names: Vec<_> = all
        .map(|entry| entry.file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

const UNTOUCHED: [&str; 1] = ["playprint.exe"];
const REPLACED: [&str; 3] = ["playprint.exe", "playprint.exe.old", "written.txt"];

/// How many times Playprint was opened again, which takes a moment.
fn openings(place: &Path) -> u64 {
    let size = || fs::metadata(place.join("opened.txt")).map_or(0, |file| file.len());
    let limit = Instant::now() + LONG;
    while size() == 0 && Instant::now() < limit {
        thread::sleep(Duration::from_millis(20));
    }
    // A second one would be there by now.
    thread::sleep(Duration::from_millis(500));
    size()
}

#[test]
fn a_program_that_the_setup_starts_cannot_give_the_sign() {
    let Some(probe) = Probe::new(20_000, 20_000) else {
        return;
    };
    let playprint = Playprint::open();
    let place = probe.folder.path().join("child");
    fs::create_dir(&place).unwrap();
    let held = Held::write("essai.exe", &probe.program).unwrap();
    let tell = |signals: &Signals| {
        let child = script(&set(signals.ready)).replace('"', "");
        let own = arguments(signals);
        format!("{own} /CHILD={child} /D={}", place.display())
    };
    let running = held.start(&playprint.handle(), tell).unwrap();
    assert_eq!(wait_for_end(&running), 42);
    // SAFETY: the event is open.
    let sign = unsafe { WaitForSingleObject(handle(&running.ready), 0) };
    assert_ne!(sign, WAIT_OBJECT_0);
}

/// Ready, and authorized with `last`. On a busy PC the setup may reach its own limit
/// before this is even awake: that refusal is right, and another one is started.
fn authorized(
    probe: &Probe,
    playprint: &Playprint,
    name: &str,
    last: impl Fn(&Path),
) -> (Running, PathBuf) {
    for number in 0..10 {
        let (mut running, place) = probe.start(playprint, &format!("{name} {number}"));
        let ready = running.wait_until_ready(LONG);
        match ready.and_then(|()| running.authorize(Instant::now(), || last(&place))) {
            Ok(()) => return (running, place),
            Err(stop) => {
                assert!(matches!(stop, Stop::Ended(5) | Stop::Silent), "{stop:?}");
                assert_eq!(files(&place), UNTOUCHED);
            }
        }
    }
    panic!("never in time");
}

#[test]
fn the_setup_writes_nothing_before_playprint_has_ended() {
    let Some(probe) = Probe::new(1_000, 20_000) else {
        return;
    };
    let mut playprint = Playprint::open();
    // Suspended there until the setup is past its own limit, and sees it taken.
    let last = |place: &Path| {
        thread::sleep(Duration::from_secs(2));
        assert_eq!(files(place), UNTOUCHED);
    };
    let (running, place) = authorized(&probe, &playprint, "one", last);
    assert_eq!(files(&place), UNTOUCHED);
    playprint.end();
    assert_eq!(wait_for_end(&running), 0);
    assert_eq!(files(&place), REPLACED);
}

#[test]
fn a_setup_that_gave_up_cannot_be_authorized() {
    let Some(probe) = Probe::new(300, 20_000) else {
        return;
    };
    // Playprint is late, then dead without a word.
    for is_dead in [false, true] {
        let mut playprint = Playprint::open();
        let (mut running, place) = probe.start(&playprint, &format!("{is_dead}"));
        // Seen ready or already gone.
        let ready = running.wait_until_ready(LONG);
        assert!(matches!(ready, Ok(()) | Err(Stop::Ended(5))), "{ready:?}");
        if is_dead {
            playprint.end();
        }
        assert_eq!(wait_for_end(&running), 5);
        let refused = running.authorize(Instant::now(), || ());
        assert_eq!(refused, Err(Stop::Ended(5)));
        assert_eq!(files(&place), UNTOUCHED);
    }
}

#[test]
fn at_the_limit_the_two_sides_always_decide_the_same() {
    let Some(probe) = Probe::new(400, 20_000) else {
        return;
    };
    // Each lane looks for the moment when the other side wins, whatever the speed
    // of this PC: a little later after an authorization, else a little sooner.
    let lane = |lane: u32| {
        let mut counts = [0; 3];
        let (mut delay, mut step) = (Duration::from_millis(400), Duration::from_millis(64));
        for number in 0..10 {
            let mut playprint = Playprint::open();
            let (mut running, place) = probe.start(&playprint, &format!("{lane} {number}"));
            let which = match running.wait_until_ready(LONG) {
                // Gone before this thread was awake: a right refusal, not a race.
                Err(Stop::Ended(5)) => 2,
                Err(stop) => panic!("{stop:?}"),
                Ok(()) => {
                    thread::sleep(delay);
                    usize::from(running.authorize(Instant::now(), || ()).is_err())
                }
            };
            if which == 0 {
                playprint.end();
                assert_eq!(wait_for_end(&running), 0, "{lane} {number}");
                assert_eq!(files(&place), REPLACED, "{lane} {number}");
                delay += step;
            } else {
                // It ends by itself, before `running` would end it.
                assert_eq!(wait_for_end(&running), 5, "{lane} {number}");
                assert_eq!(files(&place), UNTOUCHED, "{lane} {number}");
                delay = delay.saturating_sub(step);
            }
            step = (step / 2).max(Duration::from_millis(1));
            counts[which] += 1;
        }
        counts
    };
    let all = thread::scope(|scope| {
        let lanes = [0, 1, 2, 3].map(|number| scope.spawn(move || lane(number)));
        lanes.map(|lane| lane.join().unwrap())
    });
    let sum = |which: usize| all.iter().map(|counts| counts[which]).sum::<u32>();
    let [authorized, refused, gone] = [0, 1, 2].map(sum);
    println!("{authorized} authorized, {refused} refused at the limit, {gone} gone before");
}

#[test]
fn too_long_without_observing_nothing_is_authorized() {
    let mut running = shell(|signals| script(&format!("{};Start-Sleep 30", set(signals.ready))));
    assert_eq!(running.wait_until_ready(LONG), Ok(()));
    let held = Instant::now().checked_sub(HELD_LIMIT).unwrap();
    let refused = running.authorize(held, || unreachable!());
    assert_eq!(refused, Err(Stop::Late));
    assert!(take(&running.decision), "nothing was decided");
}

/// Playprint is suspended after its decision. It still holds the only instance: the
/// one that the setup opens ends at once, and says it to a Playprint that must stay.
#[test]
fn a_playprint_that_wakes_up_too_late_stays_open() {
    let Some(probe) = Probe::new(300, 300) else {
        return;
    };
    let mut playprint = Playprint::open();
    let (mut running, place) = loop {
        let (running, place) = probe.start(&playprint, "late");
        if running.wait_until_ready(LONG).is_ok() {
            break (running, place);
        }
        drop(running);
        fs::remove_dir_all(place).unwrap();
    };
    let process = running.process.try_clone().unwrap();
    // SAFETY: the process is open.
    let gave_up = || unsafe {
        WaitForSingleObject(handle(&process), millis(LONG));
    };
    let refused = running.authorize(Instant::now(), gave_up);
    let Err(Stop::Ended(code)) = refused else {
        panic!("{refused:?}");
    };
    // Rather than its decision, the setup may have seen its own.
    assert!([5, 7].contains(&code));
    if code == 7 {
        assert_eq!(openings(&place), 1);
    }
    assert!(playprint.0.try_wait().unwrap().is_none(), "it is there");
    assert!(place.join("playprint.exe").exists() && !place.join("written.txt").exists());

    // The setup still waits, but not for long.
    let mut running = shell(|signals| script(&format!("{};Start-Sleep 60", set(signals.ready))));
    assert_eq!(running.wait_until_ready(LONG), Ok(()));
    let late = running.authorize(Instant::now(), || thread::sleep(END_LIMIT));
    assert_eq!(late, Err(Stop::Late));
    // Closed by the player before the setup is ended, it must not go on.
    assert!(take(&running.decision));
    running.end().unwrap();
    assert_eq!(count_of(&running.job).unwrap(), 0);
    // A setup that would survive it finds the decision again, and gives up.
    assert!(take(&running.decision));
}

#[test]
fn playprint_gives_up_long_before_the_setup() {
    let hooks = include_str!("../../../installer/hooks.nsh");
    let define = "!define CLOSING_MS ";
    let closing = hooks
        .lines()
        .find_map(|line| line.trim().strip_prefix(define));
    let closing = Duration::from_millis(closing.unwrap().parse().unwrap());
    assert!(HELD_LIMIT < END_LIMIT && END_LIMIT * 5 <= closing);
}

#[test]
fn a_failure_before_the_first_write_opens_playprint_again() {
    // The setup only learns that it was authorized by the end of Playprint, or once
    // its own limit is over.
    let Some(probe) = Probe::new(3_000, 300) else {
        return;
    };
    // The copy of the old program cannot take its name.
    let mut playprint = Playprint::open();
    let blocks = |place: &Path| {
        fs::create_dir(place.join("playprint.exe.old")).unwrap();
        fs::write(place.join("playprint.exe.old").join("other.txt"), "").unwrap();
    };
    let (running, place) = authorized(&probe, &playprint, "copy", blocks);
    playprint.end();
    assert_eq!(wait_for_end(&running), 3);
    assert_eq!(openings(&place), 1);
    assert_eq!(
        files(&place),
        ["opened.txt", "playprint.exe", "playprint.exe.old"]
    );

    // Authorized, but Playprint does not end.
    let playprint = Playprint::open();
    let (running, place) = authorized(&probe, &playprint, "open", |_| ());
    assert_eq!(wait_for_end(&running), 7);
    assert_eq!(openings(&place), 1);
    assert_eq!(files(&place), ["opened.txt", "playprint.exe"]);
}
