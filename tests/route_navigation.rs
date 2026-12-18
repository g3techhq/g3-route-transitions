//! [`RouteNavigation`]: animated navigation to a `NavigationTarget`, run
//! beneath a real router.
//!
//! As in `tests/navigation.rs`, there is no renderer, so every animation takes
//! the script's failure path. This checks what the handle resolves a target
//! to, and that history is written as the typed functions write it.
#![allow(
    clippy::missing_const_for_thread_local,
    reason = "The navigation harness mirrors the initialization used by the router."
)]
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    time::Duration,
};

use dioxus::{
    core::NoOpMutations,
    history::{History, MemoryHistory},
    prelude::*,
};
use g3_route_transitions::{
    RouteTransitions, use_browser_history_transitions, use_route_navigation,
};

#[derive(Clone, Debug, PartialEq, Routable, RouteTransitions)]
#[rustfmt::skip]
enum Route {
    #[layout(Harness)]
        #[transition(layer = stack_root)]
        #[route("/home")]
        Home {},
        #[transition(layer = stack_page)]
        #[route("/details/:id")]
        Details { id: u8 },
}

#[component]
fn Home() -> Element {
    rsx! { "home" }
}

#[component]
fn Details(id: u8) -> Element {
    rsx! { "details {id}" }
}

thread_local! {
    static STEPS: RefCell<Vec<(String, bool)>> = const { RefCell::new(Vec::new()) };

    static RESOLVED: RefCell<Vec<bool>> = const { RefCell::new(Vec::new()) };

    static UNREGISTERED: Cell<Option<bool>> = const { Cell::new(None) };

    static DONE: Cell<bool> = const { Cell::new(false) };
}

/// Where the router is and whether it can go back.
fn record() {
    let route = router().current::<Route>().to_string();
    let can_go_back = navigator().can_go_back();
    STEPS.with(|steps| steps.borrow_mut().push((route, can_go_back)));
}

fn internal(path: &str) -> NavigationTarget {
    NavigationTarget::Internal(path.to_string())
}

/// Registers `Route` the way an app does, and keeps the driver mounted across
/// every route.
#[component]
fn Harness() -> Element {
    use_browser_history_transitions::<Route>();

    rsx! {
        Driver {}
        Outlet::<Route> {}
    }
}

#[component]
fn Driver() -> Element {
    let animated = use_route_navigation().expect("the harness registered Route");

    use_hook(|| {
        spawn(async move {
            record();
            for target in [
                NavigationTarget::External("https://example.com".to_string()),
                internal("/missing"),
            ] {
                let resolved = animated.navigate(&target).is_some();
                RESOLVED.with(|resolved_list| resolved_list.borrow_mut().push(resolved));
            }
            // Resolved to `Route::Details`, and pushed by its rules.
            let navigation = animated
                .navigate(&Route::Details { id: 1 }.into())
                .expect("a route path resolves");
            RESOLVED.with(|resolved_list| resolved_list.borrow_mut().push(true));
            navigation.await;
            record();
            // History to pop: the fallback is ignored.
            animated
                .back_or_navigate(Some(internal("/details/9")))
                .await;
            record();
            // Nothing to pop: the fallback is navigated to with animation.
            animated
                .back_or_navigate(Some(Route::Details { id: 2 }.into()))
                .await;
            record();
            animated.back_or_navigate(None).await;
            record();
            // Nothing to pop again, and a fallback that is not a route goes
            // to the router as it is, without the handle panicking. (Where it
            // lands is the router's not-found handling, not this crate's.)
            animated.back_or_navigate(Some(internal("/missing"))).await;
            DONE.with(|done| done.set(true));
        })
    });

    rsx! {}
}

#[component]
fn App() -> Element {
    use_context_provider(|| Rc::new(MemoryHistory::with_initial_path("/home")) as Rc<dyn History>);

    rsx! { Router::<Route> {} }
}

#[tokio::test]
async fn targets_navigate_like_the_typed_functions() {
    let mut dom = VirtualDom::new(App);
    dom.rebuild_in_place();
    tokio::time::timeout(Duration::from_secs(10), async {
        while !DONE.with(Cell::get) {
            dom.wait_for_work().await;
            dom.render_immediate(&mut NoOpMutations);
        }
    })
    .await
    .expect("the navigations finish");

    let steps = STEPS.with(|steps| steps.borrow().clone());
    let expected = [
        ("/home", false),
        ("/details/1", true),
        ("/home", false),
        ("/details/2", true),
        ("/home", false),
    ];
    let expected = expected
        .iter()
        .map(|(route, back)| (route.to_string(), *back))
        .collect::<Vec<_>>();
    assert_eq!(steps, expected);
    assert_eq!(
        RESOLVED.with(|resolved| resolved.borrow().clone()),
        [false, false, true]
    );
}

#[component]
fn Unregistered() -> Element {
    let animated = use_route_navigation();
    UNREGISTERED.with(|found| found.set(Some(animated.is_some())));

    rsx! {}
}

#[test]
fn nothing_is_found_without_registration() {
    let mut dom = VirtualDom::new(Unregistered);
    dom.rebuild_in_place();
    assert_eq!(UNREGISTERED.with(Cell::get), Some(false));
}
