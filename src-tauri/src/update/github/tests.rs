//! The real updater against a server that only exists here. Nothing is ever
//! installed: `install` only gets files that it must refuse.

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::Mutex;
use std::thread;
use std::time::Instant;

use serde_json::{Value, json};
use tauri::App;
use tauri::test::{MockRuntime, mock_builder, mock_context, noop_assets};

use super::*;

const SETUP: &[u8] = include_bytes!("../fixtures/setup.bin");
const KEY: &str = include_str!("../fixtures/ours.pub");
const SIGNED: &str = include_str!("../fixtures/signed-9.1.0.sig");
const OTHER_KEY: &str = include_str!("../fixtures/other-key.sig");
const NO_VERSION: &str = include_str!("../fixtures/no-version.sig");

const REAL: &str = include_str!("../../../tauri.conf.json");
const TEST: &str = include_str!("../../../tauri.test.conf.json");
const DEVELOPMENT: &str = include_str!("../../../tauri.dev.conf.json");

type Answer = Box<dyn Fn(&str, &mut TcpStream) + Send + Sync>;

/// A server of this test only, which remembers the requests.
struct Server {
    root: String,
    asked: Arc<Mutex<Vec<String>>>,
}

impl Server {
    fn new(answer: impl FnOnce(&str) -> Answer) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let root = format!("http://{}", listener.local_addr().unwrap());
        let answer = answer(&root);
        let asked = Arc::<Mutex<Vec<String>>>::default();
        let heard = asked.clone();
        thread::spawn(move || {
            for stream in listener.incoming() {
                let mut stream = stream.unwrap();
                let mut request = Vec::new();
                let mut byte = [0];
                while !request.ends_with(b"\r\n\r\n") && stream.read(&mut byte).unwrap_or(0) == 1 {
                    request.push(byte[0]);
                }
                let request = String::from_utf8(request).unwrap();
                let path = request.split(' ').nth(1).unwrap_or_default().to_owned();
                heard.lock().unwrap().push(request);
                answer(&path, &mut stream);
            }
        });
        Self { root, asked }
    }

    /// `latest.json`, then the setup whatever its address is.
    fn with(
        latest: impl FnOnce(&str) -> Value,
        setup: impl Fn(&mut TcpStream) + Send + Sync + 'static,
    ) -> Self {
        Self::new(|root| {
            let latest = latest(root).to_string();
            Box::new(move |path, stream| match path {
                "/latest.json" => send(stream, "200 OK", latest.as_bytes()),
                _ => setup(stream),
            })
        })
    }

    fn app(&self) -> App<MockRuntime> {
        app(json!([format!("{}/latest.json", self.root)]))
    }

    fn count(&self) -> usize {
        self.asked.lock().unwrap().len()
    }
}

fn app(endpoints: Value) -> App<MockRuntime> {
    app_with(endpoints, &json!(KEY.trim()))
}

fn app_with(endpoints: Value, key: &Value) -> App<MockRuntime> {
    let mut context = mock_context(noop_assets());
    context.package_info_mut().version = "9.0.0".parse().unwrap();
    let mut updater = serde_json::from_str::<Value>(REAL).unwrap()["plugins"]["updater"].take();
    updater["endpoints"] = endpoints;
    updater["dangerousInsecureTransportProtocol"] = json!(true);
    updater["pubkey"] = key.clone();
    let plugins = &mut context.config_mut().plugins.0;
    plugins.insert("updater".into(), updater);
    mock_builder()
        .plugin(tauri_plugin_updater::Builder::new().build())
        .build(context)
        .unwrap()
}

fn send(stream: &mut TcpStream, status: &str, body: &[u8]) {
    let head = format!(
        "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    let _ = stream.write_all(head.as_bytes());
    let _ = stream.write_all(body);
}

fn latest(root: &str, version: &str, signature: &str) -> Value {
    json!({
        "version": version,
        "notes": "- Un point",
        "platforms": { "windows-x86_64": {
            "url": format!("{root}/setup.exe"),
            "signature": signature.trim(),
        }},
    })
}

fn found(app: &App<MockRuntime>) -> Result<Option<Arc<dyn Release>>, Problem> {
    GitHub(app.handle().clone()).check()
}

fn offered(server: &Server) -> Arc<dyn Release> {
    let found = found(&server.app()).unwrap_or_else(|problem| panic!("{problem}"));
    found.expect("a version")
}

fn problem_of(app: &App<MockRuntime>) -> Option<Problem> {
    found(app).err()
}

fn version_of(version: &'static str) -> Result<Option<String>, Problem> {
    let server = Server::with(|root| latest(root, version, SIGNED), |_| ());
    let found = found(&server.app())?;
    Ok(found.map(|release| release.version().to_owned()))
}

#[test]
fn only_a_higher_version_that_is_not_a_trial_is_offered() {
    assert_eq!(version_of("9.1.0"), Ok(Some("9.1.0".into())));
    assert_eq!(version_of("v9.0.1"), Ok(Some("9.0.1".into())));
    for other in [
        "9.0.0",
        "8.9.9",
        "0.4.0",
        "9.1.0-beta.1",
        "10.0.0-rc.1",
        "9.0.0+7",
        "9.1.0+7",
    ] {
        assert_eq!(version_of(other), Ok(None), "{other}");
    }
    assert_eq!(version_of("bientôt"), Err(Problem::Unreadable));
}

#[test]
fn an_answer_that_is_not_the_expected_one_offers_nothing() {
    let answer = |status: &'static str, body: &'static str| {
        let server =
            Server::new(|_| Box::new(move |_, stream| send(stream, status, body.as_bytes())));
        problem_of(&server.app())
    };
    assert_eq!(answer("404 Not Found", ""), Some(Problem::Unavailable));
    assert_eq!(answer("503 Unavailable", ""), Some(Problem::Unavailable));
    for body in [
        "<html>Connexion à l'hôtel</html>",
        "",
        r#"{"version":"9.1.0"}"#,
        r#"{"version":"9.1.0","platforms":{}}"#,
    ] {
        assert_eq!(answer("200 OK", body), Some(Problem::Unreadable), "{body}");
    }
    // Far too long, whether it says so or not.
    let long = || latest("http://127.0.0.1", "9.1.0", &"A".repeat(MAX_ANSWER)).to_string();
    let announced = long();
    let server =
        Server::new(|_| Box::new(move |_, stream| send(stream, "200 OK", announced.as_bytes())));
    assert_eq!(problem_of(&server.app()), Some(Problem::Unreadable));
    let sent = Arc::<AtomicU64>::default();
    let count = sent.clone();
    let server = Server::new(|_| {
        Box::new(move |_, stream| {
            let head = "HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n";
            let _ = stream.write_all(head.as_bytes());
            let part = format!("{:x}\r\n{}\r\n", 1 << 20, " ".repeat(1 << 20));
            // It never ends by itself.
            while stream.write_all(part.as_bytes()).is_ok() {
                count.fetch_add(1, Ordering::SeqCst);
            }
        })
    });
    let started = Instant::now();
    assert_eq!(problem_of(&server.app()), Some(Problem::Unreadable));
    assert!(started.elapsed() < Duration::from_secs(5));
    assert!(sent.load(Ordering::SeqCst) < 64);
    // Cut in the middle.
    let server = Server::new(|_| {
        Box::new(|_, stream| {
            let _ = stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 900\r\n\r\n{\"vers");
        })
    });
    assert!(problem_of(&server.app()).is_some());
}

#[test]
fn without_a_connection_or_an_address_it_is_said() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let free = listener.local_addr().unwrap();
    drop(listener);
    let offline = app(json!([format!("http://{free}/latest.json")]));
    assert_eq!(problem_of(&offline), Some(Problem::Offline));
    assert_eq!(problem_of(&app(json!([]))), Some(Problem::NoSource));
}

#[test]
fn a_file_or_a_redirection_elsewhere_is_refused() {
    let elsewhere = Server::with(|root| latest(root, "9.1.0", SIGNED), |_| ());
    let other = elsewhere.root.clone();
    let server = Server::with(|_| latest(&other, "9.1.0", SIGNED), |_| ());
    assert_eq!(problem_of(&server.app()), Some(Problem::Unreadable));

    let head = format!(
        "HTTP/1.1 302 Found\r\nLocation: {}/latest.json\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
        elsewhere.root
    );
    let server = Server::new(|_| {
        Box::new(move |_, stream| {
            let _ = stream.write_all(head.as_bytes());
        })
    });
    assert_eq!(problem_of(&server.app()), Some(Problem::Unavailable));
    assert_eq!((server.count(), elsewhere.count()), (1, 0));
}

#[test]
fn only_the_releases_of_playprint_over_https() {
    let real: Value = serde_json::from_str(REAL).unwrap();
    let endpoint = real["plugins"]["updater"]["endpoints"][0].as_str().unwrap();
    let trust = Trust::of(&endpoint.parse().unwrap());
    let ours = "github.com/raphaelpernel/playprint/releases/download";
    for (url, has_file, follows) in [
        (format!("https://{ours}/v9.1.0/setup.exe"), true, true),
        (
            "https://release-assets.githubusercontent.com/a?b=1".into(),
            false,
            true,
        ),
        (format!("http://{ours}/v9.1.0/setup.exe"), false, false),
        (
            "https://github.com/raphaelpernel/playprint/releases/latest/download/latest.json"
                .into(),
            false,
            true,
        ),
        (
            "https://objects.githubusercontent.com/a?b=1".into(),
            false,
            true,
        ),
        // Of GitHub, but anyone can put a file there.
        (
            "https://github.com/someone/playprint/releases/download/a.exe".into(),
            false,
            false,
        ),
        (
            format!("https://{ours}/../../../../someone/a.exe"),
            false,
            false,
        ),
        (
            format!("https://{ours}/%2e%2e/%2e%2e/raw/main/a.exe"),
            false,
            false,
        ),
        (
            "https://raw.githubusercontent.com/someone/a/main/a.exe".into(),
            false,
            false,
        ),
        (
            "https://release-assets.githubusercontent.com.example/a.exe".into(),
            false,
            false,
        ),
        (
            format!("https://{}", ours.replace(".com", ".com:8443")),
            false,
            false,
        ),
        (format!("https://me@{ours}/a.exe"), false, false),
        (
            format!("https://{}/a.exe", ours.replace(".com", ".com.example")),
            false,
            false,
        ),
        (
            "https://notgithubusercontent.com/a.exe".into(),
            false,
            false,
        ),
        ("http://127.0.0.1:1431/setup.exe".into(), false, false),
        ("file:///C:/setup.exe".into(), false, false),
    ] {
        let parsed: Url = url.parse().unwrap();
        assert_eq!(trust.has_file(&parsed), has_file, "{url}");
        assert_eq!(trust.follows(&parsed), follows, "{url}");
    }
}

/// Downloads version 9.1.0 from a server that sends the setup so.
fn downloaded(
    signature: &str,
    setup: impl Fn(&mut TcpStream) + Send + Sync + 'static,
) -> Result<Vec<u8>, Problem> {
    let server = Server::with(|root| latest(root, "9.1.0", signature), setup);
    offered(&server).download(&|_, _| (), &Cancel::default())
}

fn whole(stream: &mut TcpStream) {
    send(stream, "200 OK", SETUP);
}

/// The first five bytes of the setup, and nothing after.
fn beginning(stream: &mut TcpStream) {
    let head = format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n", SETUP.len());
    let _ = stream.write_all(head.as_bytes());
    let _ = stream.write_all(&SETUP[..5]);
}

fn silent(stream: &mut TcpStream) {
    beginning(stream);
    thread::sleep(SILENCE * 4);
}

#[test]
fn only_what_our_key_signed_for_this_version_is_kept() {
    assert_eq!(downloaded(SIGNED, whole), Ok(SETUP.to_vec()));
    assert_eq!(downloaded(OTHER_KEY, whole), Err(Problem::Forged));
    assert_eq!(downloaded(NO_VERSION, whole), Err(Problem::Forged));
    assert_eq!(downloaded("", whole), Err(Problem::Forged));
    let altered = |stream: &mut TcpStream| send(stream, "200 OK", &[SETUP, b"!"].concat());
    assert_eq!(downloaded(SIGNED, altered), Err(Problem::Forged));

    // An earlier setup, really signed, announced as a new version.
    let server = Server::with(|root| latest(root, "9.2.0", SIGNED), whole);
    let release = offered(&server);
    let refused = release.download(&|_, _| (), &Cancel::default());
    assert_eq!(refused, Err(Problem::Forged));
    // The same just before installing, whatever is given.
    assert_eq!(release.prepare(SETUP).err(), Some(Problem::Forged));
    assert!(!release.is_of(SETUP));
    let server = Server::with(|root| latest(root, "9.1.0", SIGNED), whole);
    let release = offered(&server);
    assert!(release.is_of(SETUP) && !release.is_of(b"autre"));
    // Really signed, but it is not a program.
    assert_eq!(release.prepare(SETUP).err(), Some(Problem::Forged));
}

#[test]
fn a_download_that_stops_is_given_up() {
    assert_eq!(downloaded(SIGNED, beginning), Err(Problem::Cut));
    let started = Instant::now();
    assert_eq!(downloaded(SIGNED, silent), Err(Problem::Cut));
    assert!(started.elapsed() < SILENCE * 3);
    let refused = |stream: &mut TcpStream| send(stream, "404 Not Found", b"");
    assert_eq!(downloaded(SIGNED, refused), Err(Problem::Unavailable));
    let endless = |stream: &mut TcpStream| send(stream, "200 OK", &[0; 9_000]);
    assert_eq!(downloaded(SIGNED, endless), Err(Problem::Forged));
}

#[test]
fn a_cancelled_download_ends_at_once() {
    let server = Server::with(|root| latest(root, "9.1.0", SIGNED), silent);
    let release = offered(&server);
    let cancel = Cancel::default();
    let started = Instant::now();
    let progress = |received, total| {
        assert_eq!((received, total), (5, Some(SETUP.len() as u64)));
        let cancel = cancel.clone();
        thread::spawn(move || {
            thread::sleep(Duration::from_millis(100));
            cancel.cancel();
        });
    };
    assert!(release.download(&progress, &cancel).is_err());
    assert!(started.elapsed() < SILENCE);
}

#[test]
fn a_full_disk_is_said() {
    assert_eq!(of_disk(&ErrorKind::StorageFull.into()), Problem::Full);
    let refused = ErrorKind::PermissionDenied.into();
    assert_eq!(of_disk(&refused), Problem::Refused);
}

#[test]
fn a_setup_that_stops_says_why() {
    let of = |code| of_stop(&Stop::Ended(code));
    assert_eq!(of(NO_ROOM), Problem::Full);
    assert_eq!(of(NOT_OURS), Problem::Elsewhere);
    // Done without a word, crashed, or never answered.
    for code in [0, 1, 5, 0xC000_0005] {
        assert_eq!(of(code), Problem::Stopped);
    }
    for stop in [Stop::Silent, Stop::Late] {
        assert_eq!(of_stop(&stop), Problem::Stopped);
    }
    // The two codes are those of the setup.
    let hooks = include_str!("../../../installer/hooks.nsh");
    assert!(hooks.contains(&format!("!define NO_ROOM {NO_ROOM}")));
    assert!(hooks.contains(&format!("!define NOT_OURS {NOT_OURS}")));
    for (option, variable) in [
        (READY, "WaitedBy"),
        (DECISION, "Decision"),
        (ENDING, "Ending"),
    ] {
        assert!(hooks.contains(&format!("\"{option}\" ${variable}")));
    }
}

#[test]
fn a_request_says_nothing_about_the_player() {
    let server = Server::with(|root| latest(root, "9.1.0", SIGNED), whole);
    let release = offered(&server);
    release.download(&|_, _| (), &Cancel::default()).unwrap();
    let asked = server.asked.lock().unwrap();
    assert_eq!(asked.len(), 2);
    let lines = ["GET /latest.json HTTP/1.1", "GET /setup.exe HTTP/1.1"];
    for (request, line) in asked.iter().zip(lines) {
        let mut said = request.trim_end().lines();
        assert_eq!(said.next(), Some(line));
        for header in said {
            let (name, value) = header.split_once(": ").unwrap();
            let expected = match name.to_lowercase().as_str() {
                "accept" => ["application/json", "application/octet-stream"].contains(&value),
                "user-agent" => value == "Playprint" || value.starts_with("tauri-plugin-updater/"),
                "host" => server.root.ends_with(value),
                _ => false,
            };
            assert!(expected, "{header}");
        }
    }
}

/// A setup signed with our real key, which is never in the repository. On demand:
/// PLAYPRINT_SIGNED is the folder that `npm run app:release` fills.
#[test]
#[ignore = "needs a real signed setup"]
fn the_test_identity_refuses_a_real_setup() {
    let folder = std::path::PathBuf::from(std::env::var_os("PLAYPRINT_SIGNED").unwrap());
    let latest: Value =
        serde_json::from_slice(&std::fs::read(folder.join("latest.json")).unwrap()).unwrap();
    let entry = &latest["platforms"]["windows-x86_64"];
    let name = entry["url"].as_str().unwrap().rsplit('/').next().unwrap();
    let setup = std::fs::read(folder.join(name)).unwrap();
    let mut answer = latest.clone();
    answer["platforms"]["windows-x86_64"]["url"] = json!("http://127.0.0.1:1431/setup.exe");
    let is_accepted = |configuration: &str| {
        let own: Value = serde_json::from_str(configuration).unwrap();
        let app = app_with(
            json!(["http://127.0.0.1:1431/latest.json"]),
            &own["plugins"]["updater"]["pubkey"],
        );
        let updater = app
            .updater_builder()
            .version_comparator(|_, _| true)
            .build()
            .unwrap();
        let update = updater.restore_update(answer.clone()).unwrap().unwrap();
        update.verify(&setup).is_ok()
    };
    assert!(is_accepted(REAL));
    assert!(!is_accepted(TEST));
}

/// The configuration of the real build: `tauri build` reads this file alone.
#[test]
fn the_real_build_only_knows_github_and_our_key() {
    let real: Value = serde_json::from_str(REAL).unwrap();
    let updater = &real["plugins"]["updater"];
    let address = "https://github.com/raphaelpernel/playprint/releases/latest/download/latest.json";
    assert_eq!(updater["endpoints"], json!([address]));
    assert_eq!(updater["requireSignedVersion"], json!(true));
    assert!(updater["pubkey"].as_str().unwrap().len() > 100);
    for insecure in ["dangerous", "127.0.0.1", "localhost", "allowDowngrades"] {
        assert!(!updater.to_string().contains(insecure), "{insecure}");
    }
    // An ordinary build needs no key.
    assert_eq!(real["bundle"]["createUpdaterArtifacts"], Value::Null);

    let test: Value = serde_json::from_str(TEST).unwrap();
    assert_eq!(test["identifier"], json!("fr.playprint.desktop.test"));
    let local = &test["plugins"]["updater"]["endpoints"][0];
    assert!(local.as_str().unwrap().starts_with("http://127.0.0.1:"));
    // The key of these tests, which nobody has: a real setup is refused.
    let own = &test["plugins"]["updater"]["pubkey"];
    assert_ne!(*own, updater["pubkey"]);
    assert_eq!(*own, json!(KEY.trim()));
    let development: Value = serde_json::from_str(DEVELOPMENT).unwrap();
    let none = &development["plugins"]["updater"]["endpoints"];
    assert_eq!(*none, json!([]));
}
