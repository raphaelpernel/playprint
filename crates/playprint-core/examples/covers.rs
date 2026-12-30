//! What the covers engine finds on this PC without any request, as counts only:
//! no name, no path. The stores are read only; the images it keeps go to a
//! temporary folder, deleted at the end.
//!
//!   cargo run --release -p playprint-core --example covers
#[cfg(windows)]
fn main() {
    use playprint_core::covers::{
        Caches, Cancel, Consent, Covers, Failed, Game, Origin, Reply, Transport,
    };
    use playprint_core::sources::{Places, SourceId, scan_all};

    /// No request can leave from here.
    struct NoNetwork;
    impl Transport for NoNetwork {
        fn get(&self, _: &str, _: usize, _: &Cancel) -> Result<Reply, Failed> {
            Err(Failed)
        }
    }

    let folder = tempfile::tempdir().expect("a temporary folder");
    let covers = Covers::new(
        folder.path().to_path_buf(),
        Caches::of_this_pc(),
        Box::new(NoNetwork),
    );
    let fetch = |id, source, product: &str| {
        let game = Game {
            id,
            name: "",
            source: Some((source, product)),
            consent: Consent::default(),
        };
        covers.fetch(&game, 0, &Cancel::default())
    };

    let start = std::time::Instant::now();
    let (mut games, mut cached, mut wide, mut portrait) = (0, 0, 0, 0);
    for scan in scan_all(&Places::of_this_pc()) {
        if scan.source != SourceId::Steam {
            continue;
        }
        for title in &scan.titles {
            games += 1;
            let art = fetch(games, SourceId::Steam, &title.id);
            cached += usize::from(art.cover.is_some());
            wide += usize::from(art.wide.is_some());
            portrait += usize::from(art.cover.is_some_and(|image| image.height > image.width));
        }
    }
    println!(
        "Steam: {games} games, {cached} with a cover in the local cache ({portrait} upright), \
         {wide} with a wide image"
    );
    for (id, product) in [(-1, "wow"), (-2, "diablo4")] {
        let found = fetch(id, SourceId::BattleNet, product)
            .cover
            .filter(|image| image.origin == Origin::BattleNetCache);
        match found {
            Some(image) => println!(
                "Battle.net {product}: found, {}x{}",
                image.width, image.height
            ),
            None => println!("Battle.net {product}: not found"),
        }
    }
    println!("Done in {} ms", start.elapsed().as_millis());
}

#[cfg(not(windows))]
fn main() {}
