//! The 2D view of a diagram along two coordinates that are not the outermost two (see
//! [`homotopy_graphics::svg::pair`] and `homotopy_model::rotation`).
//!
//! The picture is made where the layout of the diagram is (the layout worker, for a diagram that
//! is not small), so that the page does not wait for it, and shown as it comes; until then what
//! was shown stays, dimmed, with the "Laying out..." note. It is view only: there is nothing to
//! click, drag or hover (a point of this picture is not a point that the model's actions
//! understand), and the workspace says so.

use std::rc::Rc;

use euclid::default::Transform2D;
use homotopy_core::{signature::Signature as _, Axes, Diagram};
use homotopy_graphics::{
    style::{GeneratorStyle, SignatureStyleData, Stripes, VertexShape},
    svg::{
        color_index, generator_class_from_diagram_dim, pair::PairPicture, render::GraphicElement,
        shape::path_to_svg, PLACEHOLDER_HATCH_ID, PLACEHOLDER_HATCH_LIGHT_ID,
    },
};
use yew::prelude::*;

use super::diagram_svg::RenderStyle;
use crate::{
    layout::{self, Asked, Ticket},
    model::proof::Signature,
};

#[derive(Clone, PartialEq, Properties)]
pub struct PairSvgProps {
    pub diagram: Diagram,
    pub axes: Axes,
    pub id: String,
    pub signature: Signature,
    #[prop_or_default]
    pub style: RenderStyle,
    #[prop_or_default]
    pub diagram_ref: NodeRef,
    #[prop_or_default]
    pub on_laid_out: Callback<()>,
}

pub enum PairSvgMessage {
    Picture(Ticket, Rc<PairPicture>),
}

pub struct PairSvg {
    picture: Option<Rc<PairPicture>>,
    pending: Option<Ticket>,
    announce: bool,
}

impl Component for PairSvg {
    type Message = PairSvgMessage;
    type Properties = PairSvgProps;

    fn create(ctx: &Context<Self>) -> Self {
        let mut this = Self {
            picture: None,
            pending: None,
            announce: false,
        };
        this.prepare(ctx);
        this
    }

    fn update(&mut self, _ctx: &Context<Self>, msg: Self::Message) -> bool {
        let PairSvgMessage::Picture(ticket, picture) = msg;
        if self.pending != Some(ticket) {
            return false;
        }
        self.pending = None;
        self.announce = true;
        self.picture = Some(picture);
        true
    }

    fn changed(&mut self, ctx: &Context<Self>, old: &Self::Properties) -> bool {
        let props = ctx.props();
        if old.diagram != props.diagram || old.axes != props.axes {
            self.prepare(ctx);
        }
        true
    }

    fn rendered(&mut self, ctx: &Context<Self>, _first_render: bool) {
        if std::mem::take(&mut self.announce) {
            ctx.props().on_laid_out.emit(());
        }
    }

    fn destroy(&mut self, _ctx: &Context<Self>) {
        if let Some(ticket) = self.pending.take() {
            layout::cancel(ticket);
        }
    }

    fn view(&self, ctx: &Context<Self>) -> Html {
        let props = ctx.props();
        let Some(picture) = &self.picture else {
            return html! {
                <svg
                    xmlns={"http://www.w3.org/2000/svg"}
                    class="diagram-svg--stale"
                    width="1"
                    height="1"
                    ref={props.diagram_ref.clone()}
                />
            };
        };
        let style = props.style;
        let width = (picture.size[0] * style.scale).max(1.0);
        let height = (picture.size[1] * style.scale).max(1.0);
        let transform =
            Transform2D::scale(style.scale, -style.scale).then_translate((0.0, height).into());
        let dimension = props.diagram.dimension();

        let surfaces = picture
            .elements
            .iter()
            .take_while(|e| matches!(e.element, GraphicElement::Surface(..)))
            .count();
        let view = |index: usize, layer: usize, element: &GraphicElement<2>| {
            Self::view_element(props, &transform, dimension, index, layer, element)
        };

        html! {
            <svg
                xmlns={"http://www.w3.org/2000/svg"}
                class={classes!("pair-svg", self.pending.is_some().then_some("diagram-svg--stale"))}
                width={width.to_string()}
                height={height.to_string()}
                viewBox={format!("0 0 {width} {height}")}
                data-axes={format!("{}-{}", picture.axes.vertical, picture.axes.horizontal)}
                data-layers={picture.layers.to_string()}
                ref={props.diagram_ref.clone()}
            >
                {Self::view_hatch(props, picture)}
                {for picture.elements.iter().enumerate().take(surfaces).map(|(i, e)| view(i, e.layer, &e.element))}
                {for picture.elements.iter().enumerate().skip(surfaces).map(|(i, e)| view(i, e.layer, &e.element))}
            </svg>
        }
    }
}

impl PairSvg {
    fn prepare(&mut self, ctx: &Context<Self>) {
        if let Some(ticket) = self.pending.take() {
            layout::cancel(ticket);
        }
        let props = ctx.props();
        let link = ctx.link().clone();
        let on_picture = Callback::from(move |(ticket, picture)| {
            link.send_message(PairSvgMessage::Picture(ticket, picture));
        });
        match layout::ask_picture(&props.diagram, props.axes, on_picture) {
            Asked::Ready(picture) => {
                self.picture = Some(picture);
                self.announce = true;
            }
            Asked::Pending(ticket) => self.pending = Some(ticket),
        }
    }

    fn is_placeholder(props: &PairSvgProps, generator: homotopy_core::Generator) -> bool {
        props
            .signature
            .generator_style(generator)
            .is_some_and(GeneratorStyle::is_placeholder)
    }

    fn hatch_id(props: &PairSvgProps, stripes: Stripes) -> String {
        let id = match stripes {
            Stripes::Dark => PLACEHOLDER_HATCH_ID,
            Stripes::Light => PLACEHOLDER_HATCH_LIGHT_ID,
        };
        format!("{}-{id}", props.id)
    }

    fn view_hatch(props: &PairSvgProps, picture: &PairPicture) -> Html {
        let any = picture.elements.iter().any(|e| {
            matches!(&e.element, GraphicElement::Surface(d, _) if Self::is_placeholder(props, d.generator))
        });
        if !any {
            return html! {};
        }
        let pattern = |stripes: Stripes| {
            let (colour, opacity) = match stripes {
                Stripes::Dark => ("black", "0.55"),
                Stripes::Light => ("white", "0.8"),
            };
            html! {
                <pattern
                    id={Self::hatch_id(props, stripes)}
                    width="7"
                    height="7"
                    patternUnits="userSpaceOnUse"
                    patternTransform="rotate(45)"
                >
                    <line x1="0" y1="0" x2="0" y2="7" stroke={colour} stroke-width="2" stroke-opacity={opacity} />
                </pattern>
            }
        };
        html! { <defs>{pattern(Stripes::Dark)}{pattern(Stripes::Light)}</defs> }
    }

    /// Wires and vertices of a layer behind the nearest show through, fainter the farther.
    fn fade(layer: usize) -> Option<String> {
        (layer > 0).then(|| format!("{:.2}", (0.65 - 0.1 * (layer - 1) as f32).max(0.25)))
    }

    fn view_element(
        props: &PairSvgProps,
        transform: &Transform2D<f32>,
        dimension: usize,
        index: usize,
        layer: usize,
        element: &GraphicElement<2>,
    ) -> Html {
        let class = generator_class_from_diagram_dim(
            element.generator(),
            element.orientation(),
            dimension,
            element.clone().into(),
        );
        let opacity = Self::fade(layer);
        match element {
            GraphicElement::Surface(d, path) => {
                let path = path_to_svg(&path.clone().transformed(transform));
                if Self::is_placeholder(props, d.generator) {
                    let c = color_index(d.generator, dimension, element.clone().into());
                    let stripes = props
                        .signature
                        .generator_style(d.generator)
                        .map_or(Stripes::Dark, |style| {
                            style.color().lighten(c, element.orientation()).stripes()
                        });
                    html! {
                        <>
                            <path d={path.clone()} class={class} />
                            <path d={path} fill={format!("url(#{})", Self::hatch_id(props, stripes))} stroke="none" />
                        </>
                    }
                } else {
                    html! { <path d={path} class={class} /> }
                }
            }
            GraphicElement::Wire(_, depth, path, mask) => {
                let path = path_to_svg(&path.clone().transformed(transform));
                let thickness = props.style.wire_thickness;
                if mask.is_empty() {
                    html! {
                        <path
                            d={path}
                            class={class}
                            data-depth={depth.to_string()}
                            data-layer={layer.to_string()}
                            opacity={opacity}
                            stroke-width={thickness.to_string()}
                        />
                    }
                } else {
                    let masks: Html = mask
                        .iter()
                        .map(|mask_path| {
                            html! {
                                <path
                                    d={path_to_svg(&mask_path.clone().transformed(transform))}
                                    stroke-width={(thickness * 2.0).to_string()}
                                    fill="none"
                                    stroke="black"
                                    stroke-linecap="round"
                                />
                            }
                        })
                        .collect();
                    let mask_id = format!("{}-mask-{index}", props.id);
                    html! {
                        <>
                            <defs>
                                <mask maskUnits="userSpaceOnUse" id={mask_id.clone()}>
                                    <rect width="100%" height="100%" fill="white" />
                                    {masks}
                                </mask>
                            </defs>
                            <path
                                d={path}
                                class={class}
                                data-depth={depth.to_string()}
                                data-layer={layer.to_string()}
                                opacity={opacity}
                                stroke-width={thickness.to_string()}
                                mask={format!("url(#{mask_id})")}
                            />
                        </>
                    }
                }
            }
            GraphicElement::Point(d, point) => {
                let point = transform.transform_point(*point);
                let radius = props.style.point_radius;
                let shape = props
                    .signature
                    .generator_info(d.generator)
                    .map(|info| info.shape.clone())
                    .unwrap_or_default();
                match shape {
                    VertexShape::Circle => html! {
                        <circle
                            r={radius.to_string()}
                            cx={point.x.to_string()}
                            cy={point.y.to_string()}
                            data-layer={layer.to_string()}
                            opacity={opacity}
                            class={class} />
                    },
                    VertexShape::Square => html! {
                        <rect
                            x={(point.x - radius).to_string()}
                            y={(point.y - radius).to_string()}
                            width={(radius * 2.0).to_string()}
                            height={(radius * 2.0).to_string()}
                            data-layer={layer.to_string()}
                            opacity={opacity}
                            class={class} />
                    },
                }
            }
        }
    }
}
