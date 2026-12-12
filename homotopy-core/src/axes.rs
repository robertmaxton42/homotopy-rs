//! Which two coordinates of a diagram the 2-dimensional view shows.
//!
//! The coordinates of a diagram of dimension `n` are numbered `0..n` from the outermost zigzag
//! (the highest dimension, `n`) inwards: coordinate `k` is the dimension `n - k`. The usual view
//! shows coordinates 0 (vertical) and 1 (horizontal) and projects the others. [`Axes`] says that
//! two others are shown: the lower numbered (the higher dimension) is always vertical and the
//! higher numbered horizontal, whatever the order in which they were chosen, so that the
//! orientation of the picture is fixed by the ordering of the dimensions.

use serde::{Deserialize, Serialize};

/// The pair of coordinates that are shown, `vertical < horizontal`.
#[derive(Copy, Clone, Debug, Eq, PartialEq, Hash, Serialize, Deserialize)]
pub struct Axes {
    /// The coordinate drawn along the vertical axis (the one with the higher dimension).
    pub vertical: usize,
    /// The coordinate drawn along the horizontal axis.
    pub horizontal: usize,
}

impl Axes {
    /// The coordinates the usual view shows: the outermost two.
    pub const DEFAULT: Self = Self {
        vertical: 0,
        horizontal: 1,
    };

    /// The axes for two different coordinates, in either order.
    #[must_use]
    pub const fn new(a: usize, b: usize) -> Option<Self> {
        if a == b {
            None
        } else if a < b {
            Some(Self {
                vertical: a,
                horizontal: b,
            })
        } else {
            Some(Self {
                vertical: b,
                horizontal: a,
            })
        }
    }

    #[must_use]
    pub const fn is_default(self) -> bool {
        self.vertical == 0 && self.horizontal == 1
    }

    /// How many coordinates have to be exploded (laid out) to draw them: those up to and
    /// including the horizontal one, as the heights of a coordinate depend on the coordinates
    /// outside it.
    #[must_use]
    pub const fn explicit(self) -> usize {
        self.horizontal + 1
    }

    /// The most coordinates that are exploded to draw a pair (the mesh grows with each).
    pub const MAX_EXPLICIT: usize = 5;

    /// Whether the coordinates are in a diagram of the dimension and can be drawn.
    #[must_use]
    pub const fn fits(self, dimension: usize) -> bool {
        self.horizontal < dimension && self.explicit() <= Self::MAX_EXPLICIT
    }

    /// Where the coordinate (the level of explosion) `level` is in the key of a point of the
    /// view: the vertical coordinate first, the horizontal second, and the others, which are
    /// projected, after them in their own order. The identity for the default axes.
    ///
    /// # Panics
    ///
    /// If `N` is not [`explicit`](Self::explicit).
    #[must_use]
    pub fn permutation<const N: usize>(self) -> [usize; N] {
        assert_eq!(N, self.explicit(), "the axes need exactly N coordinates");
        let mut permutation = [0; N];
        let mut next = 2;
        for (level, slot) in permutation.iter_mut().enumerate() {
            *slot = if level == self.vertical {
                0
            } else if level == self.horizontal {
                1
            } else {
                next += 1;
                next - 1
            };
        }
        permutation
    }
}

/// The identity permutation: the coordinates in the order they are exploded in.
#[must_use]
pub fn identity<const N: usize>() -> [usize; N] {
    std::array::from_fn(|level| level)
}

/// Where the coordinates are in the key after the permutation, as seen from the view: the
/// inverse of the permutation.
#[must_use]
pub fn inverse<const N: usize>(permutation: &[usize; N]) -> [usize; N] {
    let mut inverse = [0; N];
    for (level, &position) in permutation.iter().enumerate() {
        inverse[position] = level;
    }
    inverse
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_axes_are_the_identity() {
        assert_eq!(Axes::DEFAULT.permutation::<2>(), identity::<2>());
        assert!(Axes::DEFAULT.is_default());
    }

    #[test]
    fn the_lower_coordinate_is_always_vertical() {
        assert_eq!(Axes::new(3, 1), Axes::new(1, 3));
        assert_eq!(Axes::new(3, 1).unwrap().vertical, 1);
        assert_eq!(Axes::new(2, 2), None);
    }

    #[test]
    fn the_others_follow_the_two_that_are_shown() {
        let axes = Axes::new(1, 3).unwrap();
        // levels 0, 1, 2, 3 go to the positions 2, 0, 3, 1
        assert_eq!(axes.permutation::<4>(), [2, 0, 3, 1]);
        assert_eq!(inverse(&axes.permutation::<4>()), [1, 3, 0, 2]);
    }
}
