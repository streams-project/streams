//! The choice itself, on made up pictures.

const RIGHT: &[u8] = include_bytes!("made/right.jpg");
const LEFT: &[u8] = include_bytes!("made/left.jpg");
const WHITE: &[u8] = include_bytes!("made/white.png");
const DARK: &[u8] = include_bytes!("made/dark.png");

#[test]
fn the_name_stands_on_the_calm_side() {
    let middle = |picture| {
        let place = server_cards::choose(&[picture], &[WHITE]).expect("a place");
        assert!(!place.white, "it is white as it is");
        place.at[0] + place.at[2] / 2
    };
    assert!(middle(RIGHT) < 500, "{}", middle(RIGHT));
    assert!(middle(LEFT) > 500, "{}", middle(LEFT));
}

/// The box sent is the one of the whole file, clear rim and all: an app draws the file and knows
/// nothing of its rim.
#[test]
fn the_box_keeps_the_shape_of_the_file() {
    let place = server_cards::choose(&[RIGHT], &[WHITE]).expect("a place");
    let [_, _, wide, high] = place.at.map(f64::from);
    let shape = wide * 16.0 / (high * 9.0);
    assert!((shape - 200.0 / 60.0).abs() < 0.05, "{shape}");
}

#[test]
fn a_dark_name_on_a_dark_picture_is_drawn_in_white() {
    let place = server_cards::choose(&[RIGHT], &[DARK]).expect("a place");
    assert!(place.white);
}

#[test]
fn a_file_that_cannot_be_read_is_passed_over_and_the_others_keep_their_numbers() {
    let broken: &[u8] = b"<html>busy</html>";
    let place = server_cards::choose(&[broken, RIGHT], &[broken, WHITE]).expect("a place");
    assert_eq!((place.picture, place.lettering), (1, 1));
    assert!(server_cards::choose(&[broken], &[WHITE]).is_none());
    assert!(server_cards::choose(&[RIGHT], &[broken]).is_none());
    assert!(server_cards::choose::<&[u8], &[u8]>(&[], &[]).is_none());
    // Cut short on the way.
    assert!(server_cards::choose(&[&RIGHT[..40]], &[WHITE]).is_none());
}
