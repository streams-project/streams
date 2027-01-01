//! Time and print the choice for titles on disk: `try FOLDER` of `NAME-b0.jpg`, `NAME-l0.png`.
use std::collections::BTreeSet;
use std::io::Write as _;
use std::time::Instant;

fn main() -> std::io::Result<()> {
    let folder = std::path::PathBuf::from(std::env::args().nth(1).unwrap_or_default());
    let mut names = BTreeSet::new();
    for file in std::fs::read_dir(&folder)? {
        let file = file?.file_name().to_string_lossy().into_owned();
        if let Some((name, _)) = file.rsplit_once('-') {
            names.insert(name.to_owned());
        }
    }
    let read = |name: &str, kind: char, end: &str, many: usize| -> Vec<Vec<u8>> {
        (0..many)
            .map_while(|n| std::fs::read(folder.join(format!("{name}-{kind}{n}.{end}"))).ok())
            .collect()
    };
    let mut took = Vec::new();
    let mut out = std::io::stdout().lock();
    for name in &names {
        let (pictures, letterings) = (read(name, 'b', "jpg", 5), read(name, 'l', "png", 2));
        let mut best = f64::MAX;
        let mut place = None;
        for _ in 0..5 {
            let from = Instant::now();
            place = server_cards::choose(&pictures, &letterings);
            best = best.min(from.elapsed().as_secs_f64() * 1000.0);
        }
        took.push(best);
        match place {
            Some(p) => writeln!(
                out,
                "{{\"id\":\"{name}\",\"b\":{},\"l\":{},\"white\":{},\"at\":{:?}}}",
                p.picture, p.lettering, p.white, p.at
            )?,
            None => writeln!(out, "{{\"id\":\"{name}\"}}")?,
        }
    }
    took.sort_by(f64::total_cmp);
    if let (Some(half), Some(most)) = (took.get(took.len() / 2), took.last()) {
        writeln!(
            std::io::stderr(),
            "titles {} ms {half:.2} most {most:.2}",
            took.len()
        )?;
    }
    Ok(())
}
