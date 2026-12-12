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
    common::{DimensionError, Generator, Height, Orientation, SliceIndex},
    complex::{make_complex_with, Simplex},
    diagram::Diagram0,
    layout::Layout,
    projection::{Depths, Projection},
    Axes, Boundary, Diagram,
};
use lyon_path::{Event, Path};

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

// A picture as bytes, so that it can be made in the layout worker and read on the page: it is
// plain data (paths of lines and curves, and which cell each element is of).

const SURFACE: u8 = 0;
const WIRE: u8 = 1;
const POINT: u8 = 2;

const BEGIN: u8 = 0;
const LINE: u8 = 1;
const QUADRATIC: u8 = 2;
const CUBIC: u8 = 3;
const END_OPEN: u8 = 4;
const END_CLOSED: u8 = 5;

struct Out(Vec<u8>);

impl Out {
    fn u8(&mut self, value: u8) {
        self.0.push(value);
    }

    fn u32(&mut self, value: usize) {
        self.0
            .extend_from_slice(&u32::try_from(value).unwrap_or(u32::MAX).to_le_bytes());
    }

    fn f32(&mut self, value: f32) {
        self.0.extend_from_slice(&value.to_le_bytes());
    }

    fn point(&mut self, point: lyon_path::math::Point) {
        self.f32(point.x);
        self.f32(point.y);
    }

    fn generator(&mut self, diagram: Diagram0) {
        self.u32(diagram.generator.dimension);
        self.u32(diagram.generator.id);
        self.u8(match diagram.orientation {
            Orientation::Negative => 0,
            Orientation::Zero => 1,
            Orientation::Positive => 2,
        });
    }

    fn path(&mut self, path: &Path) {
        self.u32(path.iter().count());
        for event in path {
            match event {
                Event::Begin { at } => {
                    self.u8(BEGIN);
                    self.point(at);
                }
                Event::Line { to, .. } => {
                    self.u8(LINE);
                    self.point(to);
                }
                Event::Quadratic { ctrl, to, .. } => {
                    self.u8(QUADRATIC);
                    self.point(ctrl);
                    self.point(to);
                }
                Event::Cubic {
                    ctrl1, ctrl2, to, ..
                } => {
                    self.u8(CUBIC);
                    self.point(ctrl1);
                    self.point(ctrl2);
                    self.point(to);
                }
                Event::End { close, .. } => self.u8(if close { END_CLOSED } else { END_OPEN }),
            }
        }
    }
}

struct In<'a>(&'a [u8]);

impl In<'_> {
    fn take<const K: usize>(&mut self) -> Option<[u8; K]> {
        let (head, rest) = self.0.split_first_chunk::<K>()?;
        self.0 = rest;
        Some(*head)
    }

    fn u8(&mut self) -> Option<u8> {
        self.take::<1>().map(|[byte]| byte)
    }

    fn u32(&mut self) -> Option<usize> {
        self.take().map(|bytes| u32::from_le_bytes(bytes) as usize)
    }

    /// A count that there are bytes enough for, at least `size` for each.
    fn count(&mut self, size: usize) -> Option<usize> {
        let count = self.u32()?;
        (count.checked_mul(size)? <= self.0.len()).then_some(count)
    }

    fn f32(&mut self) -> Option<f32> {
        self.take().map(f32::from_le_bytes)
    }

    fn point(&mut self) -> Option<lyon_path::math::Point> {
        Some(lyon_path::math::point(self.f32()?, self.f32()?))
    }

    fn generator(&mut self) -> Option<Diagram0> {
        let dimension = self.u32()?;
        let id = self.u32()?;
        let orientation = match self.u8()? {
            0 => Orientation::Negative,
            1 => Orientation::Zero,
            2 => Orientation::Positive,
            _ => return None,
        };
        Some(Diagram0 {
            generator: Generator { id, dimension },
            orientation,
        })
    }

    fn path(&mut self) -> Option<Path> {
        let events = self.count(1)?;
        let mut builder = Path::builder();
        let mut open = false;
        for _ in 0..events {
            match self.u8()? {
                BEGIN if !open => {
                    builder.begin(self.point()?);
                    open = true;
                }
                LINE if open => {
                    builder.line_to(self.point()?);
                }
                QUADRATIC if open => {
                    builder.quadratic_bezier_to(self.point()?, self.point()?);
                }
                CUBIC if open => {
                    builder.cubic_bezier_to(self.point()?, self.point()?, self.point()?);
                }
                end @ (END_OPEN | END_CLOSED) if open => {
                    builder.end(end == END_CLOSED);
                    open = false;
                }
                _ => return None,
            }
        }
        (!open).then(|| builder.build())
    }
}

impl PairPicture {
    /// The picture as bytes, to be read with [`from_bytes`](Self::from_bytes).
    #[must_use]
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = Out(Vec::new());
        out.u32(self.axes.vertical);
        out.u32(self.axes.horizontal);
        out.f32(self.size[0]);
        out.f32(self.size[1]);
        out.u32(self.layers);
        out.u32(self.elements.len());
        for PairElement { element, layer } in &self.elements {
            out.u32(*layer);
            match element {
                GraphicElement::Surface(d, path) => {
                    out.u8(SURFACE);
                    out.generator(*d);
                    out.path(path);
                }
                GraphicElement::Wire(d, depth, path, mask) => {
                    out.u8(WIRE);
                    out.generator(*d);
                    out.u32(*depth);
                    out.path(path);
                    out.u32(mask.len());
                    for path in mask {
                        out.path(path);
                    }
                }
                GraphicElement::Point(d, point) => {
                    out.u8(POINT);
                    out.generator(*d);
                    out.point(*point);
                }
            }
        }
        out.0
    }

    /// A picture from its bytes, if they are well formed.
    #[must_use]
    pub fn from_bytes(bytes: &[u8]) -> Option<Self> {
        let mut input = In(bytes);
        let axes = Axes::new(input.u32()?, input.u32()?)?;
        let size = [input.f32()?, input.f32()?];
        let layers = input.u32()?;
        let count = input.count(1)?;
        let mut elements = Vec::with_capacity(count);
        for _ in 0..count {
            let layer = input.u32()?;
            let element = match input.u8()? {
                SURFACE => {
                    let d = input.generator()?;
                    GraphicElement::Surface(d, input.path()?)
                }
                WIRE => {
                    let d = input.generator()?;
                    let depth = input.u32()?;
                    let path = input.path()?;
                    let masks = input.count(1)?;
                    let mask = (0..masks)
                        .map(|_| input.path())
                        .collect::<Option<Vec<_>>>()?;
                    GraphicElement::Wire(d, depth, path, mask)
                }
                POINT => {
                    let d = input.generator()?;
                    GraphicElement::Point(d, input.point()?)
                }
                _ => return None,
            };
            elements.push(PairElement { element, layer });
        }
        input.0.is_empty().then_some(Self {
            axes,
            elements,
            size,
            layers,
        })
    }
}
