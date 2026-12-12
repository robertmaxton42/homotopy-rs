//! Showing any two coordinates of a diagram (`Axes`), not only the outermost two.

use homotopy_core::{
    complex::make_complex,
    layout::Layout,
    projection::{Depths, Projection},
    Axes, Diagram, DiagramN, Height,
};
use homotopy_graphics::svg::{
    pair::{pair_picture, PairPicture},
    render::GraphicElement,
    shape::path_to_svg,
};
use homotopy_model::{
    history::Proof,
    job::run_to_end,
    proof::{Action, ActionsJob, REPLAYING},
};

const EXAMPLES: [(&str, &str); 5] = [
    ("associator", include_str!("examples/associator.json")),
    (
        "braiding_half_bubbles",
        include_str!("examples/braiding_half_bubbles.json"),
    ),
    (
        "equivalence_to_adjoint_equivalence",
        include_str!("examples/equivalence_to_adjoint_equivalence.json"),
    ),
    (
        "merge_contract_RI",
        include_str!("examples/merge_contract_RI.json"),
    ),
    (
        "symmetric_monoidal_abelianize",
        include_str!("examples/symmetric_monoidal_abelianize.json"),
    ),
];

/// The diagrams of the signature and the workspace of an example, and which are generators'.
fn diagrams_of(json: &str) -> Vec<(Diagram, bool)> {
    let (_safe, actions): (bool, Vec<Action>) = serde_json::from_str(json).unwrap();
    let outcome = run_to_end(ActionsJob::replay(Proof::default(), actions, REPLAYING));
    assert!(outcome.error.is_none());
    let proof = &outcome.applied.last().unwrap().1;
    let mut diagrams: Vec<_> = proof
        .signature
        .iter()
        .map(|info| (info.diagram.clone(), true))
        .collect();
    if let Some(workspace) = &proof.workspace {
        diagrams.push((workspace.diagram.clone(), false));
    }
    diagrams
}

fn describe<const N: usize>(element: &GraphicElement<N>) -> String {
    match element {
        GraphicElement::Surface(d, path) => format!("surface {d:?} {}", path_to_svg(path)),
        GraphicElement::Wire(d, depth, path, mask) => format!(
            "wire {d:?} {depth} {} {}",
            path_to_svg(path),
            mask.iter().map(path_to_svg).collect::<Vec<_>>().join("|")
        ),
        GraphicElement::Point(d, point) => format!("point {d:?} {point:?}"),
    }
}

fn kinds(picture: &PairPicture) -> (usize, usize, usize) {
    let count = |f: fn(&GraphicElement<2>) -> bool| {
        picture.elements.iter().filter(|e| f(&e.element)).count()
    };
    (
        count(|e| matches!(e, GraphicElement::Surface(..))),
        count(|e| matches!(e, GraphicElement::Wire(..))),
        count(|e| matches!(e, GraphicElement::Point(..))),
    )
}

/// All the pairs of coordinates of a diagram that can be shown (at most five exploded).
fn pairs(dimension: usize) -> Vec<Axes> {
    let mut pairs = vec![];
    for vertical in 0..dimension {
        for horizontal in vertical + 1..dimension.min(5) {
            pairs.push(Axes::new(vertical, horizontal).unwrap());
        }
    }
    pairs
}

#[test]
fn every_pair_of_coordinates_of_every_diagram_can_be_drawn() {
    let mut drawn = 0;
    let mut most_dimensions = 0;
    for (name, json) in EXAMPLES {
        for (diagram, _) in diagrams_of(json) {
            most_dimensions = most_dimensions.max(diagram.dimension());
            if diagram.dimension() < 2 {
                continue;
            }
            for axes in pairs(diagram.dimension()) {
                let picture = pair_picture(&diagram, axes).unwrap_or_else(|_| {
                    panic!("{name}: {axes:?} of a {}-diagram", diagram.dimension())
                });
                assert!(picture.size[0] >= 0.0 && picture.size[1] >= 0.0);
                if matches!(&diagram, Diagram::DiagramN(d) if d.size() > 0) && picture.layers == 1 {
                    // Something to see, if nothing is hidden behind a layer that is not there.
                    assert!(!picture.elements.is_empty(), "{name}: {axes:?}");
                }
                drawn += 1;
            }
        }
    }
    assert!(most_dimensions >= 4, "the examples have 4-diagrams");
    assert!(drawn > 30, "{drawn} pictures");
}

#[test]
fn the_default_pair_is_todays_view() {
    let mut compared = 0;
    for (name, json) in EXAMPLES {
        for (diagram, _) in diagrams_of(json) {
            if diagram.dimension() < 2 {
                continue;
            }
            let picture = pair_picture(&diagram, Axes::DEFAULT).unwrap();

            let layout = Layout::<2>::new(&diagram).unwrap();
            let complex = make_complex::<2>(&diagram);
            let depths = Depths::<2>::new(&diagram).unwrap();
            let projection = Projection::new(&diagram, &layout, &depths).unwrap();
            let today = GraphicElement::build(&complex, &layout, &projection, &depths);

            let ours: Vec<_> = picture
                .elements
                .iter()
                .map(|e| describe(&e.element))
                .collect();
            let theirs: Vec<_> = today.iter().map(describe).collect();
            assert_eq!(ours, theirs, "{name}");
            assert_eq!(picture.layers, 1);
            compared += 1;
        }
    }
    assert!(compared > 10, "{compared} diagrams");
}

/// A cell of dimension 3 has one singular height in its first coordinate, so the picture of its
/// second and third coordinates has one layer, which is the picture of the slice at that height.
#[test]
fn a_cell_seen_along_its_inner_coordinates_is_its_slice() {
    let mut compared = 0;
    for (name, json) in EXAMPLES {
        for (diagram, generator) in diagrams_of(json) {
            let Diagram::DiagramN(cell) = &diagram else {
                continue;
            };
            if !generator || cell.dimension() != 3 || cell.size() != 1 {
                continue;
            }
            let picture = pair_picture(&diagram, Axes::new(1, 2).unwrap()).unwrap();
            assert_eq!(picture.layers, 1, "{name}");
            let slice = cell.slice(Height::Singular(0)).unwrap();
            let slice = pair_picture(&slice, Axes::DEFAULT).unwrap();
            let (_, wires, points) = kinds(&picture);
            let (_, slice_wires, slice_points) = kinds(&slice);
            assert_eq!((wires, points), (slice_wires, slice_points), "{name}");
            // The same cells on the same wires and vertices.
            let generators = |picture: &PairPicture| {
                let mut generators: Vec<_> = picture
                    .elements
                    .iter()
                    .map(|e| match &e.element {
                        GraphicElement::Surface(d, _) => (0, d.generator.id),
                        GraphicElement::Wire(d, ..) => (1, d.generator.id),
                        GraphicElement::Point(d, _) => (2, d.generator.id),
                    })
                    .collect::<Vec<_>>();
                generators.sort_unstable();
                generators.dedup();
                generators
            };
            assert_eq!(generators(&picture), generators(&slice), "{name}");
            compared += 1;
        }
    }
    assert!(compared > 0, "the examples have a 3-cell");
}

/// A coordinate between the two that are shown, or outside the vertical one, is projected: its
/// singular heights are layers, each with its own picture of the same extent.
#[test]
fn the_coordinates_that_are_not_shown_are_layers() {
    let mut layered = 0;
    for (name, json) in EXAMPLES {
        for (diagram, _) in diagrams_of(json) {
            if diagram.dimension() < 3 {
                continue;
            }
            // Coordinate 1 is projected: one layer for each of its heights that matters.
            let picture = pair_picture(&diagram, Axes::new(0, 2).unwrap()).unwrap();
            layered += usize::from(picture.layers > 1);
            // Coordinate 0 is: whatever the order it was asked for, the lower is vertical.
            assert_eq!(Axes::new(2, 1), Axes::new(1, 2));
            let picture = pair_picture(&diagram, Axes::new(2, 1).unwrap_or(Axes::DEFAULT)).unwrap();
            assert!(picture.layers >= 1, "{name}");
        }
    }
    assert!(layered > 0, "some diagram has more than one layer");
}

#[test]
fn layouts_of_other_pairs_are_the_layout_of_their_first_coordinates() {
    // The axes only choose which positions are drawn: the layout that the layout worker makes
    // for them is the layout of the coordinates up to the horizontal one.
    for (name, json) in EXAMPLES {
        for (diagram, _) in diagrams_of(json) {
            if diagram.dimension() < 3 {
                continue;
            }
            let axes = Axes::new(0, 2).unwrap();
            let layout = Layout::<3>::new(&diagram).unwrap();
            let permutation = axes.permutation::<3>();
            let permuted = layout.permuted(&permutation);
            assert_eq!(permuted.len(), layout.len());
            for (key, position) in layout.points() {
                let mut moved = *key;
                let mut at = *position;
                for (level, &to) in permutation.iter().enumerate() {
                    moved[to] = key[level];
                    at[2 - to] = position[2 - level];
                }
                assert_eq!(permuted[&moved], at, "{name}");
            }
            let _: &DiagramN = (&diagram).try_into().unwrap();
        }
    }
}

#[test]
fn a_picture_survives_being_bytes() {
    for (name, json) in EXAMPLES {
        for (diagram, _) in diagrams_of(json) {
            if diagram.dimension() < 2 {
                continue;
            }
            for axes in pairs(diagram.dimension()).into_iter().take(4) {
                let picture = pair_picture(&diagram, axes).unwrap();
                let there = PairPicture::from_bytes(&picture.to_bytes())
                    .unwrap_or_else(|| panic!("{name}: {axes:?} did not come back"));
                assert_eq!(
                    (there.axes, there.size, there.layers),
                    (axes, picture.size, picture.layers)
                );
                let describe = |p: &PairPicture| {
                    p.elements
                        .iter()
                        .map(|e| (e.layer, describe(&e.element)))
                        .collect::<Vec<_>>()
                };
                assert_eq!(describe(&there), describe(&picture), "{name}: {axes:?}");
                // Garbage is not a picture.
                let bytes = picture.to_bytes();
                assert!(PairPicture::from_bytes(&bytes[..bytes.len() - 1]).is_none());
            }
        }
    }
}

#[test]
fn the_layout_worker_makes_the_picture_that_is_made_here() {
    use homotopy_model::remote::layout;
    for (name, json) in EXAMPLES {
        for (diagram, _) in diagrams_of(json) {
            if diagram.dimension() < 2 {
                continue;
            }
            for axes in pairs(diagram.dimension()).into_iter().take(4) {
                let here = pair_picture(&diagram, axes).unwrap();
                let request = layout::request_picture(&diagram, axes, 3);
                let mut pauses = vec![];
                let response = layout::run(&request, &mut |ms| pauses.push(ms));
                assert_eq!(pauses, vec![3]);
                let (there, _) = layout::response_picture(&response).unwrap();
                assert_eq!(there.to_bytes(), here.to_bytes(), "{name}: {axes:?}");
                // Not the answer to another question.
                assert!(layout::response_layout::<2>(&response).is_err());
            }
        }
    }
}

#[test]
#[ignore]
fn survey() {
    for (name, json) in EXAMPLES {
        for (diagram, generator) in diagrams_of(json) {
            let size = match &diagram {
                Diagram::DiagramN(d) => d.size(),
                Diagram::Diagram0(_) => 0,
            };
            let mut layers = vec![];
            for axes in pairs(diagram.dimension()) {
                let started = std::time::Instant::now();
                let p = pair_picture(&diagram, axes).unwrap();
                layers.push(format!(
                    "{}-{}:{}L {}e {}ms",
                    axes.vertical,
                    axes.horizontal,
                    p.layers,
                    p.elements.len(),
                    started.elapsed().as_millis()
                ));
            }
            if diagram.dimension() >= 3 {
                println!(
                    "{name} dim {} size {size} gen {generator}: {layers:?}",
                    diagram.dimension()
                );
            }
        }
    }
}

/// Times the pictures of the workspace of a large project: `HOMOTOPY_TANGENT_FIXTURE=<.hom>`.
#[test]
#[ignore]
fn the_cost_of_every_pair_on_a_large_project() {
    let Ok(path) = std::env::var("HOMOTOPY_TANGENT_FIXTURE") else {
        return;
    };
    let data = std::fs::read(path).unwrap();
    let ((_signature, workspace), _) = homotopy_model::serialize::deserialize(&data).unwrap();
    let diagram = workspace.unwrap().visible_diagram();
    println!("dimension {}", diagram.dimension());
    for axes in pairs(diagram.dimension()) {
        let started = std::time::Instant::now();
        let picture = pair_picture(&diagram, axes).unwrap();
        println!(
            "{}-{}: {} layers, {} elements, {}ms",
            axes.vertical,
            axes.horizontal,
            picture.layers,
            picture.elements.len(),
            started.elapsed().as_millis()
        );
    }
}
