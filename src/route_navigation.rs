//! Animated navigation without the `Route` type, for component libraries.
//!
//! A component library takes destinations as a [`NavigationTarget`] (what
//! `From<Route>` erases a route to), so it cannot call the typed
//! [`animated_navigate`]. The app registers its `Route` once, through
//! [`use_browser_history_transitions`], and the library reads a
//! [`RouteNavigation`] handle with [`use_route_navigation`].
//!
//! [`use_browser_history_transitions`]: crate::use_browser_history_transitions

use std::{future::Future, pin::Pin};

use dioxus::prelude::*;

use crate::{RouteTransitions, animated_navigate, try_animated_back};

/// A navigation future. It is not `Send`: hand it to Dioxus's `spawn`.
pub type NavigationFuture = Pin<Box<dyn Future<Output = ()>>>;

/// Animated navigation for the app's registered `Route`, without naming it.
///
/// Read it with [`use_route_navigation`] while rendering, then use it from an
/// event handler:
///
/// ```rust,no_run
/// use dioxus::prelude::*;
/// use g3_route_transitions::use_route_navigation;
///
/// #[component]
/// fn GoTo(to: NavigationTarget, children: Element) -> Element {
///     let animated = use_route_navigation();
///
///     rsx! {
///         button {
///             onclick: move |_| {
///                 let target = to.clone();
///                 match animated.and_then(|nav| nav.navigate(&target)) {
///                     Some(navigation) => {
///                         spawn(navigation);
///                     }
///                     None => {
///                         navigator().push(target);
///                     }
///                 }
///             },
///             {children}
///         }
///     }
/// }
/// ```
///
/// Spawn the futures with `spawn`, from a component beneath `Router::<Route>`:
/// they look the router up when first polled, so `spawn_forever` (the root
/// scope, above the router) panics. Each future belongs to the task that
/// awaits it, as [`animated_navigate`]'s does, so code after it may not run
/// once the navigation unmounts the spawning component.
#[derive(Clone, Copy)]
pub struct RouteNavigation {
    navigate: fn(&str) -> Option<NavigationFuture>,
    back_or_navigate: fn(Option<NavigationTarget>) -> NavigationFuture,
}

impl RouteNavigation {
    /// The handle for `Route`.
    fn of<Route>() -> Self
    where
        Route: Routable + RouteTransitions,
    {
        Self {
            navigate: navigate_path::<Route>,
            back_or_navigate: back_or_navigate_target::<Route>,
        }
    }

    /// An [`animated_navigate`] to `target`, or `None` when `target` is
    /// external or its path does not parse as the registered `Route`. On
    /// `None`, navigate without animation (`navigator().push(target)`).
    pub fn navigate(self, target: &NavigationTarget) -> Option<NavigationFuture> {
        match target {
            NavigationTarget::Internal(path) => (self.navigate)(path),
            NavigationTarget::External(_) => None,
        }
    }

    /// An animated Back, or, when there is no history to pop, an animated
    /// navigation to `fallback`, as [`animated_back_or_navigate`] does.
    ///
    /// A `fallback` that is external or does not parse as the registered
    /// `Route` replaces the current entry without animation. With no history
    /// and no `fallback`, nothing happens.
    ///
    /// [`animated_back_or_navigate`]: crate::animated_back_or_navigate
    pub fn back_or_navigate(self, fallback: Option<NavigationTarget>) -> NavigationFuture {
        (self.back_or_navigate)(fallback)
    }
}

/// Make [`RouteNavigation`] for `Route` available to this component and its
/// descendants.
pub(crate) fn use_provide_route_navigation<Route>()
where
    Route: Routable + RouteTransitions,
{
    use_context_provider(RouteNavigation::of::<Route>);
}

/// The [`RouteNavigation`] an ancestor registered, or `None` when the app has
/// not called [`use_browser_history_transitions`] above this component. Call
/// it while rendering, not from a handler.
///
/// [`use_browser_history_transitions`]: crate::use_browser_history_transitions
pub fn use_route_navigation() -> Option<RouteNavigation> {
    use_hook(try_consume_context::<RouteNavigation>)
}

fn navigate_path<Route>(path: &str) -> Option<NavigationFuture>
where
    Route: Routable + RouteTransitions,
{
    let route = path.parse::<Route>().ok()?;
    Some(Box::pin(animated_navigate(route)))
}

fn back_or_navigate_target<Route>(fallback: Option<NavigationTarget>) -> NavigationFuture
where
    Route: Routable + RouteTransitions,
{
    Box::pin(async move {
        if try_animated_back::<Route>().await {
            return;
        }
        let Some(fallback) = fallback else {
            return;
        };
        if let NavigationTarget::Internal(path) = &fallback
            && let Ok(route) = path.parse::<Route>()
        {
            animated_navigate(route).await;
            return;
        }
        navigator().replace(fallback);
    })
}
