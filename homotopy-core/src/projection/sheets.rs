//! The identity of sheets, and where they meet.
//!
//! A *sheet* at a position of the projection of a diagram (see
//! [`Depths::sheets`](super::Depths::sheets)) is one singular height of what the position
//! carries, and there is a cell there. The rewrite along an edge of the scaffold, between the
//! fibres of two neighbouring positions, maps each height at the start to one at the end (its
//! singular image). A height that is carried *one to one* (by the shift, in no cone, or by a cone
//! with a single source height) is the same sheet continuing, whatever the cells at either end:
//! a surface, the lines and points that lie on it, and the lines where it begins or ends are
//! one sheet. A height that a cone with several source heights takes to one is not carried one to
//! one: the sources are different sheets that merge there (see below), and a cone with no source
//! heights is a sheet beginning. So a sheet is a class of (position, height) pairs that are joined
//! by a one to one edge, made with a union-find over the edges, and the number of a class is its
//! [`SheetId`].
//!
//! A line with a bead on it is one sheet, and so is a surface cut by a line along it; the lines
//! that meet at a 3-cell are different sheets, which are merged at the cell.
//!
//! # Where sheets meet
//!
//! A *meeting* (see [`SheetBoundary`]) is at a point of the picture (a position with every
//! coordinate singular, where the cells of the diagram are) and a height `z` there, and it is
//! where several *distinct* sheets of neighbouring positions become one. Let `M(p, z)` be the set
//! of distinct sheets that the cones with two or more source heights along the edges into `(p, z)`
//! take to `z`. It is a meeting when `M(p, z)` has two or more sheets, and no neighbour `q` with an
//! edge `q -> p` carries a height `h` one to one into `z` with `M(q, h)` containing `M(p, z)`: the
//! merge is new at the point, and not the continuation of a seam. A seam goes on through the point
//! only if such neighbours are on both sides of it along one coordinate; if it comes in from one
//! side only, it ends at the point (the vertex at the end of a line where two surfaces merge), and
//! the point is a meeting.
//!
//! What is not a meeting:
//!
//! - A point of a wire that a sheet passes through, which is any point of a wire at a height where
//!   something else happens. Its neighbours (the points beside it on the wire, and the regions
//!   either side) each carry their one height into `z`, so that there are four of them, and no
//!   two are heights of one fibre that are joined. Where the sheets beside the wire end on it
//!   (two heights of the region, one of the wire) the cone does join them, at every point of the
//!   wire, so `M` is the same sheets at the next point of the wire: the wire continuing, and
//!   nothing happens at the point.
//! - A diagram whose fibres have one height everywhere (`p` and `ε` of the tangent categories
//!   project in the 2D view: a cell of the third coordinate with a line and a vertex in it). There
//!   is one sheet; the line and the vertex are in it and not sheets of their own, and no cone
//!   joins different heights.
//!
//! Where a sheet *begins or ends* is not marked: what can be seen of it from the heights alone
//! is one neighbour that carries a height in, which is also what a line that stops at a vertex
//! of a single sheet looks like.
//!
//! The scaffold of [`Depths`](super::Depths) leaves out the regular slices of the later
//! coordinates (the edges from a regular height to a singular one of the next position). Such
//! an edge is a sparse identity followed by an edge of the last coordinate, which is kept, so
//! it has the same cones and nothing is lost (tested against the scaffold with every edge).
//!
//! # Which sheet is in front
//!
//! The projection draws, at each position, the front-most height ([`Depths::node_depth`]),
//! which can be a different sheet at the next position even though it is drawn as one wire. A
//! sheet is *foremost* when no other sheet hides it, as seen over the whole of the diagram: it
//! is the front-most at every position that it shares with another sheet, or at more of them
//! than it is hidden at. A sheet that is alone wherever it is is foremost; two sheets that
//! overlap on only a part of their length are one foremost and one behind along the whole of
//! theirs, and not one front where it happens to be alone and the other where they meet.

use homotopy_common::hash::{FastHashMap, FastHashSet};
use petgraph::{graph::NodeIndex, unionfind::UnionFind, visit::EdgeRef};

use super::{Coordinate, Depths};
use crate::{common::SliceIndex, rewrite::RewriteN, Diagram, Generator, Height, Rewrite};

/// A sheet of the diagram that a [`Depths`] is for: the same at every position that it passes
/// through (see the [module](self)). Only meaningful for the `Depths` that made it.
#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SheetId(pub u32);

impl SheetId {
    /// A short name for the sheet: `S1`, `S2`, ... (the ids start at 0, the names at 1).
    #[must_use]
    pub fn label(self) -> String {
        format!("S{}", self.0 + 1)
    }
}

/// One of the sheets that meet at a point: a page of the stack drawn there.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct Page {
    /// The sheet.
    pub sheet: SheetId,
    /// Its height in the fibre of the neighbour that carries it into the point (the nearest, if
    /// several neighbours or heights do). Smaller is nearer, as for [`Sheet::z`](super::Sheet::z).
    pub depth: usize,
}

/// A place where sheets meet, at a point of the picture.
///
/// It is a height whose neighbours carry two or more distinct sheets into it (see the
/// [module](self)). Several merge into one or, seen from the other side, one splits.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SheetBoundary<const N: usize> {
    /// The neighbour that carries sheets in (the first that does, if several): the sheets run
    /// along the edge from here to `to`.
    pub from: Coordinate<N>,
    /// The position that the sheets meet at.
    pub to: Coordinate<N>,
    /// The singular height at `to` that they meet at.
    pub z: usize,
    /// The sheet at `to` at that height.
    pub sheet: SheetId,
    /// How many distinct sheets are merged into it, over all the edges into `to`: at least 2.
    pub branches: usize,
    /// The sheets that are merged into it, one for each (so `branches` of them), from the
    /// farthest back to the nearest (by their depth, then by sheet): the order of a stack of pages
    /// from the bottom up, so that the last is the one in front.
    pub pages: Vec<Page>,
}

#[derive(Clone, Debug)]
pub(super) struct SheetData<const N: usize> {
    /// Where the heights of each node start in `ids`.
    offsets: Vec<usize>,
    sizes: Vec<usize>,
    /// The sheet of each (node, height).
    ids: Vec<SheetId>,
    /// How many distinct sheets the cones of the edges into each (node, height) merge into it, at
    /// a point of the picture: 0 if fewer than two.
    merged: Vec<usize>,
    /// Whether each sheet is foremost.
    foremost: Vec<bool>,
    /// The *piece* of each (node, height): the class of the older notion of identity, which joins
    /// a height along an edge only when the cell is the same at both ends (so a surface is cut
    /// at every line on or bounding it). Separate from the sheets: only the fading of wires and
    /// vertices uses it (see `Depths::on_back_piece`).
    pieces: Vec<u32>,
    /// Whether each piece is foremost (by the same rule as for sheets).
    piece_foremost: Vec<bool>,
    boundaries: Vec<SheetBoundary<N>>,
    /// For each node, the boundaries that are at it.
    boundaries_to: Vec<Vec<u32>>,
    /// For each sheet, the (node, height) pairs it is at, in the order of the nodes.
    places: Vec<Vec<(NodeIndex, usize)>>,
}

/// The dimension of the part of the picture that a position is of: the number of its coordinates
/// that are not singular (a wire has one, a point none, a region two; the ends of a coordinate
/// are of the regular heights next to them).
fn stratum_dimension<const N: usize>(position: &Coordinate<N>) -> usize {
    position
        .iter()
        .filter(|index| !matches!(index, SliceIndex::Interior(Height::Singular(_))))
        .count()
}

/// Calls `f` with each singular height of the source of the rewrite (of `size` heights), the
/// height of the target it goes to, and the number of source heights of the cone it is in (`None`
/// for a height that is carried by the shift, in no cone, which is one to one).
fn for_each_image(size: usize, rewrite: &RewriteN, mut f: impl FnMut(usize, usize, Option<usize>)) {
    // A height that is not in a cone goes to the height `shift` further on, where `shift` is
    // one less than the heights of the source for each cone before it.
    let (mut z, mut shift) = (0_usize, 0_isize);
    for cone in rewrite.cone_views() {
        while z < cone.source_start() {
            f(z, z.saturating_add_signed(shift), None);
            z += 1;
        }
        for covered in z..z + cone.source_len() {
            f(covered, cone.target(), Some(cone.source_len()));
        }
        z += cone.source_len();
        shift += 1 - cone.source_len() as isize;
    }
    while z < size {
        f(z, z.saturating_add_signed(shift), None);
        z += 1;
    }
}

/// Whether a height is carried one to one: by the shift, or by a cone with one source height.
const fn one_to_one(cone: Option<usize>) -> bool {
    matches!(cone, None | Some(1))
}

/// The edges of the scaffold that have a rewrite between fibres that have sheets.
fn edges<const N: usize>(
    depths: &Depths<N>,
) -> impl Iterator<Item = (NodeIndex, NodeIndex, &RewriteN)> {
    depths
        .graph
        .edge_references()
        .filter_map(|edge| match &edge.weight().rewrite {
            Rewrite::RewriteN(rewrite) => Some((edge.source(), edge.target(), rewrite)),
            Rewrite::Rewrite0(_) => None,
        })
}

fn ids_as_numbers(ids: &[SheetId]) -> Vec<u32> {
    ids.iter().map(|id| id.0).collect()
}

/// Whether each class (of `count`, numbered in `classes`, one for each (node, height)) is
/// foremost: it is never hidden by another height at a position that draws one of the heights,
/// or it is the drawn one at more of those positions than it is hidden at (see the module).
fn foremost_of<const N: usize>(
    depths: &Depths<N>,
    offsets: &[usize],
    sizes: &[usize],
    classes: &[u32],
    count: usize,
) -> Vec<bool> {
    let mut visible = vec![0_u32; count];
    let mut hidden = vec![0_u32; count];
    for n in depths.graph.node_indices() {
        let (start, size) = (offsets[n.index()], sizes[n.index()]);
        let Some(front) = depths.node_depths[n].filter(|&d| size >= 2 && d < size) else {
            continue;
        };
        for z in 0..size {
            let id = classes[start + z] as usize;
            if z == front {
                visible[id] += 1;
            } else {
                hidden[id] += 1;
            }
        }
    }
    visible
        .iter()
        .zip(&hidden)
        .map(|(&v, &h)| h == 0 || v > h)
        .collect()
}

impl<const N: usize> SheetData<N> {
    #[allow(clippy::cognitive_complexity)]
    pub(super) fn build(depths: &Depths<N>) -> Self {
        let graph = &depths.graph;

        let mut offsets = Vec::with_capacity(graph.node_count());
        let mut sizes = Vec::with_capacity(graph.node_count());
        let mut total = 0;
        for n in graph.node_indices() {
            let size = fibre_size(&graph[n].diagram);
            offsets.push(total);
            sizes.push(size);
            total += size;
        }

        // Every edge carries each height of its source to one of its target.
        let mut union = UnionFind::new(total);
        if total > 0 {
            for (from, to, rewrite) in edges(depths) {
                for_each_image(sizes[from.index()], rewrite, |z, image, cone| {
                    if image >= sizes[to.index()] || !one_to_one(cone) {
                        return;
                    }
                    // It is the same sheet when the height is carried one to one, whatever the
                    // cells at either end.
                    union.union(offsets[from.index()] + z, offsets[to.index()] + image);
                });
            }
        }

        // Number the classes in the order of their first height.
        let labels = union.into_labeling();
        let mut numbers = vec![u32::MAX; total];
        let mut count = 0;
        let ids: Vec<SheetId> = labels
            .iter()
            .map(|&class| {
                if numbers[class] == u32::MAX {
                    numbers[class] = count;
                    count += 1;
                }
                SheetId(numbers[class])
            })
            .collect();

        // Which sheets are foremost: see the module.
        let foremost = foremost_of(
            depths,
            &offsets,
            &sizes,
            &ids_as_numbers(&ids),
            count as usize,
        );

        // Pieces: joined along every edge where the height is carried (by a cone with several
        // sources too) and the cell is the same at both ends.
        let generators: Vec<Generator> = graph
            .node_indices()
            .flat_map(|n| match &graph[n].diagram {
                Diagram::DiagramN(d) => d
                    .singular_slices()
                    .map(|slice| slice.max_generator().generator)
                    .collect(),
                Diagram::Diagram0(_) => vec![],
            })
            .collect();
        let mut piece_union = UnionFind::new(total);
        if total > 0 {
            for (from, to, rewrite) in edges(depths) {
                for_each_image(sizes[from.index()], rewrite, |z, image, _| {
                    if image >= sizes[to.index()] {
                        return;
                    }
                    let (source, target) = (offsets[from.index()] + z, offsets[to.index()] + image);
                    if generators[source] == generators[target] {
                        piece_union.union(source, target);
                    }
                });
            }
        }
        let piece_labels = piece_union.into_labeling();
        let mut piece_numbers = vec![u32::MAX; total];
        let mut piece_count = 0_u32;
        let pieces: Vec<u32> = piece_labels
            .iter()
            .map(|&class| {
                if piece_numbers[class] == u32::MAX {
                    piece_numbers[class] = piece_count;
                    piece_count += 1;
                }
                piece_numbers[class]
            })
            .collect();
        let piece_foremost = foremost_of(depths, &offsets, &sizes, &pieces, piece_count as usize);

        let mut places = vec![vec![]; count as usize];
        for n in graph.node_indices() {
            for z in 0..sizes[n.index()] {
                places[ids[offsets[n.index()] + z].0 as usize].push((n, z));
            }
        }

        // The distinct sheets that the cones merging several heights of a neighbour take to each
        // (node, height), with the first neighbour to do so.
        let mut merging: FastHashMap<usize, (NodeIndex, Vec<Page>)> = FastHashMap::default();
        for (from, to, rewrite) in edges(depths) {
            for cone in rewrite.cone_views() {
                if cone.source_len() < 2 || cone.target() >= sizes[to.index()] {
                    continue;
                }
                let (_, sheets) = merging
                    .entry(offsets[to.index()] + cone.target())
                    .or_insert_with(|| (from, vec![]));
                let start = offsets[from.index()] + cone.source_start();
                sheets.extend((0..cone.source_len()).map(|i| Page {
                    sheet: ids[start + i],
                    depth: cone.source_start() + i,
                }));
            }
        }
        // The same sheet at two heights (a fold) is not several sheets: its nearest height is its
        // depth.
        for (_, sheets) in merging.values_mut() {
            sheets.sort_unstable_by_key(|page| (page.sheet, page.depth));
            sheets.dedup_by_key(|page| page.sheet);
        }
        // A merge is a continuation of a seam when neighbours carry a height one to one into it
        // that merges all the same sheets. The seam goes on through the point only if it comes in from both sides along one coordinate:
        // if it comes in from one side only, it ends at the point (a vertex at the end of a line
        // where sheets merge), and the sheets are there, at the point, as much as anywhere.
        let mut incoming: FastHashMap<(usize, usize), FastHashSet<usize>> = FastHashMap::default();
        for (from, to, rewrite) in edges(depths) {
            if stratum_dimension(&graph[to].key) != 0 {
                continue;
            }
            for_each_image(sizes[from.index()], rewrite, |z, image, cone| {
                if image >= sizes[to.index()] || !one_to_one(cone) {
                    return;
                }
                let (source, target) = (offsets[from.index()] + z, offsets[to.index()] + image);
                let (Some((_, theirs)), Some((_, ours))) =
                    (merging.get(&source), merging.get(&target))
                else {
                    return;
                };
                if ours
                    .iter()
                    .all(|page| theirs.iter().any(|p| p.sheet == page.sheet))
                {
                    let differing: Vec<usize> = (0..N)
                        .filter(|&i| graph[from].key[i] != graph[to].key[i])
                        .collect();
                    if let [coordinate] = differing[..] {
                        incoming
                            .entry((target, coordinate))
                            .or_default()
                            .insert(from.index());
                    }
                }
            });
        }
        let continued: FastHashSet<usize> = incoming
            .into_iter()
            .filter(|(_, sides)| sides.len() >= 2)
            .map(|((target, _), _)| target)
            .collect();
        let mut merged = vec![0_usize; total];
        let mut boundaries = vec![];
        let mut boundaries_to = vec![vec![]; graph.node_count()];
        for n in graph.node_indices() {
            if stratum_dimension(&graph[n].key) != 0 {
                continue;
            }
            for z in 0..sizes[n.index()] {
                let at = offsets[n.index()] + z;
                let Some((from, sheets)) = merging.get_mut(&at) else {
                    continue;
                };
                if sheets.len() < 2 || continued.contains(&at) {
                    continue;
                }
                sheets.sort_unstable_by_key(|page| (std::cmp::Reverse(page.depth), page.sheet));
                merged[at] = sheets.len();
                boundaries_to[n.index()].push(boundaries.len() as u32);
                boundaries.push(SheetBoundary {
                    from: graph[*from].key,
                    to: graph[n].key,
                    z,
                    sheet: ids[at],
                    branches: sheets.len(),
                    pages: std::mem::take(sheets),
                });
            }
        }

        Self {
            offsets,
            sizes,
            ids,
            merged,
            foremost,
            pieces,
            piece_foremost,
            boundaries,
            boundaries_to,
            places,
        }
    }

    pub(super) fn places(&self, id: SheetId) -> &[(NodeIndex, usize)] {
        self.places.get(id.0 as usize).map_or(&[], Vec::as_slice)
    }

    /// The sheets at a node, by height.
    pub(super) fn ids_at(&self, node: NodeIndex) -> &[SheetId] {
        let start = self.offsets[node.index()];
        &self.ids[start..start + self.sizes[node.index()]]
    }

    pub(super) fn id(&self, node: NodeIndex, z: usize) -> Option<SheetId> {
        (z < self.sizes[node.index()]).then(|| self.ids[self.offsets[node.index()] + z])
    }

    pub(super) fn merged(&self, node: NodeIndex, z: usize) -> usize {
        if z < self.sizes[node.index()] {
            self.merged[self.offsets[node.index()] + z]
        } else {
            0
        }
    }

    pub(super) const fn count(&self) -> usize {
        self.foremost.len()
    }

    /// Whether the piece of the height `z` at `node` is foremost (`true` if there is no such height).
    pub(super) fn piece_foremost(&self, node: NodeIndex, z: usize) -> bool {
        if z >= self.sizes[node.index()] {
            return true;
        }
        let piece = self.pieces[self.offsets[node.index()] + z] as usize;
        self.piece_foremost.get(piece).copied().unwrap_or(true)
    }

    pub(super) fn foremost(&self, id: SheetId) -> bool {
        self.foremost.get(id.0 as usize).copied().unwrap_or(false)
    }

    pub(super) fn boundaries(&self) -> &[SheetBoundary<N>] {
        &self.boundaries
    }

    pub(super) fn boundaries_to(&self, node: NodeIndex) -> impl Iterator<Item = &SheetBoundary<N>> {
        self.boundaries_to[node.index()]
            .iter()
            .map(|&i| &self.boundaries[i as usize])
    }
}

/// The number of singular heights of a fibre: its sheets.
fn fibre_size(fibre: &Diagram) -> usize {
    match fibre {
        Diagram::Diagram0(_) => 0,
        Diagram::DiagramN(d) => d.size(),
    }
}

/// How surfaces are shaded by the sheets behind them: the thickness of each, in a few steps from
/// the thinnest surface drawn.
///
/// A surface of the picture is a triangle of the simplicial complex, and it belongs to the
/// position that is its first corner ([`Depths::surface_position`]): a region, where the cells of
/// the projection are in the two coordinates of the view, with its own fibre and so its own
/// number of sheets. That number is the thickness of the triangle (not the fewest of its three
/// corners, which are mostly on the wires and vertices around the region, and those have fewer
/// sheets than the region next to them where sheets end on the wire). It is the same position
/// that hovering over the triangle lists the sheets of, so that a surface shaded for `k` is one
/// that the hover says has `k` sheets.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct Shading {
    min: usize,
    max: usize,
    levels: usize,
}

impl Shading {
    /// The shading of these surfaces (the visible triangles of a diagram), in `levels` steps.
    ///
    /// # Panics
    ///
    /// If `levels` is 0.
    pub fn new<const N: usize>(
        depths: &Depths<N>,
        surfaces: impl IntoIterator<Item = [Coordinate<N>; 3]>,
        levels: usize,
    ) -> Self {
        assert!(levels > 0, "there is at least one step");
        let (min, max) = surfaces
            .into_iter()
            .map(|corners| depths.surface_thickness(&corners))
            .fold(None, |range: Option<(usize, usize)>, count| {
                Some(range.map_or((count, count), |(lo, hi)| (lo.min(count), hi.max(count))))
            })
            .unwrap_or_default();
        Self { min, max, levels }
    }

    /// Whether every surface is as thin as every other, so that none is shaded.
    #[must_use]
    pub const fn is_flat(&self) -> bool {
        self.max <= self.min
    }

    /// The step of the surface with these corners, from 0 (as thin as the thinnest) up.
    #[must_use]
    pub fn step<const N: usize>(&self, depths: &Depths<N>, corners: &[Coordinate<N>; 3]) -> usize {
        if self.is_flat() {
            0
        } else {
            thickness_step(
                depths.surface_thickness(corners),
                self.min,
                self.max,
                self.levels,
            )
        }
    }
}

/// How thick one surface is, in a few steps.
///
/// `count` sheets pass through it, and the thinnest and thickest surfaces of the diagram have
/// `min` and `max`. The step is from 0 (as few as the
/// thinnest, which is not shaded) to `levels - 1` (as many as the thickest). With a range that
/// fits in the steps they are the differences from the minimum; with a wider range that
/// difference is scaled to fit and rounded, so that the thickest is the last step and anything
/// above the minimum is at least the first.
///
/// # Panics
///
/// If `levels` is 0.
#[must_use]
pub fn thickness_step(count: usize, min: usize, max: usize, levels: usize) -> usize {
    assert!(levels > 0, "there is at least one step");
    let top = levels - 1;
    let above = count.saturating_sub(min);
    let range = max.saturating_sub(min);
    if above == 0 || top == 0 {
        0
    } else if range <= top {
        above
    } else {
        ((above * top + range / 2) / range).clamp(1, top)
    }
}

/// [`thickness_step`] of each of `counts`, with the thinnest and thickest of them for `min` and
/// `max`.
///
/// # Panics
///
/// If `levels` is 0.
#[must_use]
pub fn thickness_steps(counts: &[usize], levels: usize) -> Vec<usize> {
    let (Some(&min), Some(&max)) = (counts.iter().min(), counts.iter().max()) else {
        assert!(levels > 0, "there is at least one step");
        return vec![];
    };
    counts
        .iter()
        .map(|&count| thickness_step(count, min, max, levels))
        .collect()
}
