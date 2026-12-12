//! Turning the cut through the diagram: which two coordinates the 2D view shows, and how the
//! wheel steps through the pairs.
//!
//! The usual view shows the outermost two coordinates (the highest dimensions, `n` and `n - 1`)
//! and projects the others. A [`Rotation`] shows another pair (see [`Axes`]). One of the two is
//! *pinned* and the wheel (with Ctrl held, over the diagram) moves the other: it steps through
//! every other coordinate, and past the last it comes round to the first, passing the highest
//! dimension, the pin not changing while the key is held. When the key is let go
//! ([`Rotation::released`]) the coordinate that was scrolled to becomes the pinned one, so the next
//! turn of the wheel moves what was pinned, and every pair can be reached by alternating.
//!
//! This is a part of the view (as the number of dimensions shown is), not of the project: it is
//! not a step of the history and does not change what undo does.

use homotopy_core::{Axes, Direction};

/// The pair of coordinates shown and which of them is pinned.
#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub struct Rotation {
    pub axes: Axes,
    /// The coordinate that the wheel does not move: one of the two of `axes`.
    pub pinned: usize,
}

impl Default for Rotation {
    fn default() -> Self {
        Self::HOME
    }
}

impl Rotation {
    /// The usual view: the outermost two coordinates, the outermost pinned.
    pub const HOME: Self = Self {
        axes: Axes::DEFAULT,
        pinned: 0,
    };

    /// The two coordinates, with the one that is pinned and the one that is not.
    #[must_use]
    pub const fn new(pinned: usize, scrolled: usize) -> Option<Self> {
        match Axes::new(pinned, scrolled) {
            Some(axes) => Some(Self { axes, pinned }),
            None => None,
        }
    }

    /// The shown coordinate that the wheel moves.
    #[must_use]
    pub const fn scrolled(self) -> usize {
        if self.axes.vertical == self.pinned {
            self.axes.horizontal
        } else {
            self.axes.vertical
        }
    }

    /// Whether the coordinates are there in a diagram of `dimension` and the pin is one of them.
    #[must_use]
    pub const fn fits(self, dimension: usize) -> bool {
        self.axes.fits(dimension)
            && (self.pinned == self.axes.vertical || self.pinned == self.axes.horizontal)
    }

    /// The rotation after one step of the wheel: the scrolled coordinate goes to the next of the
    /// coordinates other than the pinned one (the one before it, for `Backward`), round the end.
    /// Unchanged if there is nothing to step through (fewer than three coordinates).
    #[must_use]
    pub fn step(self, dimension: usize, direction: Direction) -> Self {
        let others: Vec<usize> = (0..dimension).filter(|&k| k != self.pinned).collect();
        let Some(at) = others.iter().position(|&k| k == self.scrolled()) else {
            return self;
        };
        if others.len() < 2 {
            return self;
        }
        let next = match direction {
            Direction::Forward => (at + 1) % others.len(),
            Direction::Backward => (at + others.len() - 1) % others.len(),
        };
        Self::new(self.pinned, others[next]).unwrap_or(self)
    }

    /// The rotation once the key is let go: the coordinate that was scrolled to is pinned.
    #[must_use]
    pub const fn released(self) -> Self {
        Self {
            axes: self.axes,
            pinned: self.scrolled(),
        }
    }

    /// The rotation to keep: `None` for the usual view, which is the one that has nothing to say.
    #[must_use]
    pub fn kept(self) -> Option<Self> {
        (self != Self::HOME).then_some(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scrolling_goes_through_every_other_coordinate_and_round() {
        // The pin is the highest dimension (coordinate 0) in a 4-diagram.
        let mut rotation = Rotation::HOME;
        let mut seen = vec![rotation.axes];
        for _ in 0..3 {
            rotation = rotation.step(4, Direction::Forward);
            seen.push(rotation.axes);
        }
        assert_eq!(
            seen,
            [
                Axes::new(0, 1).unwrap(),
                Axes::new(0, 2).unwrap(),
                Axes::new(0, 3).unwrap(),
                Axes::new(0, 1).unwrap(),
            ]
        );
        assert_eq!(rotation.pinned, 0, "the pin did not move");
        assert_eq!(
            rotation.step(4, Direction::Backward).axes,
            Axes::new(0, 3).unwrap()
        );
    }

    #[test]
    fn it_comes_round_past_the_highest_dimension_when_that_is_not_pinned() {
        // Coordinate 2 pinned, scrolling the other: 3, then round to 0, 1.
        let mut rotation = Rotation::new(2, 3).unwrap();
        let mut seen = vec![];
        for _ in 0..3 {
            rotation = rotation.step(4, Direction::Forward);
            seen.push(rotation.scrolled());
        }
        assert_eq!(seen, [0, 1, 3]);
        assert_eq!(rotation.pinned, 2);
    }

    #[test]
    fn letting_go_pins_what_was_scrolled_to_so_that_every_pair_is_reachable() {
        let n = 4;
        let mut reached = std::collections::BTreeSet::new();
        let mut pairs = std::collections::BTreeSet::new();
        let mut frontier = vec![Rotation::HOME];
        // Alternating scrolling and letting go reaches every pair.
        while let Some(rotation) = frontier.pop() {
            let pair = (rotation.axes.vertical, rotation.axes.horizontal);
            if !reached.insert((pair, rotation.pinned)) {
                continue;
            }
            pairs.insert(pair);
            let scrolled = rotation.step(n, Direction::Forward);
            frontier.push(scrolled.released());
            frontier.push(scrolled);
        }
        assert_eq!(pairs.len(), n * (n - 1) / 2);
        // From the usual view the wheel goes to coordinate 2, which letting go pins.
        let released = Rotation::HOME.step(4, Direction::Forward).released();
        assert_eq!(released.pinned, 2);
        assert_eq!(released.scrolled(), 0);
        assert_eq!(released.axes, Axes::new(0, 2).unwrap());
    }

    #[test]
    fn two_dimensions_have_nothing_to_turn() {
        assert_eq!(Rotation::HOME.step(2, Direction::Forward), Rotation::HOME);
    }
}
