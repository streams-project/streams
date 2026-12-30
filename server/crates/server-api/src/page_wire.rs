//! A page written from tiles that were written before. A tile is the same on every page that shows
//! it, so its bytes are kept with it and copied into place, and only what is the page's own is
//! written for the page. The bytes are those the whole page would have been written as.

use contract_proto::contract as p;
use contract_proto::convert::{ConvertError, ProtoWire};
use contract_proto::prost::Message;
use contract_proto::prost::encoding::{
    WireType, encode_key, encode_varint, encoded_len_varint, key_len,
};
use server_rules::answer::{Cleared, SafeMore, SafeScreen, SafeSection, SafeTile};

/// The numbers of the fields that hold a page's parts, from `contract/v1/screen.proto`.
const SECTION_TILES: u32 = 4;
const SCREEN_SECTIONS: u32 = 2;
const MORE_SECTIONS: u32 = 1;
const MORE_TILES: u32 = 2;

/// A page that knows its parts.
pub trait Paged: Cleared {
    /// The page as protobuf.
    ///
    /// # Errors
    /// A value of the page has no form on the wire.
    fn written(&self) -> Result<Vec<u8>, ConvertError>;
}

/// The bytes one part takes inside the message that holds it.
fn framed(tag: u32, len: usize) -> usize {
    key_len(tag) + encoded_len_varint(len as u64) + len
}

fn open(tag: u32, len: usize, to: &mut Vec<u8>) {
    encode_key(tag, WireType::LengthDelimited, to);
    encode_varint(len as u64, to);
}

fn bytes_of(tile: &SafeTile) -> Result<&[u8], ConvertError> {
    tile.written(ProtoWire::encode_proto)
}

fn tiles_len(tag: u32, tiles: &[SafeTile]) -> Result<usize, ConvertError> {
    tiles
        .iter()
        .try_fold(0, |sum, tile| Ok(sum + framed(tag, bytes_of(tile)?.len())))
}

fn put_tiles(tag: u32, tiles: &[SafeTile], to: &mut Vec<u8>) -> Result<(), ConvertError> {
    for tile in tiles {
        let bytes = bytes_of(tile)?;
        open(tag, bytes.len(), to);
        to.extend_from_slice(bytes);
    }
    Ok(())
}

/// A section but for its tiles: what goes ahead of them and what goes after.
struct Ends<'a> {
    before: p::Section,
    after: p::Section,
    tiles: &'a [SafeTile],
    len: usize,
}

fn ends(section: &SafeSection) -> Result<Ends<'_>, ConvertError> {
    let mut before = section.head().to_proto()?;
    let after = p::Section {
        cursor: before.cursor.take(),
        notice: before.notice.take(),
        ..p::Section::default()
    };
    let tiles = section.tiles();
    let len = before.encoded_len() + tiles_len(SECTION_TILES, tiles)? + after.encoded_len();
    Ok(Ends {
        before,
        after,
        tiles,
        len,
    })
}

fn all_ends(sections: &[SafeSection]) -> Result<Vec<Ends<'_>>, ConvertError> {
    sections.iter().map(ends).collect()
}

fn put_sections(tag: u32, sections: &[Ends<'_>], to: &mut Vec<u8>) -> Result<(), ConvertError> {
    for section in sections {
        open(tag, section.len, to);
        section.before.encode_raw(to);
        put_tiles(SECTION_TILES, section.tiles, to)?;
        section.after.encode_raw(to);
    }
    Ok(())
}

fn sections_len(tag: u32, sections: &[Ends<'_>]) -> usize {
    sections.iter().map(|one| framed(tag, one.len)).sum()
}

impl Paged for SafeScreen {
    fn written(&self) -> Result<Vec<u8>, ConvertError> {
        let mut after = self.head().to_proto()?;
        let before = p::Screen {
            name: after.name.take(),
            ..p::Screen::default()
        };
        let sections = all_ends(self.sections())?;
        let len =
            before.encoded_len() + sections_len(SCREEN_SECTIONS, &sections) + after.encoded_len();
        let mut to = Vec::with_capacity(len);
        before.encode_raw(&mut to);
        put_sections(SCREEN_SECTIONS, &sections, &mut to)?;
        after.encode_raw(&mut to);
        Ok(to)
    }
}

impl Paged for SafeMore {
    fn written(&self) -> Result<Vec<u8>, ConvertError> {
        let after = self.head().to_proto()?;
        let sections = all_ends(self.sections())?;
        let len = sections_len(MORE_SECTIONS, &sections)
            + tiles_len(MORE_TILES, self.tiles())?
            + after.encoded_len();
        let mut to = Vec::with_capacity(len);
        put_sections(MORE_SECTIONS, &sections, &mut to)?;
        put_tiles(MORE_TILES, self.tiles(), &mut to)?;
        after.encode_raw(&mut to);
        Ok(to)
    }
}

#[cfg(test)]
mod tests {
    use contract::error::Notice;
    use contract::screen::{Badge, BadgeKind, Cursor, RefreshTrigger, ScreenName, SectionKind};
    use server_catalog::DataSet;
    use server_catalog::sample::{sample_trust, write_sample};
    use server_rules::answer::{Images, TileExtras};
    use server_rules::{Tier, Viewer};

    use super::*;

    fn tiles(test: &str) -> Vec<SafeTile> {
        let dir = std::env::temp_dir().join(format!("page_wire_{test}_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let set = DataSet::load(&write_sample(&dir), &sample_trust()).unwrap();
        let _ = std::fs::remove_dir_all(&dir);
        let viewer = Viewer::visitor(Tier::Adult);
        let images = Images::new(Some("https://images.example/t"));
        let mut keys = set.vectors.ids.clone();
        keys.sort_unstable();
        let tiles = keys.into_iter().enumerate().filter_map(|(at, key)| {
            let extras = TileExtras {
                badges: (at % 3 == 0)
                    .then(|| Badge {
                        kind: BadgeKind::Ranked,
                        rank: u32::try_from(at).ok(),
                    })
                    .into_iter()
                    .collect(),
                percent: (at % 5 == 0).then_some(40),
                ..TileExtras::default()
            };
            SafeTile::new(viewer.see(&set, key)?, &images, extras)
        });
        tiles.take(60).collect()
    }

    fn sections(tiles: &[SafeTile]) -> Vec<SafeSection> {
        let row = |id: &str, tiles: &[SafeTile], cursor: Option<&str>| {
            SafeSection::new(
                id.to_owned(),
                SectionKind::Row,
                (id != "bare").then(|| format!("Row {id}")),
                tiles.to_vec(),
                cursor.map(|at| Cursor(at.to_owned())),
            )
        };
        let notice = Notice {
            label: String::from("games.off"),
            text: String::from("Not yet"),
            action_label: None,
            action_address: None,
        };
        vec![
            row("one", &tiles[..1], None),
            row("many", tiles, Some("next-part")),
            row("bare", &[], Some("c")),
            SafeSection::notice(String::from("said"), notice),
            // The same tiles again, written already.
            row("again", &tiles[..15], None),
        ]
    }

    #[test]
    fn a_page_from_written_tiles_is_the_page_written_whole() {
        let tiles = tiles("page");
        assert!(tiles.len() > 40, "{} tiles", tiles.len());
        for (sections, cursor) in [
            (sections(&tiles), Some(Cursor(String::from("rest")))),
            (sections(&tiles), None),
            (Vec::new(), None),
        ] {
            let refresh = vec![RefreshTrigger::Focus, RefreshTrigger::ListChange];
            let page = SafeScreen::new(ScreenName::Home, sections, 900, refresh, cursor);
            for _ in 0..2 {
                assert_eq!(
                    page.written().unwrap(),
                    page.whole().encode_proto().unwrap()
                );
            }
        }
    }

    #[test]
    fn a_part_from_written_tiles_is_the_part_written_whole() {
        let tiles = tiles("part");
        for (sections, tiles, cursor) in [
            (sections(&tiles), Vec::new(), Some("rest")),
            (Vec::new(), tiles.clone(), Some("rest")),
            (Vec::new(), tiles, None),
            (Vec::new(), Vec::new(), None),
        ] {
            let part = SafeMore::new(sections, tiles, cursor.map(|at| Cursor(at.to_owned())));
            assert_eq!(
                part.written().unwrap(),
                part.whole().encode_proto().unwrap()
            );
        }
    }
}
