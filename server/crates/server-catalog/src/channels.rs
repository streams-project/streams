//! Loading the channels a data set names as children's channels. The names are data the builder
//! writes, never code: this binary holds no channel name of its own. With no file the list is
//! empty and the channel part of the rule simply does not fire, like every other optional file.

use std::path::Path;

use server_domain::catalog::KidsChannels;
use tracing::warn;

/// Load children's channel names from a JSON array of strings. A file that does not read leaves
/// the list empty, and the reason is logged.
#[must_use]
pub fn load(path: &Path) -> KidsChannels {
    let read = std::fs::read_to_string(path)
        .map_err(|error| error.to_string())
        .and_then(|text| {
            serde_json::from_str::<Vec<String>>(&text).map_err(|error| error.to_string())
        });
    match read {
        Ok(names) => KidsChannels::from_names(names),
        Err(error) => {
            warn!("Children's channels left out: {error}");
            KidsChannels::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_that_is_not_a_list_of_names_leaves_the_list_empty() {
        let dir = std::env::temp_dir().join(format!("channels_{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("folder");
        let path = dir.join("channels.json");
        std::fs::write(&path, r#"{"channels": ["x"]}"#).expect("file");
        assert!(load(&path).is_empty());
        std::fs::write(&path, r#"["A Channel", "B Channel"]"#).expect("file");
        assert_eq!(load(&path).len(), 2);
        assert!(load(&dir.join("missing.json")).is_empty());
    }
}
