//! CoreAudio's channel layouts read as speakers, from their words, and the layouts they make:
//! the labels a 5.1 receiver, a 7.1.4 one, a studio interface, and built-in speakers report.

use super::positions::{parse, speaker};
use crate::audio::layout::{Kind, Layout, Speaker};

/// A layout of channel descriptions with these labels.
fn described(labels: &[u32]) -> Vec<u32> {
    let mut words = vec![0, 0, labels.len() as u32];
    for &label in labels {
        words.extend([label, 0, 0, 0, 0]);
    }
    words
}

fn kind(words: &[u32]) -> Option<Kind> {
    parse(words).map(|positions| Layout::from_positions(&positions).kind)
}

#[test]
fn the_labels_are_the_speakers() {
    use Speaker::*;
    for (label, want) in [
        (1, Left),
        (2, Right),
        (3, Centre),
        (42, Centre),
        (4, Lfe),
        (37, Lfe),
        (5, SurroundLeft),
        (6, SurroundRight),
        (33, SurroundLeft),
        (34, SurroundRight),
        (10, SurroundLeft),
        (11, SurroundRight),
        (55, SurroundLeft),
        (56, SurroundRight),
        (63, SurroundLeft),
        (64, SurroundRight),
        (12, Top),
        (13, Top),
        (52, Top),
        (7, Other),
        (35, Other),
        (0, Unknown),
        (0xFFFF_FFFF, Unknown),
        (400, Unknown),
        ((1 << 16) | 3, Unknown),
    ] {
        assert_eq!(speaker(label), want, "label {label}");
    }
}

#[test]
fn described_layouts_make_their_kinds() {
    // Built-in speakers; a 2.1 system; 5.1 (L R C LFE Ls Rs); 5.1 in the film order
    // (L C R Ls Rs LFE); 7.1; 7.1.4; quad.
    assert_eq!(kind(&described(&[1, 2])), Some(Kind::Stereo));
    assert_eq!(kind(&described(&[1, 2, 4])), Some(Kind::TwoOne));
    assert_eq!(kind(&described(&[1, 2, 3, 4, 5, 6])), Some(Kind::FiveOne));
    let film = parse(&described(&[1, 3, 2, 5, 6, 4])).expect("a layout");
    let layout = Layout::from_positions(&film);
    assert_eq!(
        (layout.kind, layout.left, layout.right, layout.lfe),
        (Kind::FiveOne, 0, 2, Some(5))
    );
    assert_eq!(layout.surrounds, [Some([3, 4]), None]);
    // The rears' sides as the labels say, the right one first.
    let swapped =
        Layout::from_positions(&parse(&described(&[1, 2, 3, 4, 6, 5])).expect("a layout"));
    assert_eq!(swapped.surrounds, [Some([5, 4]), None]);
    // Two left surrounds and no right one are no layout of the table.
    assert_eq!(kind(&described(&[1, 2, 5, 5])), Some(Kind::Stereo));
    assert_eq!(
        kind(&described(&[1, 2, 3, 4, 5, 6, 33, 34])),
        Some(Kind::SevenOne)
    );
    assert_eq!(
        kind(&described(&[1, 2, 3, 4, 5, 6, 33, 34, 13, 15, 16, 18])),
        Some(Kind::SevenOne)
    );
    assert_eq!(kind(&described(&[1, 2, 5, 6])), Some(Kind::Quad));
    // A studio interface's discrete outputs: plain stereo.
    let discrete: Vec<u32> = (0..8).map(|n| (1 << 16) | n).collect();
    assert_eq!(kind(&described(&discrete)), Some(Kind::Stereo));
}

#[test]
fn a_bitmap_and_the_named_tags_mono_and_stereo_are_read() {
    // Left, right, centre, LFE, the two surrounds: bits 0 to 5.
    assert_eq!(kind(&[1 << 16, 0b11_1111, 0]), Some(Kind::FiveOne));
    assert_eq!(parse(&[(100 << 16) | 1, 0, 0]), Some(vec![Speaker::Centre]));
    assert_eq!(kind(&[(101 << 16) | 2, 0, 0]), Some(Kind::Stereo));
}

#[test]
fn what_cannot_be_read_says_nothing() {
    // Another named tag (5.1's MPEG A), too few words, descriptions cut short.
    assert_eq!(parse(&[(121 << 16) | 6, 0, 0]), None);
    assert_eq!(parse(&[0, 0]), None);
    assert_eq!(parse(&[0, 0, 2, 1, 0, 0, 0, 0]), None);
}
