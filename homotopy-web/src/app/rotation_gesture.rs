//! Ctrl + wheel over the diagram turns the cut through the diagram: it moves one of the two
//! coordinates that the 2D view shows through the others, round and round, while the other stays
//! pinned; letting go of Ctrl pins the higher dimension of the two (see
//! `homotopy_model::rotation`).
//!
//! Browsers take Ctrl + wheel (and a pinch on a trackpad, which they make into one) for zooming the
//! page, unless the listener that sees it is not passive and cancels it. So the listener is one on
//! the window, in the capture phase (before the pan and zoom component turns the wheel into a
//! change of slice), and it only takes the wheel while the pointer is over the workspace and
//! there is a view with coordinates to turn (see [`Gesture::set_available`]): anywhere else
//! Ctrl + wheel is the browser's. Zooming the diagram is still Alt + wheel, and the zoom buttons.

use std::{cell::Cell, rc::Rc};

use gloo::events::{EventListener, EventListenerOptions, EventListenerPhase};
use homotopy_core::Direction;
use wasm_bindgen::JsCast;
use web_sys::Element;
use yew::html::Scope;

use super::{App, Message};

/// How far the wheel has to turn for a step: a notch of a mouse wheel is more than this (100
/// pixels in browsers), a trackpad makes many small ones.
const STEP: f64 = 50.0;

pub struct Gesture {
    /// Whether the view has coordinates to turn (set by the app when it is drawn).
    available: Rc<Cell<bool>>,
    _listeners: [EventListener; 3],
}

impl Gesture {
    pub fn install(link: &Scope<App>) -> Self {
        let available = Rc::new(Cell::new(false));
        let window = web_sys::window().expect("the app runs in a window");

        let wheel = {
            let link = link.clone();
            let available = Rc::clone(&available);
            let turned = Cell::new(0.0_f64);
            EventListener::new_with_options(
                &window,
                "wheel",
                EventListenerOptions {
                    phase: EventListenerPhase::Capture,
                    passive: false,
                },
                move |event| {
                    let Some(event) = event.dyn_ref::<web_sys::WheelEvent>() else {
                        return;
                    };
                    if !event.ctrl_key() || !available.get() || !over_workspace(event) {
                        return;
                    }
                    // Not a zoom of the page, and not a change of slice.
                    event.prevent_default();
                    event.stop_propagation();
                    let scale = if event.delta_mode() == 0 { 1.0 } else { 33.0 };
                    let total = turned.get() + event.delta_y() * scale;
                    if total.abs() >= STEP {
                        turned.set(0.0);
                        link.send_message(Message::Rotate(if total > 0.0 {
                            Direction::Forward
                        } else {
                            Direction::Backward
                        }));
                    } else {
                        turned.set(total);
                    }
                },
            )
        };
        let released = {
            let link = link.clone();
            EventListener::new(&window, "keyup", move |event| {
                if event
                    .dyn_ref::<web_sys::KeyboardEvent>()
                    .is_some_and(|event| event.key() == "Control")
                {
                    link.send_message(Message::RotationReleased);
                }
            })
        };
        let blurred = {
            let link = link.clone();
            EventListener::new(&window, "blur", move |_| {
                link.send_message(Message::RotationReleased);
            })
        };

        Self {
            available,
            _listeners: [wheel, released, blurred],
        }
    }

    pub fn set_available(&self, available: bool) {
        self.available.set(available);
    }
}

/// Whether the wheel is over the area of the workspace that has the diagram (that pans and zooms).
fn over_workspace(event: &web_sys::WheelEvent) -> bool {
    event
        .target()
        .and_then(|target| target.dyn_into::<Element>().ok())
        .is_some_and(|element| element.closest(".panzoom").ok().flatten().is_some())
}
