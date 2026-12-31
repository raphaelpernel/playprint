//! What is asked of Steam, and of no one else. A request carries the AppID or
//! the title in its address, and nothing about the player or this PC.

use serde_json::Value;

use super::picture::MAX_BYTES;
use super::{Cancel, Kind, Missing};

const IMAGES: &str = "https://shared.steamstatic.com/store_item_assets/steam/apps";
const SEARCH: &str = "https://store.steampowered.com/api/storesearch/?l=english&cc=FR&term=";
/// Domains a redirection may lead to.
const STEAM: [&str; 2] = ["steamstatic.com", "steampowered.com"];
const MAX_REDIRECTS: usize = 3;
const MAX_SEARCH_BYTES: usize = 512 * 1024;

/// What a server answered.
pub enum Reply {
    Body(Vec<u8>),
    Redirect(String),
    NotFound,
    /// Stopped while receiving: longer than asked.
    TooLarge,
}

/// Nothing usable was received: offline, too slow, an error of the server.
#[derive(Debug)]
pub struct Failed;

/// One `GET`, without cookies, identifiers or automatic redirections.
pub trait Transport: Send + Sync {
    fn get(&self, url: &str, limit: usize, cancel: &Cancel) -> Result<Reply, Failed>;
}

/// How one search asks: each request, a redirection included, needs the
/// permission of that moment.
pub(super) struct Line<'a> {
    pub network: &'a dyn Transport,
    pub cancel: &'a Cancel,
    pub prepare: &'a dyn Fn() -> Result<(), Missing>,
}

pub(super) enum Download {
    Body(Vec<u8>),
    NotFound,
    /// Too long, or sent elsewhere than to Steam.
    Refused,
    Failed,
}

pub(super) fn image_address(app: u32, kind: Kind) -> String {
    let file = match kind {
        Kind::Cover => "library_600x900_2x.jpg",
        Kind::Wide => "library_hero.jpg",
    };
    format!("{IMAGES}/{app}/{file}")
}

pub(super) fn cover(line: &Line, app: u32, kind: Kind) -> Download {
    follow(line, image_address(app, kind), MAX_BYTES)
}

pub(super) enum Search {
    Found(u32),
    /// Steam answered, without a title identical to this one.
    None,
    Failed,
}

/// The AppID of the game whose title is identical to `title`.
pub(super) fn search(line: &Line, title: &str) -> Search {
    let wanted = title_key(title);
    let address = format!("{SEARCH}{}", encoded(plain(title).trim()));
    let Download::Body(body) = follow(line, address, MAX_SEARCH_BYTES) else {
        return Search::Failed;
    };
    let Ok(answer) = serde_json::from_slice::<Value>(&body) else {
        return Search::Failed;
    };
    let Some(items) = answer["items"].as_array() else {
        return Search::Failed;
    };
    let app = items.iter().find_map(|item| {
        let name = item["name"].as_str()?;
        let same = item["type"] == "app" && title_key(name) == wanted;
        same.then(|| u32::try_from(item["id"].as_u64()?).ok())?
    });
    app.map_or(Search::None, Search::Found)
}

/// Two titles are the same when only case, `®` and `™` differ.
pub(super) fn title_key(title: &str) -> String {
    plain(title).trim().to_lowercase()
}

fn plain(title: &str) -> String {
    title.chars().filter(|c| !matches!(c, '®' | '™')).collect()
}

fn encoded(text: &str) -> String {
    text.bytes()
        .map(|byte| match byte {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                char::from(byte).to_string()
            }
            byte => format!("%{byte:02X}"),
        })
        .collect()
}

/// The host of an `https` address of Steam, or `None` for any other address.
fn steam_host(url: &str) -> Option<&str> {
    let rest = url.strip_prefix("https://")?;
    let host = &rest[..rest.find(['/', '?', '#']).unwrap_or(rest.len())];
    let plain = host
        .bytes()
        .all(|c| c.is_ascii_alphanumeric() || c == b'.' || c == b'-');
    let ours = STEAM.iter().any(|domain| {
        host.strip_suffix(domain)
            .is_some_and(|start| start.is_empty() || start.ends_with('.'))
    });
    (plain && ours).then_some(host)
}

fn follow(line: &Line, mut url: String, limit: usize) -> Download {
    for _ in 0..=MAX_REDIRECTS {
        let Some(host) = steam_host(&url) else {
            return Download::Refused;
        };
        if (line.prepare)().is_err() || line.cancel.is_cancelled() {
            return Download::Failed;
        }
        match line.network.get(&url, limit, line.cancel) {
            Ok(Reply::Body(body)) if body.len() <= limit => return Download::Body(body),
            Ok(Reply::Body(_) | Reply::TooLarge) => return Download::Refused,
            Ok(Reply::NotFound) => return Download::NotFound,
            Ok(Reply::Redirect(to)) => {
                url = if to.starts_with('/') && !to.starts_with("//") {
                    format!("https://{host}{to}")
                } else {
                    to
                };
            }
            Err(Failed) => return Download::Failed,
        }
    }
    Download::Refused
}

#[cfg(test)]
pub(super) mod tests {
    use std::sync::{Arc, Mutex};

    use super::*;

    fn line<'a>(network: &'a Fake, cancel: &'a Cancel) -> Line<'a> {
        Line {
            network,
            cancel,
            prepare: &|| Ok(()),
        }
    }

    type Answer = dyn Fn(&str) -> Result<Reply, Failed> + Send + Sync;

    /// A network that only exists here, and remembers what was asked.
    #[derive(Clone)]
    pub(in crate::covers) struct Fake {
        pub asked: Arc<Mutex<Vec<String>>>,
        answer: Arc<Answer>,
    }

    impl Fake {
        pub(in crate::covers) fn new(
            answer: impl Fn(&str) -> Result<Reply, Failed> + Send + Sync + 'static,
        ) -> Self {
            Self {
                asked: Arc::default(),
                answer: Arc::new(answer),
            }
        }

        pub(in crate::covers) fn count(&self) -> usize {
            self.asked.lock().unwrap().len()
        }
    }

    impl Transport for Fake {
        fn get(&self, url: &str, _: usize, _: &Cancel) -> Result<Reply, Failed> {
            self.asked.lock().unwrap().push(url.to_owned());
            (self.answer)(url)
        }
    }

    pub(in crate::covers) fn results(items: &[(&str, &str, u32)]) -> Vec<u8> {
        let items: Vec<_> = items
            .iter()
            .map(|(kind, name, id)| serde_json::json!({ "type": kind, "name": name, "id": id }))
            .collect();
        serde_json::json!({ "total": items.len(), "items": items })
            .to_string()
            .into_bytes()
    }

    fn found(title: &str, items: &'static [(&str, &str, u32)]) -> Option<u32> {
        let network = Fake::new(move |_| Ok(Reply::Body(results(items))));
        match search(&line(&network, &Cancel::default()), title) {
            Search::Found(app) => Some(app),
            Search::None => None,
            Search::Failed => panic!("the search failed"),
        }
    }

    #[test]
    fn only_an_identical_title_is_accepted() {
        let items = &[
            ("app", "Lune Rouge: Tabletop Pack", 1),
            ("bundle", "Lune Rouge", 2),
            ("app", "LUNE ROUGE™", 3),
        ];
        assert_eq!(found("Lune® Rouge", items), Some(3));
        assert_eq!(found("Lune", items), None);
        assert_eq!(found("Lune  Rouge", items), None);
    }

    #[test]
    fn the_title_is_the_only_thing_that_changes_in_the_address() {
        let network = Fake::new(|_| Ok(Reply::Body(results(&[]))));
        search(&line(&network, &Cancel::default()), "Éclat® & Co™ #2?");
        assert_eq!(
            *network.asked.lock().unwrap(),
            [
                "https://store.steampowered.com/api/storesearch/?l=english&cc=FR&term=\
              %C3%89clat%20%26%20Co%20%232%3F"
            ]
        );
        assert_eq!(
            image_address(10, Kind::Cover),
            "https://shared.steamstatic.com/store_item_assets/steam/apps/10/library_600x900_2x.jpg"
        );
        assert_eq!(
            image_address(10, Kind::Wide),
            "https://shared.steamstatic.com/store_item_assets/steam/apps/10/library_hero.jpg"
        );
    }

    #[test]
    fn redirections_stay_on_steam_over_https() {
        for (to, followed) in [
            ("https://cdn.cloudflare.steamstatic.com/a.jpg", true),
            ("https://steamstatic.com/a.jpg", true),
            ("/a.jpg", true),
            ("http://shared.steamstatic.com/a.jpg", false),
            ("https://elsewhere.example/a.jpg", false),
            ("https://steamstatic.com.example/a.jpg", false),
            ("https://notsteamstatic.com/a.jpg", false),
            ("https://steamstatic.com@example.com/a.jpg", false),
            ("https://example.com\\@a.steamstatic.com/a.jpg", false),
            ("https://shared.steamstatic.com:8080/a.jpg", false),
            ("//example.com/a.jpg", false),
            ("a.jpg", false),
        ] {
            let network = Fake::new(move |url| {
                Ok(if url.ends_with("a.jpg") {
                    Reply::Body(vec![1])
                } else {
                    Reply::Redirect(to.to_owned())
                })
            });
            let download = cover(&line(&network, &Cancel::default()), 10, Kind::Cover);
            assert_eq!(matches!(download, Download::Body(_)), followed, "{to}");
            assert_eq!(network.count(), if followed { 2 } else { 1 }, "{to}");
        }
        let turning = Fake::new(|url| Ok(Reply::Redirect(url.to_owned())));
        let download = cover(&line(&turning, &Cancel::default()), 10, Kind::Cover);
        assert!(matches!(download, Download::Refused));
        assert_eq!(turning.count(), MAX_REDIRECTS + 1);
    }
}
