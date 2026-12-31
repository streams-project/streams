//! What the server makes of every title of a set, one JSON line each: whether an ordinary row may
//! hold it, whether a search finds it, how strongly it is vouched for, and whether an older
//! child's profile may see it. For measuring a set before it is served.
//!
//!     cargo run -p server-pages --example shelves -- path/to/manifest.json path/to/public.pem

use std::io::Write;
use std::path::PathBuf;

use server_catalog::DataSet;
use server_catalog::manifest::DataTrust;
use server_pages::page::{Tier, eligible};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args_os().skip(1).map(PathBuf::from);
    let (Some(manifest), Some(key)) = (args.next(), args.next()) else {
        return Err("usage: shelves <manifest.json> <public key>".into());
    };
    let data = DataSet::load(&manifest, &DataTrust::from_key_files(&[key])?)?;
    let mut out = std::io::BufWriter::new(std::io::stdout().lock());
    for item in data.catalog.findable() {
        let shelf = data.catalog.on_shelf(item.id);
        let line = serde_json::json!({
            "kind": item.media_type.as_str(),
            "id": item.title_id,
            "browse": shelf && data.catalog.row_member(item, false),
            "on_shelf": shelf,
            "score": data.catalog.proof(item.id),
            "kids": eligible(Tier::OlderKids, item, &data.profiles),
            "limit": item.cert,
            "genres": item.genres.to_strings(),
        });
        writeln!(out, "{line}")?;
    }
    Ok(())
}
