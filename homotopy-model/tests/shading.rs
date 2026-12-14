//! Shading surfaces by the sheets behind them agrees with the hover: a region that the hover
//! says has `k` sheets is shaded for `k`, and what is drawn is made of the surfaces of one step
//! each.

use std::collections::{BTreeSet, HashSet};

use homotopy_core::{
    complex::{make_complex, Simplex},
    layout::Layout,
    projection::{thickness_step, Depths, Projection, Shading},
    Diagram, Height, SliceIndex,
};
use homotopy_graphics::svg::render::GraphicElement;
use homotopy_model::{history::Proof, proof::Action, sheets::Stack};

const STEPS: usize = 4;

/// Checks the shading of the 2D view of a diagram against the sheets that the hover lists (the
/// `Stack` at the first corner of each surface, which is what hovering over it reads), and that
/// the elements drawn are the surfaces of one generator and step each.
fn check(name: &str, diagram: &Diagram, layout: &Layout<2>) -> usize {
    let depths = Depths::<2>::new(diagram).unwrap();
    let projection = Projection::new(diagram, layout, &depths).unwrap();
    let complex = make_complex::<2>(diagram);
    let surfaces: Vec<_> = complex
        .iter()
        .filter_map(|(simplex, visible)| match simplex {
            Simplex::Surface(corners) if *visible => Some(*corners),
            _ => None,
        })
        .collect();
    let shading = Shading::new(&depths, surfaces.iter().copied(), STEPS);
    // What the hover lists, from the stack that it makes for the surface under the pointer.
    let listed: Vec<usize> = surfaces
        .iter()
        .map(|corners| {
            Stack::new(&depths, &[corners[0]], None).map_or(0, |stack| stack.entries.len())
        })
        .collect();
    let (min, max) = (
        listed.iter().copied().min().unwrap_or(0),
        listed.iter().copied().max().unwrap_or(0),
    );
    // (The shading used to read the fewest of the three corners.)
    let misread = surfaces
        .iter()
        .zip(&listed)
        .filter(|(corners, &count)| {
            corners
                .iter()
                .map(|corner| depths.thickness(*corner))
                .min()
                .unwrap_or(0)
                != count
        })
        .count();
    let mut steps = BTreeSet::new();
    let mut expected = HashSet::new();
    for (corners, &count) in surfaces.iter().zip(&listed) {
        let step = shading.step(&depths, corners);
        assert_eq!(
            step,
            thickness_step(count, min, max, STEPS),
            "{name}: {corners:?}"
        );
        steps.insert((count, step));
        expected.insert((projection.generator(corners[0]), step));
    }
    // The elements: one per generator and step.
    let elements =
        GraphicElement::build_shaded(&complex, layout, &projection, &depths, |corners| {
            shading.step(&depths, corners)
        });
    let drawn: HashSet<_> = elements
        .iter()
        .filter_map(|(element, step)| match element {
            GraphicElement::Surface(generator, _) => Some((*generator, *step)),
            _ => None,
        })
        .collect();
    assert_eq!(drawn, expected, "{name}");
    eprintln!(
        "{name}: {} surfaces ({misread} that the corners misread), hover counts {min}..={max}, \
         (sheets, step) {steps:?}",
        surfaces.len()
    );

    // The veil: the surfaces of rear regions are one path, if there are any; the wires and
    // points of the elements say which position they are for, and the surfaces none.
    let on_back = surfaces
        .iter()
        .filter(|corners| depths.rear_region(Depths::<2>::surface_position(corners)))
        .count();
    let veil = GraphicElement::merged_surfaces(&complex, layout, &projection, |corners| {
        depths.rear_region(Depths::<2>::surface_position(corners))
    });
    assert_eq!(veil.is_some(), on_back > 0, "{name}");
    assert!(
        GraphicElement::merged_surfaces(&complex, layout, &projection, |_| false).is_none(),
        "{name}"
    );
    let everything = GraphicElement::merged_surfaces(&complex, layout, &projection, |_| true);
    assert_eq!(everything.is_some(), !surfaces.is_empty(), "{name}");
    let placed = GraphicElement::build_placed(&complex, layout, &projection, &depths, |corners| {
        shading.step(&depths, corners)
    });
    assert_eq!(placed.len(), elements.len(), "{name}");
    for (placed, (element, step)) in placed.iter().zip(&elements) {
        assert_eq!(placed.step, *step);
        assert_eq!(
            placed.position.is_some(),
            !matches!(element, GraphicElement::Surface(..)),
            "{name}"
        );
    }
    surfaces.len()
}

#[test]
fn the_examples_are_shaded_for_the_sheets_the_hover_lists() {
    let mut checked = 0;
    for (name, diagram) in [
        ("associator", homotopy_core::examples::associator().1),
        ("crossing", homotopy_core::examples::crossing().1),
        ("half_braid", homotopy_core::examples::half_braid().1),
        (
            "algebraic_snake",
            homotopy_core::examples::algebraic_snake().1,
        ),
        ("lips", homotopy_core::examples::lips().1),
        ("pants_unit", homotopy_core::examples::pants_unit().1),
    ] {
        let diagram: Diagram = diagram.into();
        let layout = Layout::<2>::new(&diagram).unwrap();
        checked += check(name, &diagram, &layout);
    }
    assert!(checked > 100);
}

/// The tangent categories project (8.5MB, not in the repository): `start` in the 2D view. Run with
/// `HOMOTOPY_TANGENT_FIXTURE=<path to the .hom>`, in release.
#[test]
fn start_of_the_tangent_categories_project_is_shaded_for_the_sheets_the_hover_lists() {
    let Ok(path) = std::env::var("HOMOTOPY_TANGENT_FIXTURE") else {
        return;
    };
    let bytes = std::fs::read(path).unwrap();
    let mut state = Proof::default();
    state.update(&Action::ImportProof(bytes.into())).unwrap();
    let start = state
        .signature
        .iter()
        .find(|info| info.name == "start")
        .map(|info| info.generator)
        .unwrap();
    state.update(&Action::SelectGenerator(start)).unwrap();
    let diagram = state.workspace.as_ref().unwrap().diagram.clone();
    assert_eq!(diagram.dimension(), 5);
    let layout = Layout::<2>::new(&diagram).unwrap();
    let t = std::time::Instant::now();
    let surfaces = check("start", &diagram, &layout);
    eprintln!("start checked in {:?}", t.elapsed());
    assert!(surfaces > 20);
}

/// The same project: two sheets meet at one vertex of `start`, one page each (the two surfaces,
/// with the lines on them and along them in them): the back one (depth 1) and the front one
/// (depth 0), and the wires that are on the back sheet have an
/// echo of it (three of them), and none is on the front page.
#[test]
fn start_has_echoes_on_the_wires_of_the_sheets_behind_the_front_page_at_its_one_meeting() {
    let Ok(path) = std::env::var("HOMOTOPY_TANGENT_FIXTURE") else {
        return;
    };
    let bytes = std::fs::read(path).unwrap();
    let mut state = Proof::default();
    state.update(&Action::ImportProof(bytes.into())).unwrap();
    let start = state
        .signature
        .iter()
        .find(|info| info.name == "start")
        .map(|info| info.generator)
        .unwrap();
    state.update(&Action::SelectGenerator(start)).unwrap();
    let diagram = state.workspace.as_ref().unwrap().diagram.clone();
    let depths = Depths::<2>::new(&diagram).unwrap();
    let vertex = [
        SliceIndex::Interior(Height::Singular(0)),
        SliceIndex::Interior(Height::Singular(0)),
    ];
    let meetings: Vec<_> = depths
        .sheet_boundaries()
        .iter()
        .map(|b| (b.to, b.branches))
        .collect();
    assert_eq!(meetings, vec![(vertex, 2)]);
    assert_eq!(depths.sheets_meeting_at(vertex), 2);

    // The pages, from the back: by depth, the deepest first.
    let pages = depths.meeting_pages(vertex);
    let depths_of_pages: Vec<usize> = pages.iter().map(|p| p.depth).collect();
    assert_eq!(depths_of_pages, vec![1, 0]);

    let wire = |i, j| {
        [
            SliceIndex::Interior(Height::Regular(i)),
            SliceIndex::Interior(Height::Singular(j)),
        ]
    };
    let mut echoes = vec![];
    let mut at_the_vertex = 0;
    for (simplex, visible) in make_complex::<2>(&diagram) {
        let Simplex::Wire(wire) = simplex else {
            continue;
        };
        if !visible || !wire.contains(&vertex) {
            continue;
        }
        at_the_vertex += 1;
        if let Some(sheet) = depths.echo_sheet(wire) {
            // It is a page, and not the front-most.
            let at = pages.iter().position(|p| p.sheet == sheet).unwrap();
            assert!(at + 1 < pages.len());
            echoes.push(wire[0]);
        }
    }
    assert_eq!(at_the_vertex, 9);
    assert_eq!(echoes, vec![wire(1, 4), wire(1, 5), wire(1, 6)]);
}

/// The veil on `start`: the regions that are rear are those where what is drawn around them on
/// their own sheets is not all on their nearest sheet. The first column is one sheet, R1 to R3 are
/// bordered by wires drawn on the nearest surface, R4 and on by wires drawn on the one behind it,
/// and the regions with no informative neighbour are rear. Wires and vertices are never rear.
#[test]
fn the_right_side_of_start_is_veiled_and_the_left_is_not() {
    let Ok(path) = std::env::var("HOMOTOPY_TANGENT_FIXTURE") else {
        return;
    };
    let bytes = std::fs::read(path).unwrap();
    let mut state = Proof::default();
    state.update(&Action::ImportProof(bytes.into())).unwrap();
    let start = state
        .signature
        .iter()
        .find(|info| info.name == "start")
        .map(|info| info.generator)
        .unwrap();
    state.update(&Action::SelectGenerator(start)).unwrap();
    let diagram = state.workspace.as_ref().unwrap().diagram.clone();
    let depths = Depths::<2>::new(&diagram).unwrap();
    let regular = |n| SliceIndex::Interior(Height::Regular(n));
    let singular = |n| SliceIndex::Interior(Height::Singular(n));
    let top = SliceIndex::Boundary(homotopy_core::Boundary::Target);
    let bottom = SliceIndex::Boundary(homotopy_core::Boundary::Source);
    // The row above the vertex.
    for column in 1..=3 {
        assert!(!depths.rear_region([top, regular(column)]), "R{column}");
    }
    for column in 4..8 {
        assert!(depths.rear_region([top, regular(column)]), "R{column}");
    }
    assert!(!depths.rear_region([top, regular(0)]), "R0");
    assert!(depths.rear_region([top, SliceIndex::Boundary(homotopy_core::Boundary::Target)]));
    // Below the vertex, right of the white wire: no informative neighbour.
    assert!(depths.rear_region([regular(0), regular(2)]));
    assert!(depths.rear_region([bottom, regular(2)]));
    // At the height of the vertex, right of it.
    assert!(depths.rear_region([singular(0), regular(1)]));
    // The first column and the regions of one sheet.
    assert!(!depths.rear_region([regular(0), regular(0)]));
    assert!(!depths.rear_region([bottom, regular(0)]));
    // Nothing that is drawn at a depth is a rear region. No wire or vertex of `start` is on a
    // piece (the sheets cut where the cell changes) that is not foremost, so what is faded is what
    // is drawn behind a nearer sheet: the wires right of the middle (S4 to S6, drawn on the
    // surface behind), and not those left of it (S1 to S3, on the nearest).
    let mut checked = 0;
    let mut faded = 0;
    for (simplex, _) in make_complex::<2>(&diagram) {
        let position = simplex[0];
        assert!(!depths.on_back_piece(position), "{position:?}");
        assert_eq!(
            depths.faded(position),
            depths.node_depth(position).is_some_and(|z| z > 0),
            "{position:?}"
        );
        if depths.node_depth(position).is_some() {
            assert!(!depths.rear_region(position), "{position:?}");
            checked += 1;
            faded += usize::from(depths.faded(position));
        }
    }
    assert!(checked > 10);
    assert!(faded > 0 && faded < checked);
    for column in 1..=3 {
        assert!(!depths.faded([regular(1), singular(column)]), "S{column}");
    }
    for column in 4..=6 {
        assert!(depths.faded([regular(1), singular(column)]), "S{column}");
    }
    // The veil is made of some of the surfaces, and fewer than all of them.
    let complex = make_complex::<2>(&diagram);
    let layout = Layout::<2>::new(&diagram).unwrap();
    let projection = Projection::new(&diagram, &layout, &depths).unwrap();
    assert!(
        GraphicElement::merged_surfaces(&complex, &layout, &projection, |corners| {
            depths.rear_region(Depths::<2>::surface_position(corners))
        })
        .is_some()
    );
}
