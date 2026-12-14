//! Where distinct sheets meet in the 2D view of the tangent categories project (13MB, not in the
//! repository): at a few vertices and not at every point of every wire, and nowhere in a diagram
//! with one sheet. Run with `HOMOTOPY_TANGENT_FIXTURE=<path to the .hom>`; without it the tests
//! do nothing.

use homotopy_core::{
    complex::{make_complex, Simplex},
    projection::Depths,
    Diagram, Height, SliceIndex,
};
use homotopy_model::{history::Proof, proof::Action};

fn fixture() -> Option<Proof> {
    let path = std::env::var("HOMOTOPY_TANGENT_FIXTURE").ok()?;
    let bytes = std::fs::read(path).unwrap();
    let mut state = Proof::default();
    state.update(&Action::ImportProof(bytes.into())).unwrap();
    Some(state)
}

fn vertex(first: usize, second: usize) -> [SliceIndex; 2] {
    [
        SliceIndex::Interior(Height::Singular(first)),
        SliceIndex::Interior(Height::Singular(second)),
    ]
}

/// The positions where sheets meet, in order, and the number of wires that have echoes.
fn meetings(diagram: &Diagram) -> (Vec<[SliceIndex; 2]>, usize) {
    let depths = Depths::<2>::new(diagram).unwrap();
    let mut places: Vec<_> = depths.sheet_boundaries().iter().map(|b| b.to).collect();
    places.dedup();
    let echoes = make_complex::<2>(diagram)
        .into_iter()
        .filter(|(simplex, _)| match simplex {
            Simplex::Wire(wire) => depths.echo_sheet(*wire).is_some(),
            _ => false,
        })
        .count();
    (places, echoes)
}

/// The 5-dimensional diagram in the workspace has one vertex that is drawn as a dot, with sheets
/// meeting at it, and many points of wires at the heights where it and other things happen, where
/// the sheets beside a wire end on it (the wire at the left of the diagram) or pass through, and
/// where nothing is to be marked.
#[test]
fn the_workspace_has_a_meeting_at_its_one_dot_only() {
    let Some(state) = fixture() else {
        return;
    };
    let diagram = &state.workspace.as_ref().unwrap().diagram;
    assert_eq!(diagram.dimension(), 5);
    let (places, _) = meetings(diagram);
    assert_eq!(places, vec![vertex(0, 0)]);
    assert!(
        points_of_the_picture(diagram) > 10,
        "many points have nothing marked"
    );
}

/// The target of the definition of `T(Tp)₍₂₎ → (T²p)₍₂₎`: a diagram of a project like the one a
/// person has open, with a green, a black and a purple dot and two blue ones, each of which is a
/// vertex where sheets meet, and wires that pass at their heights (the long white one at the left)
/// where none do.
#[test]
fn a_composite_has_meetings_at_its_dots_and_nowhere_else() {
    let Some(state) = fixture() else {
        return;
    };
    let info = state
        .signature
        .iter()
        .find(|info| info.name.starts_with("$T{(Tp)}_{(2)}") && info.name.ends_with(" def"))
        .unwrap();
    let Diagram::DiagramN(definition) = &info.diagram else {
        panic!("a cell");
    };
    let target = definition.target();
    assert_eq!(target.dimension(), 5);
    let (places, _) = meetings(&target);
    let dots = [(0, 2), (1, 1), (2, 0), (5, 0), (6, 1)].map(|(a, b)| vertex(a, b));
    assert_eq!(places, dots.to_vec());
    assert!(points_of_the_picture(&target) > places.len() + 10);
}

/// How many points of the picture there are: positions with every coordinate a singular height.
fn points_of_the_picture(diagram: &Diagram) -> usize {
    make_complex::<2>(diagram)
        .into_iter()
        .filter_map(|(simplex, _)| match simplex {
            Simplex::Point([point]) => Some(point),
            _ => None,
        })
        .filter(|point| {
            point
                .iter()
                .all(|index| matches!(index, SliceIndex::Interior(Height::Singular(_))))
        })
        .count()
}

/// `p` and `ε` have one sheet (a cell of the third coordinate, with a line and a vertex in it),
/// so nothing is marked, and nor is a wire echoed.
#[test]
fn p_and_epsilon_have_no_meetings_and_no_echoes() {
    let Some(state) = fixture() else {
        return;
    };
    let mut seen = 0;
    for info in state.signature.iter() {
        if info.name != "$p$" && info.name != r"$\varepsilon$" {
            continue;
        }
        let (places, echoes) = meetings(&info.diagram);
        assert!(places.is_empty(), "{}: {places:?}", info.name);
        assert_eq!(echoes, 0, "{}", info.name);
        seen += 1;
    }
    assert_eq!(seen, 2);
}

/// A generator is one cell, which is at one point of the picture, so the sheets that meet are
/// at most there; and wires that are echoed are all at it.
#[test]
fn a_generator_has_meetings_at_its_vertex_at_most() {
    let Some(state) = fixture() else {
        return;
    };
    let mut with = 0;
    for info in state.signature.iter() {
        if info.diagram.dimension() < 2 {
            continue;
        }
        let (places, _) = meetings(&info.diagram);
        assert!(
            places.iter().all(|place| *place == vertex(0, 0)),
            "{}",
            info.name
        );
        with += usize::from(!places.is_empty());
    }
    assert!(with > 10, "{with} generators have a meeting");
}

/// A project with two surfaces in the 3D picture: `𝒟`, with the line `X` lying on it, and `𝒞`,
/// which begins at the line `U` and ends at `U⁻¹`; the 3-cell is the one vertex of the picture.
/// A surface, the lines on it and the lines it begins and ends at are one sheet, so two sheets
/// meet at the vertex and the stack there has two pages, not one for each line.
#[test]
fn a_surface_with_lines_on_and_along_it_is_one_sheet() {
    let bytes = std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/branch_point.hom"
    ))
    .unwrap();
    let mut state = Proof::default();
    state.update(&Action::ImportProof(bytes.into())).unwrap();
    let named = |name: &str| {
        state
            .signature
            .iter()
            .find(|info| info.name == name)
            .unwrap()
            .generator
    };
    let (d, c) = (named(r"$\mathcal{D}$"), named(r"$\mathcal{C}$"));
    let (x, u) = (
        named(r"$X : \mathcal{D}$"),
        named(r"$U : \star \Rightarrow\mathcal{C}$"),
    );
    let diagram = &state.workspace.as_ref().unwrap().diagram;
    assert_eq!(diagram.dimension(), 3);
    let depths = Depths::<2>::new(diagram).unwrap();

    // The sheets that each cell is in, over the whole picture.
    let mut of_cell: homotopy_common::hash::FastHashMap<_, std::collections::BTreeSet<_>> =
        Default::default();
    for (simplex, _) in make_complex::<2>(diagram) {
        let Simplex::Point([position]) = simplex else {
            continue;
        };
        for sheet in depths.sheets(position, &[]) {
            of_cell
                .entry(sheet.generator.generator)
                .or_default()
                .insert(sheet.id.unwrap());
        }
    }
    let one = |cell| {
        let ids = &of_cell[&cell];
        assert_eq!(ids.len(), 1, "{cell:?}: {ids:?}");
        *ids.iter().next().unwrap()
    };
    let surface_d = one(d);
    assert_eq!(one(x), surface_d, "X lies on D");
    let surface_c = one(c);
    assert_eq!(one(u), surface_c, "U and its inverse bound C");
    assert_ne!(surface_c, surface_d);
    assert_eq!(depths.sheet_count(), 2);

    // One meeting, at the vertex, of the two surfaces: C behind, D in front.
    let boundaries = depths.sheet_boundaries();
    assert_eq!(boundaries.len(), 1);
    assert_eq!(boundaries[0].to, vertex(0, 0));
    let pages: Vec<_> = boundaries[0]
        .pages
        .iter()
        .map(|page| (page.sheet, page.depth))
        .collect();
    assert_eq!(pages, vec![(surface_c, 1), (surface_d, 0)]);
}

/// The veil on the user's `branch_point.hom`: the region of the surface `C` behind `D` (two
/// heights, `D` at 0 and `C` at 1, bordered by the wires of `U` and its inverse, which are drawn on
/// `C`) is rear, and the regions where there is only `D` are not.
#[test]
fn the_region_of_the_surface_behind_is_veiled_and_the_regions_of_one_sheet_are_not() {
    let bytes = std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/branch_point.hom"
    ))
    .unwrap();
    let mut state = Proof::default();
    state.update(&Action::ImportProof(bytes.into())).unwrap();
    let diagram = &state.workspace.as_ref().unwrap().diagram;
    let depths = Depths::<2>::new(diagram).unwrap();
    let (mut rear, mut one_sheet, mut others) = (0, 0, 0);
    for (simplex, _) in make_complex::<2>(diagram) {
        let position = simplex[0];
        let n = depths.sheet_ids_at(position).len();
        if depths.node_depth(position).is_some() {
            assert!(!depths.rear_region(position), "{position:?}");
        } else if n >= 2 {
            // The region with two heights: C behind D.
            assert!(depths.rear_region(position), "{position:?}");
            rear += 1;
        } else {
            assert!(!depths.rear_region(position), "{position:?}");
            one_sheet += 1;
        }
        others += 1;
    }
    assert!(rear > 0, "{rear} rear regions");
    assert!(one_sheet > 0 && others > rear);
}

/// The user's `behind.hom`: in `Cell 8` the surface `𝒟` is nearest and the lines `U̇`, `U̇⁻¹` of `𝒞`
/// are drawn behind it, so they are faded and the line `Ẋ` on `𝒟` is not; in `γ` it is the other
/// way round (`𝒞` nearest, `Ẋ` behind it). The regions of two sheets between the `U̇` lines are
/// veiled in both.
#[test]
fn what_is_drawn_behind_a_nearer_sheet_is_faded() {
    let bytes = std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/behind.hom"
    ))
    .unwrap();
    let mut state = Proof::default();
    state.update(&Action::ImportProof(bytes.into())).unwrap();
    let diagram = |name: &str| {
        state
            .signature
            .iter()
            .find(|info| info.name == name)
            .unwrap()
            .diagram
            .clone()
    };
    let at = |row, column| {
        [
            SliceIndex::Interior(Height::Regular(row)),
            SliceIndex::Interior(column),
        ]
    };
    let (u, x, u_inverse) = (
        Height::Singular(0),
        Height::Singular(1),
        Height::Singular(2),
    );
    let between = [Height::Regular(1), Height::Regular(2)];

    let cell = diagram("Cell 8");
    let depths = Depths::<2>::new(&cell).unwrap();
    assert!(depths.faded(at(0, u)));
    assert!(depths.faded(at(0, u_inverse)));
    assert!(!depths.faded(at(0, x)));
    for region in between {
        assert!(depths.rear_region(at(0, region)));
    }

    let gamma = diagram("$\\gamma^{\\dot{U}}_{\\dot{X}}$");
    let depths = Depths::<2>::new(&gamma).unwrap();
    assert!(depths.faded(at(0, x)));
    assert!(!depths.faded(at(0, u)));
    assert!(!depths.faded(at(0, u_inverse)));
    for region in between {
        assert!(depths.rear_region(at(0, region)));
    }
}
