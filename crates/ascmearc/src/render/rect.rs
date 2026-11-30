//! A rectangle on the screen, in framebuffer pixels: a layer's clip, a glyph's ink.

use glam::Vec2;

/// A rectangle by its two corners, `min` the top left. The default is empty, at the origin.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct Rect {
    pub min: Vec2,
    pub max: Vec2,
}

impl Rect {
    /// The rectangle with two opposite corners at `a` and `b`, whichever is which.
    pub fn from_corners(a: Vec2, b: Vec2) -> Self {
        Self {
            min: a.min(b),
            max: a.max(b),
        }
    }

    pub fn center(&self) -> Vec2 {
        (self.min + self.max) * 0.5
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn corners_are_sorted() {
        let rect = Rect::from_corners(Vec2::new(8.0, 2.0), Vec2::new(4.0, 6.0));
        assert_eq!(
            (rect.min, rect.max),
            (Vec2::new(4.0, 2.0), Vec2::new(8.0, 6.0))
        );
        assert_eq!(rect.center(), Vec2::new(6.0, 4.0));
        assert_eq!(Rect::default().center(), Vec2::ZERO);
    }
}
