//! The 2-dimensional picture of a diagram along any two of its coordinates (see
//! [`Axes`]), not only the outermost two.
//!
//! The picture is made from the cubical mesh of all the coordinates up to the horizontal one
//! (every coordinate that a point of the picture depends on), the same laid out and projected as
//! the usual view of the first two. The coordinates that are not shown are *projected*:
//!
//! * those after the horizontal one are in the fibre of each point, and are projected as in the
//!   usual view (depth, with the fibre's greatest cell the colour of a region);
//! * those before it that are not shown (a coordinate outside the vertical one, or between the
//!   two) are *layers*: each point of the picture is there once for every singular height of
//!   them. The heights are the layers, ordered by the lexicographic order of their singular
//!   heights (the outermost first), the lowest nearest, as a lower height is nearer in the usual
//!   view. The surfaces of the nearest layer are drawn, and the wires and vertices of all
//!   of them, the farther ones first (and the stylesheet fades them by their layer).
//!
//! The orientation is fixed by the order of the dimensions: the coordinate of the higher
//! dimension is vertical.
//!
//! This is not the picture of a diagram with its coordinates interchanged, which for a cell that
//! is not invertible is not a diagram at all: it is the picture of the same cells, seen from
//! another direction.

use homotopy_common::hash::FastHashMap;
use homotopy_core::{
    common::{DimensionError, Height, SliceIndex},
    complex::{make_complex_with, Simplex},
    layout::Layout,
    projection::{Depths, Projection},
    Axes, Boundary, Diagram,
};

use super::{render::GraphicElement, shape::project_2d};

/// An element of a [`PairPicture`] with the layer it is in.
#[derive(Debug, Clone)]
pub struct PairElement {
    pub element: GraphicElement<2>,
    /// 0 for the nearest layer; wires and vertices of a farther layer have a higher number.
    pub layer: usize,
}

/// A diagram as the elements of its 2-dimensional picture, in the order they are to be drawn.
#[derive(Debug, Clone)]
pub struct PairPicture {
    pub axes: Axes,
    pub elements: Vec<PairElement>,
    /// The width and height of the picture in layout units.
    pub size: [f32; 2],
    /// How many layers there are (1 if no coordinate is projected but those of the fibre).
    pub layers: usize,
}

impl PairPicture {
    /// The picture of the diagram along `axes`, from the layout of its first `N` coordinates
    /// (`N` is [`Axes::explicit`], which is checked).
    pub fn new<const N: usize>(
        diagram: &Diagram,
        layout: &Layout<N>,
        axes: Axes,
    ) -> Result<Self, DimensionError> {
        if axes.explicit() != N || diagram.dimension() < N {
            return Err(DimensionError);
        }
        let permutation = axes.permutation::<N>();
        let layout = layout.permuted(&permutation);
        let complex = make_complex_with::<N>(diagram, &permutation);
        let depths = Depths::new_with(diagram, &permutation)?;
        let projection = Projection::new_with(diagram, &layout, &depths, &permutation)?;

        // Which layer each simplex is in: the singular heights of the projected coordinates
        // before the horizontal one, at its first corner.
        let layer_of = |simplex: &Simplex<N>| -> Vec<usize> {
            simplex[0][2..]
                .iter()
                .map(|index| match index {
                    SliceIndex::Interior(Height::Singular(h)) => *h,
                    _ => usize::MAX,
                })
                .collect()
        };
        let mut by_layer = FastHashMap::<Vec<usize>, Vec<(Simplex<N>, bool)>>::default();
        for (simplex, visible) in complex.into_iter().filter(|(_, visible)| *visible) {
            by_layer
                .entry(layer_of(&simplex))
                .or_default()
                .push((simplex, visible));
        }
        let mut layers: Vec<_> = by_layer.into_iter().collect();
        layers.sort_by(|a, b| a.0.cmp(&b.0));

        let mut surfaces = vec![];
        let mut others = vec![];
        for (rank, (_, complex)) in layers.iter().enumerate() {
            let placed =
                GraphicElement::build_placed(complex, &layout, &projection, &depths, |_| 0);
            for placed in placed {
                let element = erase(placed.element);
                let element = PairElement {
                    element,
                    layer: rank,
                };
                if matches!(element.element, GraphicElement::Surface(..)) {
                    surfaces.push(element);
                } else {
                    others.push(element);
                }
            }
        }
        // The surfaces of farther layers first, so that a nearer one covers them where there
        // is one, and then the wires and vertices of all the layers, the farther ones first
        // (stable: the order within a layer is as it is made): they show through.
        surfaces.sort_by_key(|e| std::cmp::Reverse(e.layer));
        others.sort_by_key(|e| std::cmp::Reverse(e.layer));
        let layer_count = layers.len().max(1);
        surfaces.extend(others);

        let [width, height] = project_2d(layout[&[Boundary::Target.into(); N]]);
        Ok(Self {
            axes,
            elements: surfaces,
            size: [width, height],
            layers: layer_count,
        })
    }
}

/// The same element for any `N` (the elements do not depend on it).
fn erase<const N: usize>(element: GraphicElement<N>) -> GraphicElement<2> {
    match element {
        GraphicElement::Surface(d, path) => GraphicElement::Surface(d, path),
        GraphicElement::Wire(d, depth, path, mask) => GraphicElement::Wire(d, depth, path, mask),
        GraphicElement::Point(d, point) => GraphicElement::Point(d, point),
    }
}

/// The picture along `axes`, for axes only known when the program runs: lays the diagram out
/// here (see [`PairPicture::new`] for when a layout is made elsewhere).
///
/// # Errors
///
/// If the diagram has too few dimensions, or the axes need more than 5 coordinates.
pub fn pair_picture(diagram: &Diagram, axes: Axes) -> Result<PairPicture, DimensionError> {
    macro_rules! with {
        ($n:literal) => {
            PairPicture::new::<$n>(diagram, &Layout::<$n>::new(diagram)?, axes)
        };
    }
    match axes.explicit() {
        2 => with!(2),
        3 => with!(3),
        4 => with!(4),
        5 => with!(5),
        _ => Err(DimensionError),
    }
}
