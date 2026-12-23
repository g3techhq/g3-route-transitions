#![warn(missing_docs)]
//! Route-owned View Transition helpers for Dioxus Router.
//!
//! Using the crate takes three pieces, and all three are needed before every
//! transition is visible:
//!
//! 1. **Route metadata.** `#[derive(RouteTransitions)]` on your `Routable`
//!    enum decides *which* [`NavigationTransition`] runs between two routes.
//! 2. **Snapshot regions.** Wrapper components mark *which parts of the DOM*
//!    move. A transition only animates the regions it knows about (see
//!    [What moves](#what-moves)).
//! 3. **Animated navigation.** [`animated_navigate`], [`try_animated_back`],
//!    and [`animated_back_or_navigate`] capture the old page before changing
//!    the route. Calling `navigator().push(...)` directly skips the animation.
//!
//! # Quick start
//!
//! ```rust,no_run
//! use dioxus::prelude::*;
//! use g3_route_transitions::{
//!     RouteTransitionApp, RouteTransitionBaseRegion, RouteTransitionPageRegion, RouteTransitions,
//!     animated_back_or_navigate, animated_navigate,
//! };
//!
//! #[derive(Clone, PartialEq, Routable, RouteTransitions)]
//! enum Route {
//!     #[transition(layer = stack_root)]
//!     #[route("/")]
//!     Home {},
//!
//!     #[transition(layer = stack_page)]
//!     #[route("/details/:id")]
//!     Details { id: u32 },
//!
//!     #[transition(layer = sheet)]
//!     #[route("/compose")]
//!     Compose {},
//! }
//!
//! #[component]
//! fn App() -> Element {
//!     // The overlay region: the part that rises and falls for sheets.
//!     rsx! { RouteTransitionApp { Router::<Route> {} } }
//! }
//!
//! // Ordinary (non-sheet) pages sit in a base region and wrap their content in
//! // a page region. The base region stays put and dims under a sheet; the page
//! // region slides for `Forward`/`Backward`.
//! #[component]
//! fn Home() -> Element {
//!     rsx! {
//!         RouteTransitionBaseRegion {
//!             RouteTransitionPageRegion {
//!                 h1 { "Home" }
//!                 button {
//!                     onclick: move |_| async move { animated_navigate(Route::Details { id: 1 }).await },
//!                     "Open details"
//!                 }
//!                 button {
//!                     onclick: move |_| async move { animated_navigate(Route::Compose {}).await },
//!                     "Compose"
//!                 }
//!             }
//!         }
//!     }
//! }
//!
//! #[component]
//! fn Details(id: u32) -> Element {
//!     rsx! {
//!         RouteTransitionBaseRegion {
//!             RouteTransitionPageRegion {
//!                 button {
//!                     onclick: move |_| async move { animated_back_or_navigate(Route::Home {}).await },
//!                     "Back"
//!                 }
//!                 "Details {id}"
//!             }
//!         }
//!     }
//! }
//!
//! // Sheets render *without* a base or page region, so the whole sheet is
//! // captured as part of the overlay.
//! #[component]
//! fn Compose() -> Element {
//!     rsx! {
//!         button {
//!             onclick: move |_| async move { animated_back_or_navigate(Route::Home {}).await },
//!             "Close"
//!         }
//!     }
//! }
//!
//! fn main() {
//!     dioxus::launch(App);
//! }
//! ```
//!
//! With this setup:
//!
//! | Navigation | Transition |
//! |---|---|
//! | Home → Details | `Forward`, and Back is `Backward` |
//! | Home or Details → Compose | `PresentSheet`, and Back is `DismissSheet` |
//! | Details(1) → Details(2) | `CrossFade`, since nothing relates two `stack_page` values |
//!
//! The [`RouteTransitions` derive](derive@RouteTransitions) documents every
//! option and the exact rule order.
//!
//! # What moves
//!
//! Each transition animates specific snapshot regions. Anything outside them
//! is part of the root snapshot.
//!
//! | Transition | Animated regions | Everything else |
//! |---|---|---|
//! | `CrossFade` | root and [`RouteTransitionBaseRegion`] fade | – |
//! | `Forward` / `Backward` | [`RouteTransitionPageRegion`] slides with platform motion; a [`RouteTransitionSegmentRegion`] *outside* any page slides as a full-width filmstrip | root and base region switch instantly |
//! | `PresentSheet` / `DismissSheet` | [`RouteTransitionOverlayRegion`] (added by [`RouteTransitionApp`]) rises or falls; the base region and page region underneath dim (and on iOS, scale) | root is hidden |
//! | `Instant` | nothing; the route changes without a View Transition | – |
//!
//! In every transition, [`RouteTransitionPersistentRegion`] stays in place above
//! all other snapshots, such as a desktop rail beside a rising sheet.
//!
//! Consequences worth knowing:
//!
//! - [`RouteTransitionApp`] on its own only produces visible cross-fades.
//!   `Forward`/`Backward` need a [`RouteTransitionPageRegion`] or
//!   [`RouteTransitionSegmentRegion`], and sheets need a base region to rise over.
//! - A sheet route must not render a base region or page region. Those are
//!   captured separately from the overlay, so the sheet's content would be
//!   missing from the rising image.
//! - A segment inside a [`RouteTransitionPageRegion`] never moves by itself; the
//!   whole page moves instead. Use segments without a page wrapper for tabbed
//!   content that should slide under a fixed header.
//! - Persistent chrome only stays still if both routes render it in the same
//!   place, sheet routes included. Otherwise it fades.
//! - Each region may appear at most once in the document at a time. Duplicate
//!   `view-transition-name`s make the browser skip the animation.
//!
//! # Platform motion
//!
//! [`Platform`] picks the visual style for the same semantic transition.
//! Call [`set_platform`] at startup (and whenever the app's mode changes);
//! otherwise [`platform`] falls back to [`detect_platform`].
//!
//! Animations are skipped, and the route is changed directly, when the
//! browser lacks `document.startViewTransition` or the user prefers reduced
//! motion.
mod back_layer;
mod browser_history;
mod mouse_history;
mod pending;
mod route_navigation;

pub use back_layer::use_native_back_layer;
pub use browser_history::use_browser_history_transitions;
use dioxus::{document::eval, prelude::*};
pub use g3_route_transitions_macros::RouteTransitions;
use manganis::{Asset, asset};
pub use mouse_history::use_mouse_history_buttons;
pub use route_navigation::{NavigationFuture, RouteNavigation, use_route_navigation};
use std::sync::atomic::{AtomicU8, Ordering};

/// The stylesheet backing every transition. Link it once via
/// [`RouteTransitionStyles`] (or [`RouteTransitionApp`]), or attach it
/// yourself if the app manages its own `document::Link` tags.
///
/// Besides the transition rules, the stylesheet gives `html` and `body`
/// `min-height: 100%` and a background of `--route-transition-bg` (falling
/// back to `--color-bg`, then `#f8f8f8`). The region classes also set layout
/// styles; see each class constant.
pub static ROUTE_TRANSITIONS_CSS: Asset = asset!("/assets/route_transitions.css");

/// Class applied by [`RouteTransitionBaseRegion`].
///
/// The element always has `view-transition-name: base`. It cross-fades in
/// `CrossFade`, switches instantly in `Forward`/`Backward`, and dims under a
/// sheet. It is styled as a full-height flex column
/// (`display: flex; flex-direction: column; min-height: 100dvh`) with an
/// opaque background. A base region that is a direct child of a
/// [`RouteTransitionPageRegion`] is not named.
pub const ROUTE_TRANSITION_BASE_REGION_CLASS: &str = "route-transition-base-region";

/// Class applied by [`RouteTransitionOverlayRegion`] and
/// [`RouteTransitionApp`].
///
/// The element is named `overlay` only during `PresentSheet` and
/// `DismissSheet`, when it rises or falls above the base region. It is styled
/// as a full-height flex column with an opaque background.
pub const ROUTE_TRANSITION_OVERLAY_REGION_CLASS: &str = "route-transition-overlay-region";

/// Class applied by [`RouteTransitionSegmentRegion`].
///
/// The element is named `segment` only during `Forward` and `Backward`, when
/// it slides the full width of its own box as a filmstrip on both platforms.
/// Inside a [`RouteTransitionPageRegion`] it is not named.
pub const ROUTE_TRANSITION_SEGMENT_REGION_CLASS: &str = "route-transition-segment-region";

/// Class applied by [`RouteTransitionPageRegion`].
///
/// The element is named `page` during `Forward`, `Backward`, `PresentSheet`,
/// and `DismissSheet`. It slides with platform motion for the first two and
/// dims under a sheet for the others. It is styled as a viewport-height flex
/// column (`height: 100dvh; overflow: hidden`) with an opaque background.
pub const ROUTE_TRANSITION_PAGE_REGION_CLASS: &str = "route-transition-page-region";

/// Class applied by [`RouteTransitionPersistentRegion`].
///
/// The element is always named `persistent` and never animates. It paints
/// above every other snapshot, a rising or falling sheet included, so chrome
/// a sheet should cover must not carry it. If only one of the two
/// routes renders it, it fades in or out instead. The stylesheet applies no
/// layout to it. Libraries that only want this behavior at some breakpoints
/// can set `view-transition-name: persistent` themselves instead of using the
/// class.
pub const ROUTE_TRANSITION_PERSISTENT_REGION_CLASS: &str = "route-transition-persistent-region";

/// Class for a shell around a [`RouteTransitionPageRegion`] that holds chrome a
/// sheet should cover, such as a phone's bottom tab bar.
///
/// The page slides by itself for `Forward` and `Backward`, so chrome beside
/// it stays still. But under a routed sheet only the named page stays on
/// screen (it dims, and scales on iOS) while the rest of the old route is
/// hidden, so a tab bar beside the page vanished the moment a sheet started to
/// rise. During sheet transitions a frame whose direct child is the page is
/// captured as the page instead, tab bar included.
///
/// A frame with persistent chrome among its direct children (a desktop rail)
/// is left alone: the rail is already captured on its own, and the page is the
/// part to dim beside it. Apply the class to the shell unconditionally, or
/// render a [`RouteTransitionPageFrame`]; g3-ui's `TabLayout` carries the class.
pub const ROUTE_TRANSITION_PAGE_FRAME_CLASS: &str = "route-transition-page-frame";

fn merge_transition_class(base: &'static str, extra: Option<&str>) -> String {
    match extra {
        Some(extra) if !extra.is_empty() => format!("{base} {extra}"),
        _ => base.to_string(),
    }
}

/// Content that stays in place during navigation and dims underneath a
/// presented sheet: typically an ordinary page's shell, including a tab bar.
///
/// Render one in every non-sheet route. Sheet routes must not render one,
/// or the sheet's content is captured here instead of rising with the
/// overlay. See [What moves](crate#what-moves).
///
/// `class` is appended to [`ROUTE_TRANSITION_BASE_REGION_CLASS`].
#[component]
pub fn RouteTransitionBaseRegion(children: Element, class: Option<String>) -> Element {
    let class = merge_transition_class(ROUTE_TRANSITION_BASE_REGION_CLASS, class.as_deref());
    let route = rendered_route();

    rsx! {
        div { class, "data-route-transition-route": route, {children} }
    }
}

/// The route a region renders, published as `data-route-transition-route` so
/// the navigate script can recognise the destination when it lands (see
/// `dxRouteTransitionRouteRendered`). Reading it re-renders the region on
/// every route change; outside a router there is none.
fn rendered_route() -> Option<String> {
    try_router().map(|router| router.full_route_string())
}

/// Content that rises over the base region for `PresentSheet` and falls away
/// for `DismissSheet`.
///
/// [`RouteTransitionApp`] already provides one around the whole app, which is
/// what most applications want. Use this component directly only when the
/// app shell is assembled from [`RouteTransitionStyles`] by hand. Render at
/// most one at a time.
///
/// `class` is appended to [`ROUTE_TRANSITION_OVERLAY_REGION_CLASS`].
#[component]
pub fn RouteTransitionOverlayRegion(children: Element, class: Option<String>) -> Element {
    let class = merge_transition_class(ROUTE_TRANSITION_OVERLAY_REGION_CLASS, class.as_deref());

    rsx! {
        div { class, {children} }
    }
}

/// Content that slides by itself for `Forward` and `Backward`, such as the
/// body of a segmented control under a fixed header.
///
/// Both the outgoing and incoming segments travel the full width of the box
/// together, clipped to it. This is the same on iOS and Material. Everything
/// outside the segment switches instantly. A segment inside a
/// [`RouteTransitionPageRegion`] does not move by itself, because the page moves
/// instead.
///
/// `class` is appended to [`ROUTE_TRANSITION_SEGMENT_REGION_CLASS`].
#[component]
pub fn RouteTransitionSegmentRegion(children: Element, class: Option<String>) -> Element {
    let class = merge_transition_class(ROUTE_TRANSITION_SEGMENT_REGION_CLASS, class.as_deref());

    rsx! {
        div { class, {children} }
    }
}

/// One routed page, captured as a single viewport-sized image for `Forward`
/// and `Backward` (platform push/pop motion) and dimmed under sheets.
///
/// This is the region that makes stack navigation visible. Place it inside
/// the page's [`RouteTransitionBaseRegion`], around the header and body, and
/// leave persistent chrome such as a tab bar outside it so that chrome stays
/// still. Segments and direct-child base regions inside the page are
/// suppressed so the page moves as one piece.
///
/// `class` is appended to [`ROUTE_TRANSITION_PAGE_REGION_CLASS`].
#[component]
pub fn RouteTransitionPageRegion(children: Element, class: Option<String>) -> Element {
    let class = merge_transition_class(ROUTE_TRANSITION_PAGE_REGION_CLASS, class.as_deref());
    let route = rendered_route();

    rsx! {
        div { class, "data-route-transition-route": route, {children} }
    }
}

/// Chrome that stays exactly where it is during every transition, such as a
/// desktop navigation rail beside the page.
///
/// It is captured on its own and painted above every other snapshot, so it
/// doesn't slide with the page, dim under a sheet, or get covered by one. Chrome
/// a sheet should cover, such as a phone's bottom tab bar, belongs in a
/// [`ROUTE_TRANSITION_PAGE_FRAME_CLASS`] shell instead. For it to stay still,
/// the routes on both sides of a transition must render it in the same place,
/// including sheet routes. If only one side renders it, it fades. Render at
/// most one at a time.
///
/// `class` is appended to [`ROUTE_TRANSITION_PERSISTENT_REGION_CLASS`].
#[component]
pub fn RouteTransitionPersistentRegion(children: Element, class: Option<String>) -> Element {
    let class = merge_transition_class(ROUTE_TRANSITION_PERSISTENT_REGION_CLASS, class.as_deref());

    rsx! {
        div { class, {children} }
    }
}

/// A shell around a [`RouteTransitionPageRegion`] and the chrome a sheet should
/// cover, such as a phone's bottom tab bar.
///
/// The page still slides by itself for `Forward` and `Backward`, while the
/// chrome beside it stays still. Under a routed sheet the whole frame dims
/// (and scales on iOS) as the page, so the tab bar stays under the rising
/// sheet instead of vanishing. Make the page a direct child. A frame with a
/// [`RouteTransitionPersistentRegion`] among its direct children is left
/// alone, and only the page dims beside it. See
/// [`ROUTE_TRANSITION_PAGE_FRAME_CLASS`].
///
/// `class` is appended to [`ROUTE_TRANSITION_PAGE_FRAME_CLASS`].
#[component]
pub fn RouteTransitionPageFrame(children: Element, class: Option<String>) -> Element {
    let class = merge_transition_class(ROUTE_TRANSITION_PAGE_FRAME_CLASS, class.as_deref());

    rsx! {
        div { class, {children} }
    }
}

/// A semantic navigation event chosen by [`RouteTransitions::transition_to`]
/// or [`RouteTransitions::transition_back`].
///
/// The variant says *what happened* (drill in, present a sheet, and so on).
/// The stylesheet decides how it looks for the current [`Platform`], and
/// which regions move is described in [What moves](crate#what-moves). While a
/// transition runs, [`data_value`](Self::data_value) is published on `<html>`
/// as `data-route-transition`.
///
/// Directions are physical. `Forward` always brings the new page in from the
/// right, including in right-to-left documents.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum NavigationTransition {
    /// No View Transition: the route changes immediately. The derive returns
    /// this for identical routes, equal peer `order`s, and same-variant
    /// `history = replace` updates.
    Instant,
    /// A quick cross-dissolve of the root and base region, the same on both
    /// platforms. This is what unrelated routes get.
    #[default]
    CrossFade,
    /// Drill in: the new page enters from the right. On iOS it slides over the
    /// old page, which shifts 30% left and dims (UINavigationController push).
    /// On Material both pages move 30px with a fade-through (Shared Axis X).
    /// A standalone segment slides full-width on both platforms.
    Forward,
    /// Drill out: the exact reverse of [`Forward`](Self::Forward).
    Backward,
    /// A routed sheet rises from the bottom over the current page, which dims
    /// in place. On iOS the page also scales down and rounds its corners. On
    /// Material the sheet moves 20% while fading in.
    PresentSheet,
    /// The sheet falls away to reveal the page beneath: the reverse of
    /// [`PresentSheet`](Self::PresentSheet).
    DismissSheet,
}

impl NavigationTransition {
    /// The `data-route-transition` attribute value the stylesheet keys on:
    /// `cross-fade`, `forward`, `backward`, `present-sheet`, or
    /// `dismiss-sheet`. `Instant` is `instant`, though no transition runs to
    /// publish it.
    pub fn data_value(self) -> &'static str {
        match self {
            NavigationTransition::Instant => "instant",
            NavigationTransition::CrossFade => "cross-fade",
            NavigationTransition::Forward => "forward",
            NavigationTransition::Backward => "backward",
            NavigationTransition::PresentSheet => "present-sheet",
            NavigationTransition::DismissSheet => "dismiss-sheet",
        }
    }
}

/// Platform styling mode for the transition stylesheet - mirrors the
/// iOS-vs-Material split app component libraries (e.g. Ionic, g3-ui) already
/// use for widget styling, so the same signal can drive both.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Platform {
    /// UINavigationController/UIKit-flavored motion: parallax push where the
    /// outgoing page slides back and dims rather than leaving the screen,
    /// page-sheet presentation, quick cross-dissolves.
    Ios,
    /// Material Design 3 motion: shared-axis slides, quick cross-dissolves,
    /// and bottom sheets with a scrim.
    Material,
}

impl Platform {
    /// The `data-route-transition-platform` attribute value the stylesheet
    /// keys on.
    pub fn data_value(self) -> &'static str {
        match self {
            Platform::Ios => "ios",
            Platform::Material => "material",
        }
    }
}

/// The platform set by [`set_platform`]: `0` until it is called, then `1` for
/// iOS or `2` for Material. Process-wide, so a platform set on one thread
/// applies to navigation started on another.
static GLOBAL_PLATFORM: AtomicU8 = AtomicU8::new(0);

/// Explicitly set the platform used to pick a transition's visual style.
/// Call this once at startup and again whenever the app's platform mode
/// changes (e.g. a user-facing iOS/Material style toggle).
pub fn set_platform(platform: Platform) {
    let value = match platform {
        Platform::Ios => 1,
        Platform::Material => 2,
    };
    GLOBAL_PLATFORM.store(value, Ordering::Relaxed);
}

/// The platform currently used to style transitions. Falls back to
/// compile-time/runtime auto-detection if [`set_platform`] was never called.
pub fn platform() -> Platform {
    match GLOBAL_PLATFORM.load(Ordering::Relaxed) {
        1 => Platform::Ios,
        2 => Platform::Material,
        _ => detect_platform(),
    }
}

/// Detect a reasonable default platform from `cfg(target_os)` (native
/// mobile builds) or, on wasm, from the user agent.
pub fn detect_platform() -> Platform {
    #[cfg(target_os = "ios")]
    {
        Platform::Ios
    }

    #[cfg(target_os = "android")]
    {
        Platform::Material
    }

    #[cfg(all(
        target_arch = "wasm32",
        not(target_os = "ios"),
        not(target_os = "android")
    ))]
    {
        detect_platform_web()
    }

    #[cfg(not(any(target_os = "ios", target_os = "android", target_arch = "wasm32")))]
    {
        Platform::Material
    }
}

#[cfg(target_arch = "wasm32")]
fn detect_platform_web() -> Platform {
    let Some(window) = web_sys::window() else {
        return Platform::Material;
    };
    let navigator = window.navigator();
    let user_agent = navigator.user_agent().unwrap_or_default().to_lowercase();
    let platform = navigator.platform().unwrap_or_default().to_lowercase();
    let max_touch_points = navigator.max_touch_points();
    let is_iphone_or_ipod = user_agent.contains("iphone") || user_agent.contains("ipod");
    let is_ipad = user_agent.contains("ipad")
        || (platform.contains("mac") && max_touch_points > 1 && user_agent.contains("safari"));
    if is_iphone_or_ipod || is_ipad {
        Platform::Ios
    } else {
        Platform::Material
    }
}

/// The navigation role a route declares with `#[transition(layer = ...)]`.
///
/// Code generated by the [`RouteTransitions` derive](derive@RouteTransitions)
/// uses the layer to pick transitions. It does not choose which DOM element
/// moves; snapshot regions do that. See the derive documentation for the rules
/// each layer takes part in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RouteTransitionLayer {
    /// `layer = plain`: an ordinary page with no stack or sheet role. This is
    /// the default.
    #[default]
    Plain,
    /// `layer = sheet`: presented over the previous page with `PresentSheet`
    /// and removed with `DismissSheet`.
    Sheet,
    /// `layer = stack_root`: the root of a navigation stack, such as a
    /// bottom-tab destination. Moving to a `StackPage` is `Forward`.
    StackRoot,
    /// `layer = stack_page`: a full-screen page above a stack root. Moving to
    /// a `StackRoot` and Back are both `Backward`.
    StackPage,
}

/// Decides which [`NavigationTransition`] runs between two routes and how
/// history is written.
///
/// Usually generated by the [`RouteTransitions` derive](derive@RouteTransitions),
/// whose documentation lists the exact rules. Implement it by hand when the
/// choice depends on route data the derive cannot express.
pub trait RouteTransitions: PartialEq {
    /// The transition for [`animated_navigate`] from `self` to `next`.
    ///
    /// Returning [`NavigationTransition::Instant`] changes the route without a
    /// View Transition.
    fn transition_to(&self, next: &Self) -> NavigationTransition;

    /// Whether [`animated_navigate`] from `self` to `next` replaces the current
    /// history entry instead of pushing a new one.
    ///
    /// The derive returns `true` for matching `history = replace` rules and
    /// for `handoff_from` sources. The default always pushes.
    fn replaces_history(&self, _next: &Self) -> bool {
        false
    }

    /// The transition for [`try_animated_back`] and
    /// [`animated_back_or_navigate`] when leaving `self`.
    ///
    /// No destination is passed, because the router does not reveal the
    /// previous entry until after the old page has been captured. The derive
    /// uses only `self`'s layer: `DismissSheet` for a sheet, `Backward` for a
    /// stack page, and `CrossFade` otherwise. The default is `CrossFade`.
    fn transition_back(&self) -> NavigationTransition {
        NavigationTransition::CrossFade
    }
}

/// Links [`ROUTE_TRANSITIONS_CSS`] and renders its children unchanged.
///
/// Use it when building the app shell from
/// [`RouteTransitionOverlayRegion`] by hand. Otherwise use
/// [`RouteTransitionApp`], which includes it. It provides no context.
#[component]
pub fn RouteTransitionStyles(children: Element) -> Element {
    // Started here so the first navigation already knows when its tap was.
    #[cfg(feature = "timing")]
    use_hook(timing::listen);

    rsx! {
        document::Link { rel: "stylesheet", href: ROUTE_TRANSITIONS_CSS }
        {children}
    }
}

/// The app-level wrapper: links the stylesheet and wraps its children in an
/// overlay region (the part that rises and falls for sheets). Place
/// `Router::<Route> {}` inside it.
///
/// On its own this only produces visible cross-fades. Pages also need a
/// [`RouteTransitionBaseRegion`] and a [`RouteTransitionPageRegion`] (or
/// [`RouteTransitionSegmentRegion`]) for stack and sheet motion; see
/// [What moves](crate#what-moves).
///
/// `class` is appended to [`ROUTE_TRANSITION_OVERLAY_REGION_CLASS`].
#[component]
pub fn RouteTransitionApp(children: Element, class: Option<String>) -> Element {
    let class = merge_transition_class(ROUTE_TRANSITION_OVERLAY_REGION_CLASS, class.as_deref());

    rsx! {
        RouteTransitionStyles {
            div { class, {children} }
        }
    }
}

/// Placeholders substituted before the script is evaluated.
///
/// These used to arrive over the eval channel, which cost two round trips
/// between wasm and JS before the transition could start — dead time between
/// the tap and the first frame of the animation. Both values are known on the
/// Rust side already, so they are written into the script instead. The
/// animation and platform come from fixed enums, so there is nothing to escape;
/// the route paths are written as escaped string literals, placeholder quotes
/// included.
const ANIMATION_PLACEHOLDER: &str = "__DX_ROUTE_TRANSITION_ANIMATION__";

const PLATFORM_PLACEHOLDER: &str = "__DX_ROUTE_TRANSITION_PLATFORM__";

const FROM_PLACEHOLDER: &str = "\"__DX_ROUTE_TRANSITION_FROM__\"";

const TO_PLACEHOLDER: &str = "\"__DX_ROUTE_TRANSITION_TO__\"";

const SURFACE_SELECTOR_PLACEHOLDER: &str = "\"__DX_ROUTE_TRANSITION_SURFACE_SELECTOR__\"";

/// `true` with the `timing` feature, so the script reports its timings.
const TIMING_PLACEHOLDER: &str = "__DX_ROUTE_TRANSITION_TIMING__";

/// The selector the script reads the app's surface color from, built from the
/// class constants so the two cannot drift apart.
fn surface_selector() -> String {
    format!(".{ROUTE_TRANSITION_PAGE_REGION_CLASS}, .{ROUTE_TRANSITION_BASE_REGION_CLASS}")
}

const VIEW_TRANSITION_NAVIGATE: &str = r#"
const animation = "__DX_ROUTE_TRANSITION_ANIMATION__";
const platform = "__DX_ROUTE_TRANSITION_PLATFORM__";
// The route being left, and the one being entered when it is known. Back does
// not know its destination until the router has popped, so it leaves `to`
// empty. Published on <html> so app CSS can scope snapshot naming to the routes
// involved - one sheet opening can want an element lifted that another does not.
const from = "__DX_ROUTE_TRANSITION_FROM__";
const to = "__DX_ROUTE_TRANSITION_TO__";
// The regions whose background is the app's surface, page first.
const surfaceSelector = "__DX_ROUTE_TRANSITION_SURFACE_SELECTOR__";
const prefersReducedMotion = window.matchMedia?.("(prefers-reduced-motion: reduce)")?.matches ?? false;

// When each phase of this navigation happened, and how it went. With the
// `timing` feature they are reported once the navigation ends.
const timing = __DX_ROUTE_TRANSITION_TIMING__;
const times = { script: performance.now() };
const mark = (phase) => {
    times[phase] = performance.now();
};
const details = { outcome: "animated", rendered: null, edits: null, frames: null };

// View-transition snapshots are painted in a document-level pseudo tree. They
// do not inherit a theme that is scoped to an app shell, and they are not
// clipped by an embedded shell's rounded/overflow-hidden ancestor. Capture the
// resolved paint values for both routes and publish them on <html>, where the
// pseudo tree can inherit them.
const dxRouteTransitionOpaqueBackground = (element) => {
    if (!element) return null;
    const color = window.getComputedStyle(element).backgroundColor;
    return color && color !== "transparent" && color !== "rgba(0, 0, 0, 0)" ? color : null;
};
const dxRouteTransitionSurfaceBackground = () => {
    const root = document.documentElement;
    const surface = document.querySelector(surfaceSelector);
    return dxRouteTransitionOpaqueBackground(surface)
        ?? dxRouteTransitionOpaqueBackground(document.body)
        ?? dxRouteTransitionOpaqueBackground(root)
        ?? "Canvas";
};
const dxRouteTransitionPaintContext = () => {
    const root = document.documentElement;
    const surface = document.querySelector(surfaceSelector);
    const surfaceBackground = dxRouteTransitionSurfaceBackground();
    const documentBackground = dxRouteTransitionOpaqueBackground(document.body)
        ?? dxRouteTransitionOpaqueBackground(root)
        ?? surfaceBackground;

    let clipRadius = "0px";
    for (let current = surface; current && current !== document.body; current = current.parentElement) {
        const style = window.getComputedStyle(current);
        const clips = [style.overflow, style.overflowX, style.overflowY]
            .some((value) => value === "hidden" || value === "clip");
        const radius = style.borderTopLeftRadius;
        if (clips && radius && radius !== "0px") {
            clipRadius = radius;
            break;
        }
    }

    root.style.setProperty("--route-transition-surface-bg", surfaceBackground);
    // A page may paint images over its color: gradients, a pattern, a drawing.
    const surfaceStyle = surface && window.getComputedStyle(surface);
    if (surfaceStyle && surfaceStyle.backgroundImage !== "none") {
        for (const part of ["image", "position", "size", "repeat"]) {
            root.style.setProperty(
                `--route-transition-surface-${part}`,
                surfaceStyle.getPropertyValue(`background-${part}`),
            );
        }
    }
    root.style.setProperty("--route-transition-document-bg", documentBackground);
    root.style.setProperty("--route-transition-clip-radius", clipRadius);
};
const dxRouteTransitionIncomingPaintContext = () => {
    document.documentElement.style.setProperty(
        "--route-transition-incoming-surface-bg",
        dxRouteTransitionSurfaceBackground(),
    );
};
// How long a navigation waits for the browser to capture the old page before
// giving up on the animation. A painted page captures within a frame or two.
const UNPAINTED_PAGE_MS = 1000;

// Resolves once the router has replaced the page, or after a ceiling if it
// renders something indistinguishable.
//
// This must be started *before* the route is asked for, so the observer is
// already live when the update lands. Starting it afterwards meant the mutation
// had usually already happened, leaving nothing to observe and the ceiling as
// the de facto wait — measured at a flat ~133ms of doing nothing after the new
// route was on screen, on every navigation.
//
// There is deliberately no requestAnimationFrame fallback: rendering is paused
// inside a view transition's update callback, so frames do not tick and it
// could never fire.
//
// `done` resolves with what ended the wait: "structure", "text", or "ceiling".
// Structure and text count, but not attributes: an attribute tick from a
// progress bar is not the route arriving. Text has to count, because a route
// that keeps the same structure, such as one details page to the next, changes
// only text and would otherwise always wait out the ceiling.
//
// Given the native interpreter, only a batch of Dioxus edits applied after
// `acknowledged()` counts, and the ceiling starts then. Rust acknowledges the
// request before it renders the route and sends edits on a channel of their
// own, so the first batch applied after the acknowledgement is the route, and
// any batch applied before it comes from an earlier render: usually the tap's
// own, a pressed button or a player picking up the tapped video. Changes made
// by the page's own scripts, such as a pull-to-refresh label, never count.
// Counting either kind captured the old page as the new one, and Chrome then
// skips the transition when the route lands under it. Because only the route
// can end the wait, its ceiling is longer: a slow route waits a moment more
// rather than animating the wrong page.
//
// On the web the route renders in the same turn as the acknowledgement and is
// observed before it, so any change after the request counts.
//
// The acknowledgement and the edits travel separately, though, and natively
// the edits can win: on Android the acknowledgement goes through a busy UI
// thread. The route's batch then lands first, is not counted, and the wait
// sits out the whole ceiling. So the destination is also recognised by name:
// page and base regions publish the route they render as
// `data-route-transition-route`, and once one names `to` the route has
// arrived, before the acknowledgement or after it. No earlier batch can name
// it, since the router has not changed yet. Back has no `to`, and a route
// without a region (a sheet) is not named; both keep the rules above.
const ROUTE_CEILING_MS = 120;
const NATIVE_ROUTE_CEILING_MS = 300;
const dxRouteTransitionRouteRendered = (interpreter) => {
    const native = typeof interpreter?.run_from_bytes === "function";
    let settled = false;
    let acked = !native;
    let ceiling = null;
    let resolveDone;
    const done = new Promise((resolve) => {
        resolveDone = resolve;
    });
    const how = (records) => records.some((record) => record.type === "childList") ? "structure" : "text";
    const arrived = () => {
        if (!to) return false;
        for (const region of document.querySelectorAll("[data-route-transition-route]")) {
            if (region.getAttribute("data-route-transition-route") === to) return true;
        }
        return false;
    };
    const apply = native ? interpreter.run_from_bytes : null;
    const observedApply = function (bytes) {
        if (settled) return apply.call(this, bytes);
        // Whatever is pending was changed by something other than this batch.
        observer?.takeRecords?.();
        const result = apply.call(this, bytes);
        const records = observer?.takeRecords?.() ?? [];
        if (arrived()) finish("route");
        else if (acked && records.length > 0) finish(how(records));
        return result;
    };
    const finish = (reason) => {
        if (settled) return;
        settled = true;
        window.clearTimeout(ceiling);
        observer?.disconnect?.();
        if (native && interpreter.run_from_bytes === observedApply) {
            interpreter.run_from_bytes = apply;
        }
        resolveDone(reason);
    };
    const observer = typeof MutationObserver === "undefined"
        ? null
        : new MutationObserver((records) => {
            if (!native) finish(how(records));
        });
    observer?.observe?.(document.body ?? document.documentElement, {
        childList: true,
        characterData: true,
        subtree: true,
    });
    if (native) interpreter.run_from_bytes = observedApply;
    const startCeiling = () => {
        ceiling = window.setTimeout(() => finish("ceiling"), native ? NATIVE_ROUTE_CEILING_MS : ROUTE_CEILING_MS);
    };
    if (acked) startCeiling();
    if (!observer) finish("ceiling");
    return {
        done,
        acknowledged() {
            if (acked) return;
            acked = true;
            // The route's batch may already have landed.
            if (arrived()) {
                finish("route");
                return;
            }
            startCeiling();
        },
    };
};

// Dioxus's native interpreter applies DOM edits on the next animation frame
// unless it is in `headless` mode, where it applies them as they arrive. Frames
// do not tick inside a view transition's update callback, so with frame-timed
// edits the new route cannot reach the DOM while the callback waits for it: the
// navigation sits out the full ceiling, then captures the old page as the new
// one. While the callback runs, the interpreter applies edits as they arrive.
//
// Only Linux desktop needs this (Dioxus 0.7.9, and still at 0.8.0-alpha.3).
// Everywhere else the window is created hidden and shown once the page loads,
// and the interpreter reads that first hidden state as headless and keeps it,
// so it already applies edits as they arrive and is left alone here.
//
// This reaches into the interpreter's `NativeInterpreter` (`headless`,
// `queuedBytes`, `rafEdits`, `flushQueuedBytes`, `markEditsFinished`, and the
// generated `run_from_bytes`), which has kept that shape from 0.7.9 to
// 0.8.0-alpha.3, so every piece is checked first. The web renderer applies
// edits directly and has none of it.
const editsKey = Symbol.for("g3-route-transitions.edits");
// Desktop and mobile Dioxus: edits arrive over a channel of their own.
const native = typeof window.interpreter?.rafEdits === "function";
const dxRouteTransitionApplyEditsNow = () => {
    const interpreter = window.interpreter;
    if (
        typeof interpreter?.headless !== "boolean"
        || typeof interpreter.rafEdits !== "function"
        || typeof interpreter.flushQueuedBytes !== "function"
        || typeof interpreter.markEditsFinished !== "function"
        || !Array.isArray(interpreter.queuedBytes)
    ) {
        return null;
    }
    // Already applying edits as they arrive, and not because a running
    // navigation switched it: nothing to do.
    if (interpreter.headless && !window[editsKey]) return null;
    // Overlapping navigations share the switch; the last one out restores it.
    const state = window[editsKey] ?? { depth: 0, headless: interpreter.headless };
    window[editsKey] = state;
    state.depth += 1;
    interpreter.headless = true;

    // A batch that arrived after the old page was captured is still waiting
    // for its frame, and the renderer sends nothing more, the route included,
    // until that batch is acknowledged. Apply and acknowledge it now. Its frame
    // acknowledges it again later, so that many acknowledgements are dropped,
    // keeping the renderer's count of applied batches true.
    const waiting = interpreter.queuedBytes.length;
    if (waiting > 0) {
        interpreter.flushQueuedBytes();
        const acknowledge = interpreter.markEditsFinished;
        for (let batch = 0; batch < waiting; batch += 1) acknowledge.call(interpreter);
        let owed = waiting;
        interpreter.markEditsFinished = function () {
            owed -= 1;
            if (owed <= 0) interpreter.markEditsFinished = acknowledge;
        };
    }
    return {
        waiting,
        restore() {
            state.depth -= 1;
            if (state.depth > 0) return;
            interpreter.headless = state.headless;
            if (window[editsKey] === state) delete window[editsKey];
        },
    };
};

// Counts the frames drawn while the animation runs, and the longest gap
// between two of them, which is what a stutter is. Started only once the
// animation is running: frames do not tick before then.
const dxRouteTransitionSampleFrames = () => {
    let running = true;
    let last = null;
    let count = 0;
    let longest = 0;
    const tick = (now) => {
        if (!running) return;
        if (last != null) longest = Math.max(longest, now - last);
        last = now;
        count += 1;
        window.requestAnimationFrame(tick);
    };
    window.requestAnimationFrame(tick);
    return () => {
        running = false;
        return { count, longest };
    };
};

// Reports this navigation's timings to the listener the `timing` feature
// starts, and to the browser's performance timeline.
const dxRouteTransitionReportTiming = () => {
    const reporter = window[Symbol.for("g3-route-transitions.timing")];
    // The latest tap or key press, if recent enough to have started this.
    const lastInput = reporter?.lastInput?.();
    const input = lastInput != null && times.script - lastInput >= 0 && times.script - lastInput < 2000
        ? lastInput
        : null;
    const phases = [
        ["input to script", input, times.script],
        ["old page captured", times.start, times.capture],
        ["route acknowledged", times.capture, times.ack],
        [`route rendered (${details.rendered})`, times.capture, times.rendered],
        ["new page captured", times.rendered, times.ready],
        [input != null ? "input to motion" : "script to motion", input ?? times.script, times.ready],
        ["animation", times.ready, times.finished],
    ].filter(([, start, end]) => start != null && end != null);
    for (const [name, start, end] of phases) {
        try {
            performance.measure(`route transition: ${name}`, { start, end });
        } catch (_) {
        }
    }
    const parts = phases.map(([name, start, end]) => `${name} ${Math.round(end - start)}ms`);
    if (details.frames && times.ready != null && times.finished != null) {
        const seconds = (times.finished - times.ready) / 1000;
        const fps = seconds > 0 ? Math.round(details.frames.count / seconds) : 0;
        parts.push(
            `${details.frames.count} frames (${fps} fps), longest frame ${Math.round(details.frames.longest)}ms`,
        );
    }
    if (details.edits) parts.push(details.edits);
    const route = `${from} -> ${to || "back"}`;
    const phaseList = parts.length > 0 ? `; ${parts.join(", ")}` : "";
    reporter?.report?.(`${animation} ${route} (${platform}): ${details.outcome}${phaseList}`);
};

// A navigation that starts while another is running skips the older one, whose
// cleanup then runs while the newer one is still waiting to capture the old
// page. The attributes and properties on <html> belong to the newest run, and
// only that run may remove them.
const runKey = Symbol.for("g3-route-transitions.navigation");
const run = {};
window[runKey] = run;

try {
    if (!document.startViewTransition || prefersReducedMotion) {
        details.outcome = prefersReducedMotion ? "instant: reduced motion" : "instant: no View Transitions";
        dioxus.send("navigate");
        dioxus.send("done");
    } else {
        document.documentElement.dataset.routeTransition = animation;
        document.documentElement.dataset.routeTransitionPlatform = platform;
        // Set or cleared, so nothing is inherited from a run this one skipped.
        if (from) document.documentElement.dataset.routeTransitionFrom = from;
        else delete document.documentElement.dataset.routeTransitionFrom;
        if (to) document.documentElement.dataset.routeTransitionTo = to;
        else delete document.documentElement.dataset.routeTransitionTo;
        document.documentElement.style.removeProperty("--route-transition-incoming-surface-bg");
        dxRouteTransitionPaintContext();

        // The outgoing snapshot is taken synchronously inside
        // startViewTransition, so the attributes set above have to reach
        // computed style before that call. Without this flush an element whose
        // `view-transition-name` is granted by those attributes is still
        // unnamed when it is captured, and so gets no group at all.
        //
        // The failure is asymmetric and easy to miss: an overlay entering needs
        // its name only in the *new* state, which is styled later anyway and
        // works, while the same overlay leaving needs it in the old state and
        // silently drops out of the transition.
        void document.documentElement.offsetHeight;

        let updateStarted = false;
        let stopSampling = null;
        mark("start");
        const transition = document.startViewTransition(async () => {
            updateStarted = true;
            mark("capture");
            // Before anything can render: the route's edits must land while
            // this callback waits for them.
            const edits = dxRouteTransitionApplyEditsNow();
            if (edits) {
                details.edits = edits.waiting > 0
                    ? `edits applied on arrival, ${edits.waiting} waiting batch flushed`
                    : "edits applied on arrival";
            }
            try {
                // Watch first, then ask. The router usually renders while the
                // ack is still in flight, so an observer started afterwards has
                // already missed the only mutation it cares about.
                const rendered = dxRouteTransitionRouteRendered(native ? window.interpreter : null);

                dioxus.send("navigate");

                const routeCommit = await dioxus.recv();
                mark("ack");
                if (routeCommit !== "navigated") {
                    throw new Error(`unexpected route transition ack: ${routeCommit}`);
                }
                rendered.acknowledged();

                details.rendered = await rendered.done;
                mark("rendered");
                // A browser Back or Forward returns to a remembered scroll offset.
                // Restored here, so the new snapshot is taken where the page lands.
                window[Symbol.for("g3-route-transitions.browser-history")]?.restoreScroll?.();
                // Dismissal reveals the newly rendered route, not the outgoing
                // sheet. Capture its resolved theme color before the new snapshot
                // is taken so dark pages do not inherit a light sheet backdrop.
                dxRouteTransitionIncomingPaintContext();
            } finally {
                edits?.restore();
            }
        });

        // The old page is captured on the next rendering opportunity, and the
        // update callback, which asks for the route, runs only after that. A
        // page the browser does not paint (a background tab, an occluded
        // window or preview pane) may report itself visible yet never render,
        // so neither happens and the navigation waits forever. Skipping still
        // runs the update callback, so the route changes, just without motion.
        const unpainted = window.setTimeout(() => {
            if (!updateStarted) {
                details.outcome = "skipped: the page never painted";
                transition.skipTransition();
            }
        }, UNPAINTED_PAGE_MS);

        try {
            await transition.ready;
            mark("ready");
            if (timing) stopSampling = dxRouteTransitionSampleFrames();
        } catch (error) {
            // A newer navigation skips this one (AbortError), and duplicate
            // snapshot names abort it (InvalidStateError).
            if (details.outcome === "animated") {
                details.outcome = `skipped: ${error?.name ?? error}`;
            }
        }

        try {
            await transition.finished;
            if (details.outcome === "animated") mark("finished");
        } catch (_) {
        }
        details.frames = stopSampling?.() ?? null;
        window.clearTimeout(unpainted);

        dioxus.send("done");
    }
} catch (error) {
    details.outcome = `failed: ${error?.message ?? error}`;
    dioxus.send("fallback");
} finally {
    if (timing) {
        try {
            dxRouteTransitionReportTiming();
        } catch (_) {
        }
    }
    if (window[runKey] === run) {
        delete window[runKey];
        delete document.documentElement.dataset.routeTransition;
        delete document.documentElement.dataset.routeTransitionPlatform;
        delete document.documentElement.dataset.routeTransitionFrom;
        delete document.documentElement.dataset.routeTransitionTo;
        for (const part of ["bg", "image", "position", "size", "repeat"]) {
            document.documentElement.style.removeProperty(`--route-transition-surface-${part}`);
        }
        document.documentElement.style.removeProperty("--route-transition-incoming-surface-bg");
        document.documentElement.style.removeProperty("--route-transition-document-bg");
        document.documentElement.style.removeProperty("--route-transition-clip-radius");
    }
}
"#;

/// `value` as a double-quoted JavaScript string literal.
///
/// Route paths carry their parameters, which can hold quotes, backslashes or
/// line separators; any of those written raw would end the literal early.
fn js_string_literal(value: &str) -> String {
    let mut literal = String::with_capacity(value.len() + 2);
    literal.push('"');
    for character in value.chars() {
        match character {
            '"' => literal.push_str("\\\""),
            '\\' => literal.push_str("\\\\"),
            '\n' => literal.push_str("\\n"),
            '\r' => literal.push_str("\\r"),
            '\u{2028}' => literal.push_str("\\u2028"),
            '\u{2029}' => literal.push_str("\\u2029"),
            character if character.is_control() => {
                literal.push_str(&format!("\\u{:04x}", character as u32));
            }
            character => literal.push(character),
        }
    }
    literal.push('"');
    literal
}

/// [`VIEW_TRANSITION_NAVIGATE`] with every placeholder filled in.
fn navigate_script(
    animation: NavigationTransition,
    platform: Platform,
    from: &str,
    to: Option<&str>,
) -> String {
    VIEW_TRANSITION_NAVIGATE
        .replace(ANIMATION_PLACEHOLDER, animation.data_value())
        .replace(PLATFORM_PLACEHOLDER, platform.data_value())
        .replace(FROM_PLACEHOLDER, &js_string_literal(from))
        .replace(TO_PLACEHOLDER, &js_string_literal(to.unwrap_or_default()))
        .replace(
            SURFACE_SELECTOR_PLACEHOLDER,
            &js_string_literal(&surface_selector()),
        )
        .replace(
            TIMING_PLACEHOLDER,
            if cfg!(feature = "timing") {
                "true"
            } else {
                "false"
            },
        )
}

/// The `timing` feature: each navigation's phases, logged through `tracing`.
#[cfg(feature = "timing")]
mod timing {
    use dioxus::{
        core::{provide_root_context, spawn_forever},
        document,
        logger::tracing,
        prelude::*,
    };

    /// Provided at the root once the listener runs, so it starts only once.
    #[derive(Clone, Copy)]
    struct Listening;

    /// Start the listener that logs each navigation's report, unless it is
    /// already running.
    ///
    /// It runs at the root because a navigation's own task usually belongs to
    /// a button on the page being left, which is gone by the time the
    /// animation ends and the report is sent.
    pub(crate) fn listen() {
        if try_consume_context::<Listening>().is_some() {
            return;
        }
        provide_root_context(Listening);
        // Resolved here, in the caller's scope: native renderers provide the
        // document below the root, where the task runs, so `eval` there would
        // find none and quietly run nothing.
        let document = document::document();
        spawn_forever(async move {
            let mut listener = document.eval(TIMING_LISTENER.to_string());
            while let Ok(report) = listener.recv::<String>().await {
                tracing::info!(target: "g3_route_transitions", "{report}");
            }
        });
    }

    /// Remembers the latest input, which is usually what started a
    /// navigation, and passes each report to Rust.
    pub(crate) const TIMING_LISTENER: &str = r#"
const key = Symbol.for("g3-route-transitions.timing");
window[key]?.dispose?.();

let lastInput = null;
const onInput = (event) => {
    lastInput = event.timeStamp;
};
const inputs = ["pointerdown", "pointerup", "click", "keydown"];
for (const type of inputs) {
    window.addEventListener(type, onInput, { capture: true, passive: true });
}

let release;
const released = new Promise((resolve) => {
    release = resolve;
});
window[key] = {
    lastInput: () => lastInput,
    report: (line) => dioxus.send(line),
    dispose() {
        for (const type of inputs) window.removeEventListener(type, onInput, { capture: true });
        release();
    },
};
// Native renderers close the channel when the script returns.
await released;
"#;
}

async fn run_animated_navigation(
    animation: NavigationTransition,
    from: &str,
    to: Option<&str>,
    mut navigate: impl FnMut(),
) {
    #[cfg(feature = "timing")]
    timing::listen();
    let script = navigate_script(animation, platform(), from, to);
    let mut transition = eval(&script);
    let mut navigated = false;
    loop {
        match transition.recv::<String>().await.as_deref() {
            Ok("navigate") => {
                if !navigated {
                    navigate();
                    navigated = true;
                }
                _ = transition.send("navigated");
            }
            Ok("done") => break,
            Ok("fallback") | Err(_) => {
                if !navigated {
                    navigate();
                }
                break;
            }
            _ => {}
        }
    }
}

/// Navigate to `route` with the transition chosen by
/// `current.transition_to(&route)`, pushing or replacing history according to
/// `current.replaces_history(&route)`.
///
/// The old page is captured before the router changes, which is why this must
/// be used instead of `navigator().push(...)`. The call does nothing if
/// `route` equals the current route. It changes the route without animation
/// when the transition is [`NavigationTransition::Instant`], the browser lacks
/// View Transitions, or the user prefers reduced motion.
///
/// Call it from an event handler, for example
/// `onclick: move |_| async move { animated_navigate(Route::Home {}).await }`.
/// It must run beneath `Router::<Route>`.
///
/// The future resolves once the animation has finished, but only if the task
/// awaiting it survives that long. An event handler's task belongs to its
/// component, and the component on the page being left is unmounted by the
/// navigation, which drops the task: code after the `.await` in a handler on
/// the old page does not run. Do follow-up work on the destination page, or
/// in a task owned by a component that stays mounted.
pub async fn animated_navigate<Route>(route: Route)
where
    Route: Routable + RouteTransitions,
{
    let current_route = router().current::<Route>();
    let animation = current_route.transition_to(&route);
    navigate_from(current_route, route, animation).await;
}

/// Navigate to `route` with `animation` instead of the one the route rules
/// choose, still pushing or replacing history by
/// `current.replaces_history(&route)`.
///
/// This is for UI state encoded in a route whose visual relationship only the
/// caller knows, such as a filter the route rules deliberately treat as
/// [`NavigationTransition::Instant`] but one control slides between. Otherwise it
/// behaves exactly like [`animated_navigate`], including doing nothing when
/// `route` is current. It must run beneath `Router::<Route>`.
pub async fn animated_navigate_with<Route>(route: Route, animation: NavigationTransition)
where
    Route: Routable + RouteTransitions,
{
    navigate_from(router().current::<Route>(), route, animation).await;
}

/// The shared body of [`animated_navigate`] and [`animated_navigate_with`].
async fn navigate_from<Route>(current_route: Route, route: Route, animation: NavigationTransition)
where
    Route: Routable + RouteTransitions,
{
    if current_route == route {
        return;
    }
    let replace = current_route.replaces_history(&route);
    let navigator = navigator();
    let from = current_route.to_string();
    let route = route.to_string();
    let commit = || {
        if replace {
            _ = navigator.replace(route.clone());
        } else {
            _ = navigator.push(route.clone());
        }
    };
    if animation == NavigationTransition::Instant {
        commit();
        return;
    }
    // A Back started before the route changes waits for it (see
    // `try_animated_back`).
    let mut pending = pending::PendingRouteChange::start();
    run_animated_navigation(animation, &from, Some(&route), || {
        commit();
        pending.finish();
    })
    .await;
}

/// Whether there is an entry to go back to.
///
/// Dioxus's web history always says yes, since the history API cannot tell. A page
/// opened from a link in a tab of its own would then have a Back button that does
/// nothing, and a hosted app would hold Back at its first page instead of closing.
fn can_go_back(navigator: &dioxus::router::Navigator) -> bool {
    #[cfg(target_arch = "wasm32")]
    if let Some(answer) = browser::can_go_back() {
        return answer;
    }
    navigator.can_go_back()
}

/// Whether an entry behind this one shows another page. An open or closed g3-ui
/// sheet leaves an entry at its page's own address, which is no page to go back to.
fn page_behind() -> bool {
    #[cfg(target_arch = "wasm32")]
    if let Some(answer) = browser::page_behind() {
        return answer;
    }
    true
}

/// What the browser knows about its history. The Navigation API lists the app's own
/// entries only, so a page reached from another site has nothing behind it either.
#[cfg(target_arch = "wasm32")]
mod browser {
    use web_sys::js_sys::{Array, Function, Reflect};
    use web_sys::wasm_bindgen::{JsCast, JsValue};

    fn get(target: &JsValue, name: &str) -> Option<JsValue> {
        let value = Reflect::get(target, &name.into()).ok()?;
        (!value.is_undefined() && !value.is_null()).then_some(value)
    }

    fn navigation() -> Option<JsValue> {
        get(&web_sys::window()?.into(), "navigation")
    }

    /// `None` where only the length of the history is known, and it is not one.
    pub(super) fn can_go_back() -> Option<bool> {
        if let Some(navigation) = navigation() {
            return get(&navigation, "canGoBack")?.as_bool();
        }
        let history = get(&web_sys::window()?.into(), "history")?;
        (get(&history, "length")?.as_f64()? <= 1.0).then_some(false)
    }

    pub(super) fn page_behind() -> Option<bool> {
        let navigation = navigation()?;
        let current = get(&navigation, "currentEntry")?;
        let (here, url) = (get(&current, "index")?.as_f64()?, get(&current, "url")?);
        let entries: Function = get(&navigation, "entries")?.dyn_into().ok()?;
        let entries = Array::from(&entries.call0(&navigation).ok()?);
        Some(
            entries
                .iter()
                .take(here as usize)
                .any(|entry| get(&entry, "url").is_some_and(|behind| behind != url)),
        )
    }
}

/// Pop real router history with `current.transition_back()`.
///
/// Calling `navigator().go_back()` directly changes the route before the old
/// page can be captured. This helper captures it first, then pops.
///
/// Returns `false` without doing anything when there is no previous entry, so
/// callers such as platform Back handlers can keep their own root behavior.
/// It must run beneath `Router::<Route>`, and its future is dropped with the
/// calling component just as [`animated_navigate`]'s is.
///
/// Called while an animated forward navigation is still capturing the old
/// page, it first waits for that navigation to change the route, then goes
/// back from the page it arrived at: the same place a Back pressed a moment
/// later would reach, whichever finishes first.
pub async fn try_animated_back<Route>() -> bool
where
    Route: Routable + RouteTransitions,
{
    pending::route_changes_landed().await;
    let navigator = navigator();
    if !can_go_back(&navigator) {
        return false;
    }
    let current_route = router().current::<Route>();
    let animation = current_route.transition_back();
    if animation == NavigationTransition::Instant {
        navigator.go_back();
        return true;
    }
    let from = current_route.to_string();
    run_animated_navigation(animation, &from, None, || navigator.go_back()).await;
    true
}

/// Pop real router history like [`try_animated_back`], or, when there is no
/// page of the app behind this one (after a deep link, or on a page opened from
/// another site), navigate to `fallback` with [`animated_navigate`].
///
/// Use this for visible Back buttons. When falling back, the transition comes
/// from the forward rules (`current.transition_to(&fallback)`), so a stack
/// page returning to its root still animates `Backward`. It must run beneath
/// `Router::<Route>`.
pub async fn animated_back_or_navigate<Route>(fallback: Route)
where
    Route: Routable + RouteTransitions,
{
    if !back_to_page::<Route>().await {
        animated_navigate(fallback).await;
    }
}

/// [`try_animated_back`] for a visible Back button, which must always lead away from
/// its page: `false` too when only entries of this same page are behind it.
pub(crate) async fn back_to_page<Route>() -> bool
where
    Route: Routable + RouteTransitions,
{
    pending::route_changes_landed().await;
    page_behind() && try_animated_back::<Route>().await
}

/// False until the transition that brought this component in has finished,
/// then true. Call it in the page, or in a list on it.
///
/// A navigation animates only once the new page has rendered, because the
/// browser snapshots the incoming page before it can slide it in. Whatever the
/// page draws before then is time between the tap and the first moving frame,
/// and a long list or a wall of images makes that time visible. Drawing only a
/// first screenful until this reads true keeps the cost of every page's first
/// frame small and the same, whether its data was cached or not:
///
/// ```rust,no_run
/// use dioxus::prelude::*;
/// use g3_route_transitions::use_route_transition_settled;
///
/// #[component]
/// fn Feed(items: Vec<String>) -> Element {
///     let settled = use_route_transition_settled();
///     let shown = if settled() { items.len() } else { 8 };
///     rsx! {
///         for item in items.iter().take(shown) {
///             p { "{item}" }
///         }
///     }
/// }
/// ```
///
/// Rendering that happens while the slide runs also competes with it for the
/// main thread, so this suits anything that can wait a moment, such as a
/// request that re-renders the page when it lands.
///
/// Outside a transition (a first load, a reload) it settles after two frames.
/// A ceiling of a second and a half covers a webview that has stopped drawing.
pub fn use_route_transition_settled() -> ReadSignal<bool> {
    let mut settled = use_signal(|| false);
    use_effect(move || {
        spawn(async move {
            let mut done = eval(ROUTE_TRANSITION_SETTLED);
            _ = done.recv::<bool>().await;
            settled.set(true);
        });
    });
    settled.into()
}

const ROUTE_TRANSITION_SETTLED: &str = r#"
let sent = false;
const done = () => { if (!sent) { sent = true; dioxus.send(true); } };
setTimeout(done, 1500);
// Frames do not tick inside a view transition's update callback, but they do
// once its animations run, so this settles when they end.
const frame = () => new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(resolve)));
while (!sent && document.documentElement.dataset.routeTransition) await frame();
if (!sent) await frame();
done();
"#;

#[cfg(feature = "native-back")]
/// Window event emitted after native Back has completed an animated router pop.
///
/// Apps normally do not need this. It is available for route-adjacent work
/// such as restoring scroll after the destination has rendered.
pub const NATIVE_BACK_TRANSITION_FINISHED_EVENT: &str = "g3routebacktransitionend";

#[cfg(all(
    feature = "native-back",
    any(target_os = "android", target_os = "ios", feature = "hosted")
))]
const NATIVE_BACK_EVENT_PLACEHOLDER: &str = "__G3_NATIVE_BACK_EVENT__";

#[cfg(all(
    feature = "native-back",
    any(target_os = "android", target_os = "ios", feature = "hosted")
))]
const NATIVE_BACK_FINISHED_EVENT_PLACEHOLDER: &str = "__G3_NATIVE_BACK_FINISHED_EVENT__";

#[cfg(all(
    feature = "native-back",
    any(target_os = "android", target_os = "ios", feature = "hosted", test)
))]
const NATIVE_BACK_NAVIGATION_BRIDGE: &str = r#"
const nativeBackEvent = "__G3_NATIVE_BACK_EVENT__";
const transitionFinishedEvent = "__G3_NATIVE_BACK_FINISHED_EVENT__";
const stateKey = Symbol.for("g3-route-transitions.native-back");

window[stateKey]?.dispose?.();

const state = { pending: false, queued: false };
const defer = window.queueMicrotask?.bind(window)
    ?? ((callback) => Promise.resolve().then(callback));
// One pop at a time. A press during a pop is remembered, once, and runs when
// that pop has landed, so a quick double Back goes back twice; any further
// presses before then are dropped. A queued press is dropped as well if the
// pop before it found nothing to go back to.
const goBack = async () => {
    state.pending = true;
    try {
        let again = true;
        while (again) {
            dioxus.send("back");
            const outcome = await dioxus.recv();
            if (outcome === "navigated") {
                window.dispatchEvent(new Event(transitionFinishedEvent));
            }
            again = state.queued && outcome === "navigated";
            state.queued = false;
        }
    } finally {
        state.pending = false;
        state.queued = false;
    }
};
const onNativeBack = (event) => {
    // Give dialogs, sheets, menus, and fullscreen players the rest of the
    // current dispatch to claim this cancelable event first.
    defer(() => {
        if (event.defaultPrevented) return;
        if (state.pending) {
            if (!state.queued) {
                state.queued = true;
                event.preventDefault();
            }
            return;
        }
        event.preventDefault();
        goBack();
    });
};

window.addEventListener(nativeBackEvent, onNativeBack);

// Native renderers close an eval's channel as soon as its script returns, after
// which Rust's replies never arrive: the first press would leave `pending` set
// and every later press would be swallowed. Stay alive until replaced.
let release;
const released = new Promise((resolve) => {
    release = resolve;
});
window[stateKey] = {
    dispose() {
        window.removeEventListener(nativeBackEvent, onNativeBack);
        release();
    },
};
await released;
"#;

/// Removes the native-back bridge's listener and lets its script return, for
/// when the last hook that installed it unmounts.
#[cfg(all(
    feature = "native-back",
    any(target_os = "android", target_os = "ios", feature = "hosted", test)
))]
const NATIVE_BACK_BRIDGE_DISPOSE: &str =
    r#"window[Symbol.for("g3-route-transitions.native-back")]?.dispose?.();"#;

/// Mounted native-back hooks. The bridge and the interception are shared by
/// the whole page, so only the last hook to unmount tears them down: a layout
/// that remounts can mount its new hook before the old one drops.
#[cfg(all(
    feature = "native-back",
    any(target_os = "android", target_os = "ios", feature = "hosted")
))]
static NATIVE_BACK_HOOKS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// Connect native Back from `g3-native-plugins` to [`try_animated_back`]:
/// Android's system Back gesture or key, and iOS's swipe in from the left
/// screen edge.
///
/// Call this hook once from a layout rendered beneath `Router<Route>`. It
/// subscribes to the current route, enables native interception only while the
/// router can go back or a [`use_native_back_layer`] is open, and uses the
/// route's generated reverse animation. At a root route with nothing open
/// interception is off, so Android Back exits normally and an iOS edge swipe
/// does nothing, as it would in any other app. On other targets the
/// hook does nothing; see [`use_browser_history_transitions`] for the web.
///
/// Enable the crate's `native-back` feature to use this hook. It drives
/// g3-native-plugins' Back handle itself, so no handwritten Rust/JavaScript
/// connector is required.
///
/// Higher-priority UI may claim the cancelable `g3nativeback` window event by
/// synchronously calling `preventDefault()`. See
/// [`use_native_back_navigation_with_layer`] when such UI can be open without
/// router history.
#[cfg(feature = "native-back")]
pub fn use_native_back_navigation<Route>()
where
    Route: Routable + RouteTransitions,
{
    use_native_back::<Route>(false);
}

/// [`use_native_back_navigation`] for an app with UI that sits above the
/// routes, such as a dialog, a non-routed sheet, or a fullscreen player.
///
/// While `layer_open` reads `true`, native Back is taken even with no router
/// history to pop, so the layer can close. The layer must listen for the
/// `g3nativeback` window event, close itself, and synchronously call
/// `preventDefault()` on it. If no layer claims the event and no router
/// history exists, the press goes back to the platform: Android handles it
/// (usually by leaving the app), and iOS drops the swipe.
///
/// Pass a `Signal<bool>`, a `Memo<bool>`, or any other readable `bool`. Call
/// this hook once from a layout rendered beneath `Router<Route>`.
///
/// ```rust,ignore
/// let mut player_open = use_signal(|| false);
/// use_native_back_navigation_with_layer::<Route>(player_open);
/// ```
#[cfg(feature = "native-back")]
pub fn use_native_back_navigation_with_layer<Route>(
    layer_open: impl Readable<Target = bool> + 'static,
) where
    Route: Routable + RouteTransitions,
{
    // Read in the body so this component re-renders when the layer opens or
    // closes, and the interception is re-applied after that render.
    let layer_open = *layer_open.read();
    use_native_back::<Route>(layer_open);
}

/// The shared body of the native-back hooks: take native Back while history
/// can be popped, or while `layer_open` is true.
#[cfg(feature = "native-back")]
#[cfg_attr(
    not(any(target_os = "android", target_os = "ios", feature = "hosted")),
    allow(
        clippy::extra_unused_type_parameters,
        reason = "The generic route parameter keeps the same API on every platform."
    )
)]
fn use_native_back<Route>(layer_open: bool)
where
    Route: Routable + RouteTransitions,
{
    #[cfg(any(target_os = "android", target_os = "ios", feature = "hosted"))]
    {
        use std::{cell::Cell, rc::Rc};
        // In-page layers (g3-ui sheets) hold Back too, so one open at a root
        // route closes on Back instead of the app exiting.
        let layer_open = layer_open || back_layer::back_layer_open();
        // Subscribes this component to the route, so it re-renders, and the
        // interception below is re-applied, whenever history changes.
        let _current_route: Route = use_route();
        let navigator = navigator();
        let back_button = g3_native_plugins::BackButton::new();
        // The after-render callback is registered once, so it reads the
        // latest value from here.
        let intercept_at_root = use_hook(|| Rc::new(Cell::new(layer_open)));
        intercept_at_root.set(layer_open);
        // Native calls and the signal write wait until the render is done.
        dioxus::core::use_after_render({
            let intercept_at_root = intercept_at_root.clone();
            move || {
                let intercepting = can_go_back(&navigator) || intercept_at_root.get();
                let _ = back_button.prepare();
                let _ = back_button.set_intercepting(intercepting);
            }
        });
        // Captured now: a component that is being dropped can no longer
        // look its document up.
        let document = use_hook(|| {
            NATIVE_BACK_HOOKS.fetch_add(1, Ordering::Relaxed);
            dioxus::document::document()
        });
        // Unmounted, the hook's task stops answering the bridge, so a press
        // that reached it would be claimed and never navigate. Take the
        // listener away and give Back back to the platform.
        use_drop(move || {
            if NATIVE_BACK_HOOKS.fetch_sub(1, Ordering::Relaxed) != 1 {
                return;
            }
            let _ = document.eval(NATIVE_BACK_BRIDGE_DISPOSE.to_string());
            let _ = back_button.set_intercepting(false);
        });
        use_future(move || async move {
            let script = NATIVE_BACK_NAVIGATION_BRIDGE
                .replace(
                    NATIVE_BACK_EVENT_PLACEHOLDER,
                    g3_native_plugins::NATIVE_BACK_EVENT,
                )
                .replace(
                    NATIVE_BACK_FINISHED_EVENT_PLACEHOLDER,
                    NATIVE_BACK_TRANSITION_FINISHED_EVENT,
                );
            let mut bridge = eval(&script);
            loop {
                if !matches!(bridge.recv::<String>().await.as_deref(), Ok("back")) {
                    break;
                }
                let navigated = try_animated_back::<Route>().await;
                if !navigated {
                    let _ = back_button.fall_through();
                }
                let outcome = if navigated { "navigated" } else { "ignored" };
                if bridge.send(outcome).is_err() {
                    break;
                }
            }
        });
    }

    #[cfg(not(any(target_os = "android", target_os = "ios", feature = "hosted")))]
    let _ = layer_open;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sheet_transitions_dim_the_full_base_snapshot_per_platform() {
        let stylesheet = include_str!("../assets/route_transitions.css");
        assert!(stylesheet.contains("present-sheet\"]::view-transition-new(overlay)"));
        assert!(stylesheet.contains("dismiss-sheet\"]::view-transition-old(overlay)"));
        assert!(!stylesheet.contains("[data-route-transition-layer=\"sheet\"]"));
        assert!(stylesheet.contains("route-transition-ios-dim-base"));
        assert!(stylesheet.contains("route-transition-material-dim-base"));
        assert!(stylesheet.contains("filter: brightness"));
        assert!(stylesheet.contains("--route-transition-ios-presentation-backdrop"));
        assert!(stylesheet.contains("box-shadow: 0 -14px 20px -14px"));
        assert!(stylesheet.contains("present-sheet\"]::view-transition-old(overlay)"));
        assert!(stylesheet.contains("dismiss-sheet\"]::view-transition-new(overlay)"));
        assert!(stylesheet.contains("opacity: 0"));
    }

    #[test]
    fn sheet_transitions_are_scoped_by_platform_attribute() {
        let stylesheet = include_str!("../assets/route_transitions.css");
        assert!(
            stylesheet
                .contains(
                    "html[data-route-transition-platform=\"ios\"][data-route-transition=\"present-sheet\"]::view-transition-old(base)",
                ),
        );
        assert!(
            stylesheet
                .contains(
                    "html[data-route-transition-platform=\"material\"][data-route-transition=\"present-sheet\"]::view-transition-old(base)",
                ),
        );
        assert!(!stylesheet.contains("route-transition-mobile-dim-base"));
        assert!(!stylesheet.contains("route-transition-mobile-undim-base"));
        assert!(stylesheet.contains("border-radius: 12px"));
    }

    #[test]
    fn sheet_transitions_do_not_apply_debug_offsets_to_snapshots() {
        let stylesheet = include_str!("../assets/route_transitions.css");
        assert!(!stylesheet.contains("--route-transition-debug-peek"));
        assert!(!stylesheet.contains("--route-transition-cover-x"));
        assert!(!stylesheet.contains("--route-transition-base-x"));
        assert!(stylesheet.contains("transform: translateY(100%)"));
        assert!(stylesheet.contains("transform: translateY(0)"));
        assert!(!stylesheet.contains("translateX(var(--route-transition-base-x))"));
    }

    #[test]
    fn sheet_transitions_force_active_snapshots_to_paint_above_base() {
        let stylesheet = include_str!("../assets/route_transitions.css");
        assert!(stylesheet.contains("present-sheet\"]::view-transition-new(overlay),"));
        assert!(stylesheet.contains("dismiss-sheet\"]::view-transition-old(overlay)"));
        assert!(stylesheet.contains("mix-blend-mode: normal"));
        assert!(stylesheet.contains("opacity: 1"));
        assert!(stylesheet.contains("z-index: 2"));
        assert!(stylesheet.contains("present-sheet\"]::view-transition-old(base),"));
        assert!(stylesheet.contains("dismiss-sheet\"]::view-transition-new(base)"));
        assert!(stylesheet.contains("z-index: 1"));
    }

    #[test]
    fn hidden_base_pair_cannot_cover_a_full_page_snapshot() {
        let stylesheet = include_str!("../assets/route_transitions.css");
        let base_group = stylesheet
            .split("html[data-route-transition=\"present-sheet\"]::view-transition-group(base),")
            .nth(2)
            .and_then(|block| block.split('}').next())
            .expect("missing sheet base stacking rule");
        let page_group = stylesheet
            .split("html[data-route-transition=\"present-sheet\"]::view-transition-group(page),")
            .nth(2)
            .and_then(|block| block.split('}').next())
            .expect("missing sheet page stacking rule");

        assert!(base_group.contains("z-index: 0"));
        assert!(page_group.contains("z-index: 1"));
    }

    /// Persistent chrome never moves, stays above every other snapshot
    /// including a routed sheet, and fades instead of popping when only one
    /// route renders it.
    #[test]
    fn persistent_chrome_is_static_and_stays_above_sheets() {
        let stylesheet = include_str!("../assets/route_transitions.css");
        let rule = |selector: &str| {
            stylesheet
                .split(&format!("{selector} {{"))
                .nth(1)
                .and_then(|block| block.split('}').next())
                .unwrap_or_else(|| panic!("missing {selector}"))
                .to_string()
        };
        assert!(
            rule(".route-transition-persistent-region")
                .contains("view-transition-name: persistent")
        );
        let group = rule("html[data-route-transition]::view-transition-group(persistent)");
        assert!(group.contains("animation: none"));
        assert!(group.contains("z-index: 10000"));
        // A sheet must not be given its own higher stacking than the rail. The
        // rail outranks the overlay so a desktop rail stays reachable while a
        // sheet is up; chrome a sheet should cover is simply not persistent.
        for transition in ["present-sheet", "dismiss-sheet"] {
            let selector = format!(
                "html[data-route-transition=\"{transition}\"]::view-transition-group(persistent)"
            );
            assert!(
                !stylesheet.contains(&format!("{selector} {{")),
                "{selector} must not override the persistent stacking order"
            );
        }
        assert!(
            rule("html[data-route-transition]::view-transition-old(persistent):only-child")
                .contains("route-transition-fade-out")
        );
        assert!(
            rule("html[data-route-transition]::view-transition-new(persistent):only-child")
                .contains("route-transition-persistent-fade-in")
        );
        assert!(
            rule("html[data-route-transition]::view-transition-old(persistent):not(:only-child)")
                .contains("opacity: 0")
        );
    }

    #[test]
    fn full_page_snapshots_own_nested_stack_motion() {
        let stylesheet = include_str!("../assets/route_transitions.css");
        assert!(stylesheet.contains(".route-transition-page-region"));
        assert!(stylesheet.contains("view-transition-name: page"));
        assert!(
            stylesheet.contains(".route-transition-page-region > .route-transition-base-region")
        );
        assert!(
            stylesheet.contains(".route-transition-page-region .route-transition-segment-region")
        );
        assert!(stylesheet.contains("view-transition-old(page)"));
        assert!(stylesheet.contains("view-transition-new(page)"));
    }

    #[test]
    fn style_is_flushed_before_the_outgoing_snapshot_is_taken() {
        let script = VIEW_TRANSITION_NAVIGATE;
        let attributes = script
            .find("dataset.routeTransitionPlatform = platform")
            .expect("platform attribute is set");
        let flush = script
            .find("void document.documentElement.offsetHeight")
            .expect("style is flushed");
        let capture = script
            .find("document.startViewTransition(async () =>")
            .expect("transition is started");
        assert!(
            attributes < flush,
            "the flush must come after the attributes"
        );
        assert!(flush < capture, "the flush must come before the snapshot");
    }

    #[test]
    fn a_page_frame_is_the_page_under_a_sheet_unless_it_holds_persistent_chrome() {
        let css = include_str!("../assets/route_transitions.css");
        for kind in ["present-sheet", "dismiss-sheet"] {
            let frame = format!(
                "html[data-route-transition=\"{kind}\"] .route-transition-page-frame:has(> .route-transition-page-region):not(:has(> .route-transition-persistent-region))"
            );
            let inner = format!(
                "html[data-route-transition=\"{kind}\"] .route-transition-page-frame:not(:has(> .route-transition-persistent-region)) > .route-transition-page-region"
            );
            assert!(css.contains(&frame), "the frame is named for {kind}");
            assert!(css.contains(&inner), "the inner page is unnamed for {kind}");
        }
        // Only sheets: a push still slides the bare page past still chrome.
        assert!(
            !css.contains("html[data-route-transition=\"forward\"] .route-transition-page-frame")
        );
    }

    #[test]
    fn a_page_that_never_paints_still_navigates() {
        // Without the watchdog, an occluded window or background tab never
        // captures the old page, the update callback never runs, and the
        // route never changes.
        let script = VIEW_TRANSITION_NAVIGATE;
        let started = script
            .find("updateStarted = true;")
            .expect("the update callback marks itself started");
        let navigate = script
            .find("dioxus.send(\"navigate\");\n\n                const routeCommit")
            .expect("the update callback asks for the route");
        assert!(
            started < navigate,
            "mark the start before asking for the route"
        );
        assert!(script.contains("if (!updateStarted) {"));
        assert!(script.contains("transition.skipTransition();"));
        assert!(script.contains("window.clearTimeout(unpainted);"));
    }

    #[test]
    fn runtime_exports_the_shell_paint_context_to_the_snapshot_tree() {
        let script = VIEW_TRANSITION_NAVIGATE;
        let paint_context = script
            .find("dxRouteTransitionPaintContext();")
            .expect("paint context is captured");
        let capture = script
            .find("document.startViewTransition(async () =>")
            .expect("transition is started");

        assert!(
            paint_context < capture,
            "paint context must precede capture"
        );
        let filled = navigate_script(NavigationTransition::Forward, Platform::Ios, "/", None);
        assert!(filled.contains(
            r#"const surfaceSelector = ".route-transition-page-region, .route-transition-base-region";"#
        ));
        assert!(script.contains("--route-transition-surface-bg"));
        assert!(script.contains("--route-transition-incoming-surface-bg"));
        assert!(script.contains("--route-transition-document-bg"));
        assert!(script.contains("--route-transition-clip-radius"));
        // Set only for a page with images, but always cleared.
        assert!(script.contains(r#"["bg", "image", "position", "size", "repeat"]"#));
        assert!(script.contains("style.removeProperty(`--route-transition-surface-${part}`)"));
        assert!(
            script.contains("style.removeProperty(\"--route-transition-incoming-surface-bg\")"),
        );
    }

    #[test]
    fn runtime_captures_the_incoming_surface_before_the_new_snapshot() {
        let script = VIEW_TRANSITION_NAVIGATE;
        let callback = script
            .find("document.startViewTransition(async () =>")
            .expect("the transition is started");
        let body = &script[callback..];
        let rendered = body
            .find("await rendered.done;")
            .expect("the new route renders");
        let incoming = body
            .find("dxRouteTransitionIncomingPaintContext();")
            .expect("the incoming paint context is captured");

        assert!(
            rendered < incoming,
            "the incoming color must be read from the newly rendered route",
        );
    }

    #[test]
    fn spatial_snapshot_groups_clip_to_embedded_shells() {
        let stylesheet = include_str!("../assets/route_transitions.css");

        for selector in [
            "[data-route-transition=\"forward\"]::view-transition-group(page)",
            "[data-route-transition=\"backward\"]::view-transition-group(page)",
            "[data-route-transition=\"forward\"]::view-transition-image-pair(page)",
            "[data-route-transition=\"backward\"]::view-transition-image-pair(page)",
            "[data-route-transition=\"present-sheet\"]::view-transition-group(overlay)",
            "[data-route-transition=\"dismiss-sheet\"]::view-transition-group(overlay)",
            "[data-route-transition=\"present-sheet\"]::view-transition-image-pair(overlay)",
            "[data-route-transition=\"dismiss-sheet\"]::view-transition-image-pair(overlay)",
        ] {
            assert!(stylesheet.contains(selector), "missing {selector}");
        }
        assert!(stylesheet.contains("overflow: hidden;"));
        assert!(stylesheet.contains("border-radius: var(--route-transition-clip-radius, 0px)"));
        assert!(
            stylesheet
                .contains("clip-path: inset(0 round var(--route-transition-clip-radius, 0px))",)
        );
    }

    #[test]
    fn sheet_backdrop_uses_the_resolved_theme_surface() {
        let stylesheet = include_str!("../assets/route_transitions.css");

        assert!(stylesheet.contains("--route-transition-document-bg"));
        assert!(stylesheet.contains("--route-transition-surface-bg"));
        assert!(stylesheet.contains("--route-transition-incoming-surface-bg"));
        assert!(stylesheet.contains(
            "[data-route-transition=\"present-sheet\"]::view-transition-image-pair(page)",
        ));
        assert!(stylesheet.contains(
            "[data-route-transition=\"dismiss-sheet\"]::view-transition-image-pair(base)",
        ));
    }

    #[test]
    fn view_transition_update_waits_for_native_route_commit_without_blocking_on_raf() {
        assert!(VIEW_TRANSITION_NAVIGATE.contains("document.startViewTransition(async () =>"),);
        assert!(VIEW_TRANSITION_NAVIGATE.contains("dioxus.send(\"navigate\")"));
        assert!(VIEW_TRANSITION_NAVIGATE.contains("const routeCommit = await dioxus.recv()"),);
        assert!(VIEW_TRANSITION_NAVIGATE.contains("routeCommit !== \"navigated\""));
        let callback = VIEW_TRANSITION_NAVIGATE
            .find("document.startViewTransition(async () =>")
            .expect("the transition is started");
        let body = &VIEW_TRANSITION_NAVIGATE[callback..];
        let armed = body
            .find("const rendered = dxRouteTransitionRouteRendered(native ? window.interpreter : null);")
            .expect("the wait is armed");
        let asked = body
            .find("dioxus.send(\"navigate\")")
            .expect("the route is asked for");
        assert!(
            armed < asked,
            "the observer must be live before the request"
        );
        assert!(VIEW_TRANSITION_NAVIGATE.contains("await rendered.done;"));
        assert!(!VIEW_TRANSITION_NAVIGATE.contains("dxRouteTransitionNextFrame"));
        assert!(VIEW_TRANSITION_NAVIGATE.contains("await transition.ready"));
        assert!(!VIEW_TRANSITION_NAVIGATE.contains("console.info"));
        assert!(!VIEW_TRANSITION_NAVIGATE.contains("g3RouteTransition"));
    }

    /// Desktop and mobile Dioxus apply edits on an animation frame, and frames
    /// do not tick inside the update callback. Without the switch the route
    /// never reaches the DOM while the callback waits, so every navigation on
    /// Linux desktop waited out the ceiling and captured the old page as new.
    /// Elsewhere the interpreter already applies edits as they arrive, and is
    /// left alone.
    #[test]
    fn native_edits_apply_while_the_update_callback_waits() {
        assert!(
            VIEW_TRANSITION_NAVIGATE
                .contains("if (interpreter.headless && !window[editsKey]) return null;")
        );
        let script = VIEW_TRANSITION_NAVIGATE;
        let callback = script
            .find("document.startViewTransition(async () =>")
            .expect("the transition is started");
        let body = &script[callback..];
        let switched = body
            .find("const edits = dxRouteTransitionApplyEditsNow();")
            .expect("the callback switches the interpreter");
        let asked = body
            .find("dioxus.send(\"navigate\")")
            .expect("the route is asked for");
        assert!(switched < asked, "switch before the route can render");
        let restore = body
            .find("edits?.restore();")
            .expect("the switch is restored");
        let finally = body.find("} finally {").expect("restored in a finally");
        assert!(asked < finally && finally < restore);
        // Every piece of the interpreter is checked before it is touched, and
        // the original mode comes back only when the last overlapping run ends.
        for check in [
            "typeof interpreter?.headless !== \"boolean\"",
            "typeof interpreter.rafEdits !== \"function\"",
            "typeof interpreter.flushQueuedBytes !== \"function\"",
            "typeof interpreter.markEditsFinished !== \"function\"",
            "!Array.isArray(interpreter.queuedBytes)",
        ] {
            assert!(script.contains(check), "missing {check}");
        }
        assert!(script.contains("interpreter.headless = true;"));
        assert!(script.contains("if (state.depth > 0) return;"));
        assert!(script.contains("interpreter.headless = state.headless;"));
        // A batch already waiting for its frame is applied and acknowledged,
        // and its frame's later acknowledgement is dropped.
        assert!(script.contains("interpreter.flushQueuedBytes();"));
        assert!(script.contains("if (owed <= 0) interpreter.markEditsFinished = acknowledge;"));
    }

    /// A route that keeps its structure, such as one details page to the next,
    /// changes only text. Watching structure alone made it wait out the
    /// ceiling every time.
    #[test]
    fn text_changes_count_as_the_route_arriving() {
        let script = VIEW_TRANSITION_NAVIGATE;
        let options = script
            .split("observer?.observe?.(")
            .nth(1)
            .and_then(|rest| rest.split("});").next())
            .expect("the observer is started");
        assert!(options.contains("childList: true"));
        assert!(options.contains("characterData: true"));
        assert!(
            !options.contains("attributes"),
            "attribute ticks are not the route"
        );
        assert!(script.contains("const ROUTE_CEILING_MS = 120;"));
    }

    /// Native renderers acknowledge before rendering the route and send edits
    /// separately, so the first batch applied after the acknowledgement is the
    /// route. Counting a batch from before it (usually the tap's own), or a
    /// change made by one of the page's own scripts, captured the old page as
    /// the new one; the route then landed mid-animation, and Chrome skipped
    /// the transition ("Prepaint layout check failed").
    #[test]
    fn native_navigations_wait_for_a_dioxus_batch_after_the_acknowledgement() {
        let script = VIEW_TRANSITION_NAVIGATE;
        assert!(
            script.contains("const native = typeof window.interpreter?.rafEdits === \"function\";")
        );
        let callback = script
            .find("document.startViewTransition(async () =>")
            .expect("the transition is started");
        let body = &script[callback..];
        let ack = body
            .find("const routeCommit = await dioxus.recv();")
            .expect("the acknowledgement is awaited");
        let acknowledged = body
            .find("rendered.acknowledged();")
            .expect("the wait is told about the acknowledgement");
        let waited = body
            .find("details.rendered = await rendered.done;")
            .expect("the wait is awaited");
        assert!(ack < acknowledged && acknowledged < waited);
        assert!(script.contains(
            "const rendered = dxRouteTransitionRouteRendered(native ? window.interpreter : null);"
        ));
        // Natively only Dioxus's own batches count, and only after the
        // acknowledgement; the observer is left to the web.
        assert!(script.contains("if (!native) finish(how(records));"));
        assert!(script.contains("if (native) interpreter.run_from_bytes = observedApply;"));
        assert!(script.contains("if (acked && records.length > 0) finish(how(records));"));
        // The interpreter gets its own apply back once the wait is over.
        assert!(script.contains("interpreter.run_from_bytes = apply;"));
        // The ceiling starts only once the acknowledgement arrives.
        let acknowledged = script
            .find("acknowledged() {")
            .expect("the acknowledgement is handled");
        let marked = acknowledged
            + script[acknowledged..]
                .find("acked = true;")
                .expect("the acknowledgement is recorded");
        let ceiling = acknowledged
            + script[acknowledged..]
                .find("startCeiling();")
                .expect("the ceiling starts on the acknowledgement");
        assert!(marked < ceiling);
        assert!(script.contains("if (acked) startCeiling();"));
        assert!(script.contains("const NATIVE_ROUTE_CEILING_MS = 300;"));
    }

    /// Natively the acknowledgement and the route's edits travel separately,
    /// and on a busy Android UI thread the edits arrive first. Counting only
    /// batches after the acknowledgement then ignored the route, and every
    /// such navigation waited out the 300ms ceiling. The destination is
    /// recognised by the route its regions publish: in any batch, and when
    /// the acknowledgement arrives after the route already has.
    #[test]
    fn native_navigations_recognise_the_destination_by_its_route() {
        let script = VIEW_TRANSITION_NAVIGATE;
        assert!(script.contains("if (!to) return false;"));
        assert!(script.contains("document.querySelectorAll(\"[data-route-transition-route]\")"));
        assert!(script.contains("region.getAttribute(\"data-route-transition-route\") === to"));
        // A named destination counts in any batch, before the
        // acknowledgement too; anything else still waits for it.
        assert!(script.contains(
            "if (arrived()) finish(\"route\");\n        else if (acked && records.length > 0) finish(how(records));"
        ));
        // A route that landed before the acknowledgement ends the wait when
        // it arrives, before any ceiling starts.
        let acknowledged = script
            .find("acknowledged() {")
            .expect("the acknowledgement is handled");
        let body = &script[acknowledged..];
        let checked = body.find("if (arrived()) {").expect("arrival is checked");
        let ceiling = body.find("startCeiling();").expect("the ceiling starts");
        assert!(checked < ceiling);
    }

    /// Timing is reported only with the feature, through the listener rather
    /// than the console, and after the navigation has ended.
    #[test]
    fn timing_is_reported_only_when_enabled() {
        let filled = navigate_script(NavigationTransition::Forward, Platform::Ios, "/", None);
        let expected = if cfg!(feature = "timing") {
            "const timing = true;"
        } else {
            "const timing = false;"
        };
        assert!(filled.contains(expected));
        assert!(!VIEW_TRANSITION_NAVIGATE.contains("console."));
        let cleanup = VIEW_TRANSITION_NAVIGATE
            .split("} finally {\n    if (timing) {")
            .nth(1)
            .expect("the report is sent from the cleanup");
        assert!(cleanup.contains("dxRouteTransitionReportTiming();"));
        // Each phase is marked where it happens.
        for phase in [
            "mark(\"start\");\n        const transition = document.startViewTransition",
            "updateStarted = true;\n            mark(\"capture\");",
            "await dioxus.recv();\n                mark(\"ack\");",
            "details.rendered = await rendered.done;\n                mark(\"rendered\");",
            "await transition.ready;\n            mark(\"ready\");",
        ] {
            assert!(VIEW_TRANSITION_NAVIGATE.contains(phase), "missing {phase}");
        }
    }

    /// The listener outlives the page whose button started a navigation, and
    /// its script must not return, or native renderers close its channel.
    #[cfg(feature = "timing")]
    #[test]
    fn timing_listener_runs_at_the_root_and_stays_open() {
        let source = include_str!("lib.rs");
        assert!(source.contains(
            "let document = document::document();\n        spawn_forever(async move {\n            let mut listener = document.eval(TIMING_LISTENER.to_string());"
        ));
        assert!(
            timing::TIMING_LISTENER
                .trim_end()
                .ends_with("await released;")
        );
        assert!(timing::TIMING_LISTENER.contains("window[key]?.dispose?.();"));
    }

    #[test]
    fn transitions_publish_the_routes_they_move_between_and_clear_them() {
        assert!(VIEW_TRANSITION_NAVIGATE.contains(FROM_PLACEHOLDER));
        assert!(VIEW_TRANSITION_NAVIGATE.contains(TO_PLACEHOLDER));
        // Set before the outgoing snapshot is taken, like the animation itself,
        // so CSS keyed on them names elements in the old state too.
        let set_from = VIEW_TRANSITION_NAVIGATE
            .find("dataset.routeTransitionFrom = from")
            .expect("from is published");
        let started = VIEW_TRANSITION_NAVIGATE
            .find("document.startViewTransition(async () =>")
            .expect("the transition is started");
        assert!(set_from < started);
        assert!(VIEW_TRANSITION_NAVIGATE.contains("dataset.routeTransitionTo = to"));
        let cleanup = VIEW_TRANSITION_NAVIGATE
            .rsplit("} finally {")
            .next()
            .expect("the script cleans up");
        assert!(cleanup.contains("delete document.documentElement.dataset.routeTransitionFrom;"));
        assert!(cleanup.contains("delete document.documentElement.dataset.routeTransitionTo;"));
    }

    /// A second navigation skips the first, whose cleanup then runs before the
    /// second has captured the old page. Removing the attributes there would
    /// leave the second transition unstyled.
    #[test]
    fn only_the_newest_navigation_cleans_up() {
        let script = VIEW_TRANSITION_NAVIGATE;
        let claimed = script
            .find("window[runKey] = run;")
            .expect("each run claims the document");
        let started = script
            .find("document.startViewTransition(async () =>")
            .expect("the transition is started");
        assert!(claimed < started, "claim before the transition starts");
        let cleanup = script
            .rsplit("} finally {")
            .next()
            .expect("the script cleans up");
        let owned = cleanup
            .find("if (window[runKey] === run) {")
            .expect("cleanup checks ownership");
        let removed = cleanup
            .find("delete document.documentElement.dataset.routeTransition;")
            .expect("cleanup removes the transition attribute");
        assert!(owned < removed, "remove only what this run owns");
        // A skipped run's destination must not leak into a Back, which has none.
        assert!(script.contains("else delete document.documentElement.dataset.routeTransitionTo;"));
    }

    #[test]
    fn route_paths_are_escaped_into_string_literals() {
        assert_eq!(js_string_literal("/watch/abc"), "\"/watch/abc\"");
        assert_eq!(js_string_literal("a\"b\\c"), "\"a\\\"b\\\\c\"");
        assert_eq!(js_string_literal("a\nb\u{2028}"), "\"a\\nb\\u2028\"");
        assert_eq!(js_string_literal(""), "\"\"");
    }

    #[cfg(feature = "native-back")]
    #[test]
    fn native_back_bridge_is_cancelable_prioritized_and_acknowledged() {
        let source = include_str!("lib.rs");
        assert!(NATIVE_BACK_NAVIGATION_BRIDGE.contains("event.defaultPrevented"));
        assert!(NATIVE_BACK_NAVIGATION_BRIDGE.contains("queueMicrotask"));
        assert!(NATIVE_BACK_NAVIGATION_BRIDGE.contains("dioxus.send(\"back\")"));
        assert!(NATIVE_BACK_NAVIGATION_BRIDGE.contains("await dioxus.recv()"));
        assert!(NATIVE_BACK_NAVIGATION_BRIDGE.contains("g3-route-transitions.native-back"),);
        assert_eq!(
            NATIVE_BACK_TRANSITION_FINISHED_EVENT,
            "g3routebacktransitionend"
        );
        assert!(source.contains("back_button.write().fall_through()"));
    }

    /// Native renderers close an eval channel when its script returns. A
    /// bridge that only registers a listener and returns would never hear
    /// Rust's reply, leaving the first press pending and swallowing the rest.
    #[cfg(feature = "native-back")]
    #[test]
    fn native_back_bridge_stays_alive_to_receive_replies() {
        let bridge = NATIVE_BACK_NAVIGATION_BRIDGE.trim_end();
        assert!(bridge.ends_with("await released;"));
        let dispose = bridge
            .split("dispose() {")
            .nth(1)
            .expect("the bridge can be disposed");
        assert!(dispose.contains("release();"));
        assert!(bridge.contains("state.pending = false"));
    }

    /// A press while a pop runs is queued once and replayed after it, and
    /// only when that pop navigated.
    #[cfg(feature = "native-back")]
    #[test]
    fn native_back_bridge_queues_one_press_during_a_pop() {
        let bridge = NATIVE_BACK_NAVIGATION_BRIDGE;
        let handler = bridge
            .split("const onNativeBack")
            .nth(1)
            .expect("the bridge has a press handler");
        let queued = handler
            .find("state.queued = true")
            .expect("a press during a pop is queued");
        let guarded = handler
            .find("if (!state.queued)")
            .expect("only one press is queued");
        assert!(guarded < queued);
        assert!(bridge.contains("again = state.queued && outcome === \"navigated\";"));
        let finally = bridge
            .split("} finally {")
            .nth(1)
            .expect("the pop loop cleans up");
        assert!(finally.contains("state.queued = false"));
    }

    /// Unmounting the last hook disposes the bridge and stops intercepting.
    #[cfg(feature = "native-back")]
    #[test]
    fn native_back_bridge_is_disposed_when_the_hook_unmounts() {
        assert!(NATIVE_BACK_BRIDGE_DISPOSE.contains("g3-route-transitions.native-back"));
        assert!(NATIVE_BACK_BRIDGE_DISPOSE.contains("?.dispose?.()"));
        let source = include_str!("lib.rs");
        let hook = source
            .split("fn use_native_back<Route>(layer_open: bool)")
            .nth(1)
            .expect("the hooks share one body");
        let drop = hook
            .split("use_drop(move || {")
            .nth(1)
            .expect("the hook cleans up on unmount");
        assert!(drop.contains("NATIVE_BACK_BRIDGE_DISPOSE"));
        assert!(drop.contains("set_intercepting(false)"));
    }

    /// iOS raises the same `g3nativeback` event from its edge swipe, so the
    /// bridge must be compiled for both native platforms, not only Android.
    #[test]
    fn native_back_is_wired_on_android_and_ios() {
        let source = include_str!("lib.rs");
        let production_source = source
            .split("#[cfg(test)]")
            .next()
            .expect("production source precedes tests");
        let hook = production_source
            .split("fn use_native_back<Route>(layer_open: bool)")
            .nth(1)
            .expect("the hooks share one body");
        // The web views take Back through the plugin (a hosted page's through
        // its host's), and other targets not at all.
        assert!(hook.contains(
            "#[cfg(any(target_os = \"android\", target_os = \"ios\", feature = \"hosted\"))]"
        ));
        assert!(hook.contains(
            "#[cfg(not(any(target_os = \"android\", target_os = \"ios\", feature = \"hosted\")))]"
        ));
        assert!(!production_source.contains("native-back\", target_os = \"android\")"));
    }

    #[test]
    fn a_cross_dissolve_never_uncovers_what_is_behind_the_page() {
        let stylesheet = include_str!("../assets/route_transitions.css");
        assert!(
            !stylesheet.contains("route-transition-fade-in"),
            "nothing may fade in during a cross-dissolve",
        );
        assert!(
            stylesheet.contains("route-transition-fade-out"),
            "the outgoing page still fades out",
        );
    }

    #[test]
    fn route_transition_css_uses_production_durations() {
        let stylesheet = include_str!("../assets/route_transitions.css");
        assert!(stylesheet.contains("--route-transition-sheet-duration: 0.6s"));
        assert!(stylesheet.contains("--route-transition-stack-duration: 260ms"));
        assert!(stylesheet.contains("--route-transition-stack-duration: 300ms"));
        assert!(stylesheet.contains("--route-transition-fade-duration: 150ms"));
        assert!(stylesheet.contains("--route-transition-sheet-duration: 400ms"));
        assert!(stylesheet.contains("--route-transition-material-sheet-dismiss-duration: 350ms"),);
        assert!(stylesheet.contains("translateY(20%); opacity: 0"));
        assert!(stylesheet.contains("to { transform: translateY(100%); }"));
        assert!(!stylesheet.contains("route-transition-duration-debug"));
        assert!(!stylesheet.contains("route-transition-mobile-dim-base"));
        assert!(!stylesheet.contains("route-transition-mobile-undim-base"));
        assert!(!stylesheet.contains("morph"));
        assert!(!stylesheet.contains("zoom"));
    }

    /// An app's `:root { --route-transition-stack-duration: .. }` must win on
    /// both platforms. A plain `html[data-route-transition-platform=..]` block
    /// outranks `:root`, so the Material defaults silently ignored it.
    #[test]
    fn custom_property_defaults_yield_to_an_apps_root_overrides() {
        let stylesheet = include_str!("../assets/route_transitions.css");
        let ios = stylesheet
            .find(":where(:root) {")
            .expect("the defaults have zero specificity");
        let material = stylesheet
            .find(":where(html[data-route-transition-platform=\"material\"]) {")
            .expect("the Material defaults have zero specificity");
        assert!(ios < material, "Material must come later to win a tie");
        assert!(!stylesheet.contains("\n:root {"));
        assert!(!stylesheet.contains("\nhtml[data-route-transition-platform=\"material\"] {"));
    }

    #[test]
    fn stack_transitions_diverge_between_ios_parallax_and_material_shared_axis() {
        let stylesheet = include_str!("../assets/route_transitions.css");
        assert!(stylesheet.contains("route-transition-ios-push-out-left"));
        assert!(stylesheet.contains("translateX(-30%); filter: brightness(0.85)"));
        assert!(stylesheet.contains("route-transition-material-axis-out-left"));
        assert!(stylesheet.contains("route-transition-material-axis-in-left"));
        assert!(stylesheet.contains("route-transition-material-axis-out-right"));
        assert!(stylesheet.contains("route-transition-material-axis-in-right"));
        assert!(stylesheet.contains("--route-transition-material-spatial-ease"));
        assert!(stylesheet.contains("--route-transition-material-shared-axis-distance: 30px"));
        assert!(stylesheet.contains("35%, 100% { opacity: 0; }"));
        assert!(stylesheet.contains("box-shadow: -16px 0 16px -16px"));
    }

    /// A segment push is a filmstrip, not a page push. The two tab bodies are
    /// neighbouring frames of one strip: they travel the full width on one
    /// shared curve, so the gap between them stays exactly one pane wide for
    /// the whole transition and neither can appear on top of the other. The
    /// platform-specific parallax and shared-axis pairs stay on `page`, where
    /// one surface really is moving over another.
    #[test]
    fn peer_segments_slide_as_one_filmstrip_rather_than_a_stack_page() {
        let stylesheet = include_str!("../assets/route_transitions.css");

        assert!(stylesheet.contains("route-transition-segment-out-left"));
        assert!(stylesheet.contains("route-transition-segment-in-left"));
        assert!(stylesheet.contains("route-transition-segment-out-right"));
        assert!(stylesheet.contains("route-transition-segment-in-right"));

        // Keyframe bodies contain nested braces, so the block ends at the first
        // closing brace in column zero rather than the first one seen.
        let keyframe_block = |name: &str| {
            stylesheet
                .split(&format!("@keyframes {name} {{"))
                .nth(1)
                .and_then(|block| block.split("\n}").next())
                .unwrap_or_else(|| panic!("missing @keyframes {name}"))
                .to_string()
        };

        // Full-width travel in both directions, so the outgoing pane clears the
        // box exactly as the incoming one lands. A partial offset (the 30% a
        // page push uses) leaves the two panes overlapping mid-transition.
        for (name, from, to) in [
            (
                "route-transition-segment-out-left",
                "translateX(0)",
                "translateX(-100%)",
            ),
            (
                "route-transition-segment-in-left",
                "translateX(100%)",
                "translateX(0)",
            ),
            (
                "route-transition-segment-out-right",
                "translateX(0)",
                "translateX(100%)",
            ),
            (
                "route-transition-segment-in-right",
                "translateX(-100%)",
                "translateX(0)",
            ),
        ] {
            let block = keyframe_block(name);
            assert!(block.contains(from), "{name} should start at {from}");
            assert!(block.contains(to), "{name} should end at {to}");
            // No cross-fade: a filmstrip never dims or dissolves between frames.
            assert!(!block.contains("opacity"), "{name} should not fade");
            assert!(!block.contains("brightness"), "{name} should not dim");
        }

        // One shared curve for both panes, rather than the accelerate /
        // decelerate pair that makes a page push read as two separate moves.
        assert!(stylesheet.contains("--route-transition-segment-ease"));
        assert!(!stylesheet.contains(
            "\"material\"][data-route-transition=\"forward\"]::view-transition-old(segment)"
        ));

        // The user agent gives view-transition images `plus-lighter` for smooth
        // cross-fades; two opaque panes sliding across each other must
        // composite normally or the overlap ghosts.
        let segment_images = stylesheet
            .split("::view-transition-new(segment) {")
            .nth(1)
            .and_then(|block| block.split('}').next())
            .expect("missing segment image rule");
        assert!(segment_images.contains("mix-blend-mode: normal"));

        // Full-width travel has to be clipped to the segment's own box.
        assert!(stylesheet.contains("::view-transition-group(segment)"));
        assert!(stylesheet.contains("::view-transition-image-pair(segment)"));
        assert!(stylesheet.contains("clip-path: inset(0)"));
    }

    #[test]
    fn cross_fade_transitions_are_the_same_on_both_platforms() {
        let stylesheet = include_str!("../assets/route_transitions.css");
        assert!(
            stylesheet
                .contains("html[data-route-transition=\"cross-fade\"]::view-transition-old(root)",),
        );
        assert!(stylesheet.contains("route-transition-fade-out"));
        assert!(!stylesheet.contains("route-transition-material-fade-through"));
    }

    #[test]
    fn animation_data_values_match_css_contract() {
        assert_eq!(NavigationTransition::Instant.data_value(), "instant");
        assert_eq!(NavigationTransition::CrossFade.data_value(), "cross-fade");
        assert_eq!(NavigationTransition::Forward.data_value(), "forward");
        assert_eq!(NavigationTransition::Backward.data_value(), "backward");
        assert_eq!(
            NavigationTransition::PresentSheet.data_value(),
            "present-sheet"
        );
        assert_eq!(
            NavigationTransition::DismissSheet.data_value(),
            "dismiss-sheet"
        );
    }

    #[test]
    fn platform_data_values_match_css_contract() {
        assert_eq!(Platform::Ios.data_value(), "ios");
        assert_eq!(Platform::Material.data_value(), "material");
    }

    #[test]
    fn set_platform_overrides_auto_detection() {
        set_platform(Platform::Ios);
        assert_eq!(platform(), Platform::Ios);
        set_platform(Platform::Material);
        assert_eq!(platform(), Platform::Material);
    }

    #[test]
    fn animation_and_platform_are_written_in_rather_than_awaited() {
        let start = VIEW_TRANSITION_NAVIGATE
            .find("document.startViewTransition")
            .expect("the transition is started");
        assert!(
            !VIEW_TRANSITION_NAVIGATE[..start].contains("await dioxus.recv()"),
            "no round trip may precede the snapshot",
        );
        let filled = navigate_script(
            NavigationTransition::PresentSheet,
            Platform::Ios,
            "/queue",
            Some("/watch/abc"),
        );
        assert!(filled.contains(r#"const animation = "present-sheet";"#));
        assert!(filled.contains(r#"const platform = "ios";"#));
        assert!(filled.contains(r#"const from = "/queue";"#));
        assert!(filled.contains(r#"const to = "/watch/abc";"#));
        assert!(
            !filled.contains("__DX_ROUTE_TRANSITION"),
            "every placeholder is substituted",
        );
        assert!(
            filled
                .contains("document.documentElement.dataset.routeTransitionPlatform = platform;",),
        );
        assert!(!filled.contains("navigator.userAgent"));
    }

    /// The documented CSS contract: every animated transition value and every
    /// snapshot name is used, and the pre-0.4 spellings are gone.
    #[test]
    fn stylesheet_keys_on_the_documented_values_and_snapshot_names() {
        let stylesheet = include_str!("../assets/route_transitions.css");
        for transition in [
            NavigationTransition::CrossFade,
            NavigationTransition::Forward,
            NavigationTransition::Backward,
            NavigationTransition::PresentSheet,
            NavigationTransition::DismissSheet,
        ] {
            let selector = format!("[data-route-transition=\"{}\"]", transition.data_value());
            assert!(stylesheet.contains(&selector), "missing {selector}");
        }
        for name in ["root", "base", "overlay", "page", "segment", "persistent"] {
            assert!(
                stylesheet.contains(&format!("::view-transition-old({name})")),
                "missing snapshot {name}",
            );
        }
        for legacy in [
            "\"push-left\"",
            "\"push-right\"",
            "\"fade\"",
            "(cover)",
            "-md-",
        ] {
            assert!(!stylesheet.contains(legacy), "legacy {legacy} remains");
        }
    }

    #[test]
    fn cross_fade_holds_the_incoming_base_region_opaque_like_the_root() {
        let stylesheet = include_str!("../assets/route_transitions.css");
        let outgoing = stylesheet
            .split("html[data-route-transition=\"cross-fade\"]::view-transition-old(base) {")
            .nth(1)
            .and_then(|block| block.split('}').next())
            .expect("missing outgoing base fade rule");
        assert!(outgoing.contains("route-transition-fade-out"));
        let incoming = stylesheet
            .split("html[data-route-transition=\"cross-fade\"]::view-transition-new(base) {")
            .last()
            .and_then(|block| block.split('}').next())
            .expect("missing incoming base fade rule");
        assert!(incoming.contains("animation: none"));
        assert!(incoming.contains("opacity: 1"));
    }

    /// The helpers run inside spawned futures, where hooks must not be called.
    #[test]
    fn navigation_helpers_do_not_call_hooks() {
        // A CRLF checkout would otherwise never find the end of a body.
        let source = include_str!("lib.rs").replace("\r\n", "\n");
        for helper in [
            "pub async fn animated_navigate<",
            "pub async fn animated_navigate_with<",
            "async fn navigate_from<",
            "pub async fn try_animated_back<",
            "pub async fn animated_back_or_navigate<",
            "async fn back_to_page<",
        ] {
            let body = source
                .split(helper)
                .nth(1)
                .and_then(|rest| rest.split("\n}\n").next())
                .expect("helper is present");
            assert!(!body.contains("use_"), "{helper} calls a hook");
        }
    }
}
