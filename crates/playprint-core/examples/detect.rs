//! What the detection finds on this PC, as counts only: no name, no path.
//! It reads the same files as the app, opens no database and writes nothing.
//!
//!   cargo run --release -p playprint-core --example detect
#[cfg(windows)]
fn main() {
    use playprint_core::rules::{Decision, decide};
    use playprint_core::sources::{Files, Places, scan_all};

    let start = std::time::Instant::now();
    let scans = scan_all(&Places::of_this_pc());
    println!("Read in {} ms", start.elapsed().as_millis());
    for scan in &scans {
        let (mut decided, mut questions, mut nothing, mut cut) = (0, 0, 0, 0);
        for title in &scan.titles {
            let Files::Folder(listing) = &title.files else {
                decided += 1;
                continue;
            };
            cut += usize::from(!listing.complete);
            match decide(listing, title.hint.as_deref()) {
                Decision::Game(_) => decided += 1,
                Decision::Ask(files) if files.is_empty() => nothing += 1,
                Decision::Ask(_) => questions += 1,
            }
        }
        println!(
            "{}: {:?}, {} games, {decided} decided, {questions} to confirm among several files, \
             {nothing} without a plausible file, {cut} not fully listed",
            scan.source.key(),
            scan.state,
            scan.titles.len(),
        );
    }
}

#[cfg(not(windows))]
fn main() {}
