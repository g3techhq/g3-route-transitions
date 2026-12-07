//! The navigate script's work on Dioxus Native, which runs no script: Blitz
//! (the Gateway3B fork) implements same-document View Transitions, driven
//! from here through its document. The stylesheet, and so the motion, is the
//! one the web view uses.
//!
//! The steps follow `VIEW_TRANSITION_NAVIGATE`: describe the navigation on
//! the root element (the attributes and paint context the stylesheet reads),
//! start the transition, change the route once the old page is captured,
//! hand the new page to the transition once the router has rendered it, and
//! clear everything once it finishes. A page that never paints still
//! navigates.

use blitz_dom::{BaseDocument, LocalName, NodeId, QualName, ns};
use dioxus::prelude::*;
use dioxus_native_dom::DocumentHandle;
use std::time::Duration;

/// One frame.
const FRAME: Duration = Duration::from_millis(16);

/// How long to wait for the old page to be captured before navigating
/// without a transition (the script's `UNPAINTED_PAGE_MS`).
const UNPAINTED_PAGE: Duration = Duration::from_millis(1000);

/// The longest a transition may run before it is skipped.
const CEILING: Duration = Duration::from_millis(4000);

/// The root element's attributes that describe a navigation.
const ATTRIBUTES: [&str; 4] = [
    "data-route-transition",
    "data-route-transition-platform",
    "data-route-transition-from",
    "data-route-transition-to",
];

/// The custom properties the paint context sets on the root element.
const PROPERTIES: [&str; 4] = [
    "--route-transition-surface-bg",
    "--route-transition-incoming-surface-bg",
    "--route-transition-document-bg",
    "--route-transition-clip-radius",
];

fn name(local: &str) -> QualName {
    QualName::new(None, ns!(), LocalName::from(local))
}

/// A computed background colour, unless it is transparent.
fn opaque_background(document: &BaseDocument, node: Option<NodeId>) -> Option<String> {
    let color = document.resolved_style_value(node?, "background-color");
    let transparent = color.is_empty()
        || color == "transparent"
        || color == "rgba(0, 0, 0, 0)"
        || color.ends_with(", 0)");
    (!transparent).then_some(color)
}

fn body(document: &BaseDocument) -> Option<NodeId> {
    document.query_selector("body").ok().flatten()
}

/// The background behind the page being animated, as the script finds it.
fn surface_background(document: &BaseDocument, surface: &str) -> String {
    let root = document.try_root_element().map(|root| root.id);
    let surface = document.query_selector(surface).ok().flatten();
    opaque_background(document, surface)
        .or_else(|| opaque_background(document, body(document)))
        .or_else(|| opaque_background(document, root))
        .unwrap_or_else(|| "Canvas".to_string())
}

/// The script's `dxRouteTransitionPaintContext`: the surface's and the
/// document's backgrounds, and the radius of the surface's clipping frame.
fn paint_context(document: &BaseDocument, surface: &str) -> [(&'static str, String); 3] {
    let root = document.try_root_element().map(|root| root.id);
    let surface_bg = surface_background(document, surface);
    let document_bg = opaque_background(document, body(document))
        .or_else(|| opaque_background(document, root))
        .unwrap_or_else(|| surface_bg.clone());
    let mut radius = "0px".to_string();
    let body = body(document);
    let mut current = document.query_selector(surface).ok().flatten();
    while let Some(id) = current.filter(|id| Some(*id) != body) {
        let clips = ["overflow-x", "overflow-y"].iter().any(|axis| {
            matches!(
                document.resolved_style_value(id, axis).as_str(),
                "hidden" | "clip"
            )
        });
        let corner = document.resolved_style_value(id, "border-top-left-radius");
        if clips && !corner.is_empty() && corner != "0px" {
            radius = corner;
            break;
        }
        current = document.get_node(id).and_then(|node| node.parent);
    }
    [
        (PROPERTIES[0], surface_bg),
        (PROPERTIES[2], document_bg),
        (PROPERTIES[3], radius),
    ]
}

/// Run `work` on the document, once the renderer is not using it.
async fn with_document<R>(handle: &DocumentHandle, work: impl FnOnce(&mut BaseDocument) -> R) -> R {
    loop {
        if let Some(mut document) = handle.try_doc_mut() {
            return work(&mut document);
        }
        dioxus_timers::sleep(Duration::from_millis(1)).await;
    }
}

/// Wait, a frame at a time, until `done` holds or `limit` passes. Returns
/// whether it held.
async fn wait_for(
    handle: &DocumentHandle,
    limit: Duration,
    done: impl Fn(&BaseDocument) -> bool,
) -> bool {
    let mut waited = Duration::ZERO;
    while waited < limit {
        if with_document(handle, |document| done(document)).await {
            return true;
        }
        dioxus_timers::sleep(FRAME).await;
        waited += FRAME;
    }
    false
}

/// Where a navigation run in its own task has got to, shared with the
/// handler's task, which changes the route.
#[derive(Clone, Copy, PartialEq)]
enum Step {
    Capturing,
    /// The transition asks the handler's task to change the route.
    Navigate,
    Navigated,
    Finished,
}

/// Navigate with a View Transition in the engine. Without a native document
/// (another renderer) it only navigates.
///
/// The transition runs in a task of its own: navigating unmounts the page
/// being left, and with it the task of the handler that called this, so a
/// transition run there would stop, frozen on the old page, at its first wait
/// after the route changed. The route itself changes here, in the handler's
/// task, beneath the router whose navigator resolves it.
pub(crate) async fn run(
    animation: &'static str,
    platform: &'static str,
    from: String,
    to: Option<String>,
    surface: String,
    mut navigate: impl FnMut() + 'static,
) {
    let Some(handle) = try_consume_context::<DocumentHandle>() else {
        navigate();
        return;
    };
    let step = std::rc::Rc::new(std::cell::Cell::new(Step::Capturing));
    let shared = step.clone();
    dioxus::core::spawn_forever(async move {
        transition(
            handle,
            animation,
            platform,
            &from,
            to.as_deref(),
            &surface,
            &shared,
        )
        .await;
        shared.set(Step::Finished);
    });
    loop {
        match step.get() {
            Step::Navigate => {
                navigate();
                step.set(Step::Navigated);
            }
            Step::Finished => return,
            Step::Capturing | Step::Navigated => {}
        }
        dioxus_timers::sleep(Duration::from_millis(1)).await;
    }
}

/// Ask the handler's task to change the route, and wait until it has (or
/// has gone, unmounted).
async fn navigate_from(step: &std::cell::Cell<Step>) {
    step.set(Step::Navigate);
    let mut waited = Duration::ZERO;
    while step.get() == Step::Navigate && waited < UNPAINTED_PAGE {
        dioxus_timers::sleep(Duration::from_millis(1)).await;
        waited += Duration::from_millis(1);
    }
}

async fn transition(
    handle: DocumentHandle,
    animation: &str,
    platform: &str,
    from: &str,
    to: Option<&str>,
    surface: &str,
    step: &std::cell::Cell<Step>,
) {
    // Describe the navigation and start the transition: the engine captures
    // the old page at its next pass, with the names the description grants.
    let started = with_document(&handle, |document| {
        let Some(root) = document.try_root_element().map(|root| root.id) else {
            return false;
        };
        for (property, value) in paint_context(document, surface) {
            document.set_style_property(root, property, &value);
        }
        document.remove_style_property(root, PROPERTIES[1]);
        let values = [
            Some(animation),
            Some(platform),
            Some(from).filter(|from| !from.is_empty()),
            to,
        ];
        let mut mutator = document.mutate();
        for (attribute, value) in ATTRIBUTES.iter().zip(values) {
            match value {
                Some(value) => mutator.set_attribute(root, name(attribute), value),
                None => mutator.clear_attribute(root, name(attribute)),
            }
        }
        drop(mutator);
        document.start_view_transition()
    })
    .await;

    if started {
        // A page that never paints never captures: navigate without it.
        let captured = wait_for(&handle, UNPAINTED_PAGE, |document| {
            document.view_transition_ready_for_update()
                || document.view_transition_phase().is_none()
        })
        .await;
        navigate_from(step).await;
        if captured {
            // Let the router render the new page, then animate to it.
            dioxus_timers::sleep(FRAME).await;
            dioxus_timers::sleep(FRAME).await;
            with_document(&handle, |document| {
                if let Some(root) = document.try_root_element().map(|root| root.id) {
                    let incoming = surface_background(document, surface);
                    document.set_style_property(root, PROPERTIES[1], &incoming);
                }
                document.view_transition_update_done();
            })
            .await;
            wait_for(&handle, CEILING, |document| {
                document.view_transition_phase().is_none()
            })
            .await;
        }
    } else {
        navigate_from(step).await;
    }

    // Clear what the navigation left on the root element.
    with_document(&handle, |document| {
        if document.view_transition_phase().is_some() {
            document.skip_view_transition();
        }
        let Some(root) = document.try_root_element().map(|root| root.id) else {
            return;
        };
        for property in PROPERTIES {
            document.remove_style_property(root, property);
        }
        let mut mutator = document.mutate();
        for attribute in ATTRIBUTES {
            mutator.clear_attribute(root, name(attribute));
        }
    })
    .await;
}

/// The `native-back` hooks on Dioxus Native: the system's Back pops the
/// router with its reverse animation while it can go back. With nothing to
/// pop, Back falls to the page: Blitz closes an open popover, and otherwise
/// the app goes to the background, as Android does with a Back nothing
/// handled. (`layer_open` is not used yet: a layer that should close on Back
/// takes it with its own `dioxus_native_dom::use_back_handler`.)
#[cfg(feature = "native-back")]
pub(crate) fn use_back<Route>(layer_open: bool)
where
    Route: Routable + crate::RouteTransitions,
{
    let _ = layer_open;
    let navigator = navigator();
    // One pop at a time: a press while one runs is taken and dropped.
    let mut popping = use_signal(|| false);
    dioxus_native_dom::use_back_handler(move || {
        if !navigator.can_go_back() {
            return false;
        }
        if !*popping.peek() {
            popping.set(true);
            spawn(async move {
                crate::try_animated_back::<Route>().await;
                popping.set(false);
            });
        }
        true
    });
}
