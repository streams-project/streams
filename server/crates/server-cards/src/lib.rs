//! The wide card of any title: which picture, which drawn name, and where on the picture the name
//! stands. Worked out from a few small files in a hundredth of a second, so it needs no list made
//! beforehand and no person to look at each title.

mod ask;
mod book;
pub mod faces;
pub mod picture;
pub mod place;

use rayon::prelude::*;

pub use ask::{Service, Title};
pub use book::{Before, Book, Lacks};
pub use place::Place;

use picture::{Lettering, Picture};
use place::Seen;

/// Choose from files as they came. A file that cannot be read is passed over.
#[must_use]
pub fn choose<P, L>(pictures: &[P], letterings: &[L]) -> Option<Place>
where
    P: AsRef<[u8]> + Sync,
    L: AsRef<[u8]> + Sync,
{
    let (pictures, letterings) = rayon::join(
        || -> Vec<(usize, Seen)> {
            pictures
                .par_iter()
                .enumerate()
                .filter_map(|(at, file)| Some((at, Seen::of(&Picture::read(file.as_ref())?, at))))
                .collect()
        },
        || -> Vec<Option<Lettering>> {
            letterings
                .par_iter()
                .map(|file| Lettering::read(file.as_ref()))
                .collect()
        },
    );
    place::place(&pictures, &letterings)
}
