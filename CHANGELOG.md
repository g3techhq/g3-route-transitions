# Changelog

All notable changes to `g3-route-transitions` are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project
adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.7.2] - 2026-12-25

### Fixed

- In a browser, a visible Back button on a page opened from a link in its own tab, or
  reached from another site, goes to its fallback. It did nothing, or left the app: the
  web history always claimed a page to go back to. `animated_back_or_navigate` asks the
  Navigation API now, as hosted apps do, and does not count the entry of a closed g3-ui
  sheet as a page. `try_animated_back` returns `false` there. Without that API, only a
  history of length one is known to have nothing behind it.
- A page background with images (gradients, a pattern, a drawing) stays in place
  during a page transition. Only its color was kept behind the moving pages, so a
  Material fade dipped through the plain color. The page itself does not inherit the
  copied images, so the transition starts no later for them.

## [0.7.1] - 2026-12-18

### Added

- `use_route_navigation()` and `RouteNavigation`: animated navigation to a
  `NavigationTarget`, for component libraries that cannot name the app's
  `Route`. `use_browser_history_transitions::<Route>()` registers `Route` for
  it on every platform (previously the hook did nothing outside the web), so
  apps that already call it need no change.

## [0.7.0] - 2026-12-17

### Changed

- **Breaking:** `native-back` uses g3-native-plugins 0.7, which has no
  `NativePlugins` context; the hooks make the Back handle themselves. An app
  on 0.7 must use g3-native-plugins 0.7 too, or it builds two copies of the
  plugins.

## [0.6.0] - 2026-12-14

Needs `g3-route-transitions-macros` 0.5.1, and with `native-back`,
`g3-native-plugins` 0.5.

### Added

- A `hosted` feature, for an app whose web build runs in the WebView of a
  native host (the Dioxus fork's `dioxus-hosted`): the native Back hooks work
  in that page as on Android, through g3-native-plugins' hosted bridge. The
  page asks the Navigation API whether there is anywhere to go back to, since
  the web history cannot tell, so Back at the first page leaves the app.

- `use_mouse_history_buttons::<Route>()` connects the mouse's Back and
  Forward side buttons in a desktop app, where the router keeps history in
  memory and the web view ignores them. Back animates as `try_animated_back`
  does; Forward returns to the page Back left, animated as navigating there
  would be, and cross-fades when that page is unknown. It does nothing on the
  web, where the browser handles the buttons, or on Android and iOS.

### Fixed

- On desktop and mobile, a navigation no longer waits out the 300ms ceiling
  when the route's edits reach the web view before Rust's acknowledgement
  (seen on Android when the UI thread is busy, for example just after a
  Back). `RouteTransitionPageRegion` and `RouteTransitionBaseRegion` now
  carry `data-route-transition-route`, the path they render, and the wait
  ends as soon as a region names the destination. Back, and routes without a
  region (sheets), wait as before. Timing reports this as
  `route rendered (route)`.

### Changed (breaking)

- Version 0.6: depend on `g3-route-transitions = "0.6"`.
- Requires Dioxus `=0.8.0-alpha.4` (and `manganis` with it) instead of
  Dioxus 0.7.9. The public API is unchanged. Two Dioxus changes reach apps: routes with query segments no
  longer end in a bare `?` (or a stray `&`) when query values are empty, which
  changes the paths
  published as `data-route-transition-from` and `data-route-transition-to`;
  and with no placeholder comments in the DOM, a navigation between two pages
  that render nothing waits out the 120ms (300ms native) ceiling before it
  animates.

### Added

- `use_native_back_layer(open)`: keep native Back intercepted while in-page
  UI, such as a g3-ui sheet, is open, even at a root route, so the press
  reaches it instead of leaving the app.

- A `timing` feature that logs, for every animated navigation, how long each
  phase took (the tap reaching the script, capturing the old page, the round
  trip to Rust, the new route rendering, the first moving frame), how smoothly
  the animation drew (frames, frame rate, longest frame), and why a navigation
  did not animate. Lines go through `tracing`, so `dx serve` shows
  them from a phone, and the same phases appear in the browser's performance
  timeline. See "Measuring a transition" in the README.

### Fixed

- Unmounting the component that calls `use_native_back_navigation` (or
  `_with_layer`) now removes the native-back listener from the page and turns
  native interception off. The listener used to outlive the hook and claim
  every later press without navigating, and Android Back stayed taken.
- A native Back pressed while a pop is running is no longer dropped silently:
  one such press is queued and runs after that pop, so a quick double Back
  goes back twice. Further presses during the pop are still dropped.
- A Back started while an animated forward navigation is still capturing the
  old page waits for that navigation's route change and then goes back from
  the new page. The push and the pop used to race, so the user ended up on
  either page.
- The derive rejects a `peers` group whose variants list different numbers of
  `key` fields, instead of treating a variant with fewer keys as a peer of
  every key of the others.

- The `timing` listener reaches the page on Android and iOS. It resolved the
  document from a root task, where native renderers provide none.

- Linux desktop apps no longer freeze for 120ms before every animated
  navigation and then capture the old page as the new one. Dioxus applies DOM
  edits there on the next animation frame, and frames do not run while a View
  Transition waits for the new page, so the route could not arrive in time.
  While it waits, the transition now has Dioxus apply edits as they arrive.
  Windows, macOS, Android and iOS already applied them as they arrived.
- On desktop and mobile, a navigation no longer captures the old page as the
  new one when the tap itself re-rendered something (a pressed button, a
  player picking up the tapped video) or one of the page's scripts changed the
  DOM. The new page then landed under the running animation, and Chrome
  dropped the transition a few frames in ("Prepaint layout check failed"),
  which looked like a sheet that never rose. The transition now waits for the
  first batch of Dioxus edits applied after Rust confirms the route change, for
  up to 300ms instead of 120ms.
- Moving between two routes with the same layout, such as one details page to
  the next, no longer waits 120ms before animating. A change of text now counts
  as the new route arriving, not only added or removed elements.

- A base region inside a page region (a tab's body under its header) takes the
  height left under the header instead of the full viewport. The end of a long
  page no longer sits past the bottom of the screen, which apps had to work
  around with their own CSS.

## [0.5.0] - 2026-10-18

### Changed (breaking)

Renamed so that each name means one thing. The README's "Migrating from 0.4"
table lists every rename.

- `layer = base` is `layer = plain`, and `RouteTransitionLayer::Base` is
  `RouteTransitionLayer::Plain`. "Base" was both this layer and the base
  region that every non-sheet page renders, stack pages included. The derive
  reports the old spelling with the new one.
- The region components all end in `Region`: `RouteTransitionPageRegion`,
  `RouteTransitionSegmentRegion`, and `RouteTransitionPersistentRegion`, with
  `ROUTE_TRANSITION_PAGE_REGION_CLASS`, `ROUTE_TRANSITION_SEGMENT_REGION_CLASS`,
  and `ROUTE_TRANSITION_PERSISTENT_REGION_CLASS`. Their CSS classes gained the
  same suffix (`.route-transition-page-region`, and so on). Snapshot names are
  unchanged.
- `NavigationTransition::None` is `NavigationTransition::Instant`, which no
  longer shadows `Option::None` under a glob import. Its `data_value` is
  `instant`.
- `get_platform()` is `platform()`.
- `use_native_back_navigation_with_interception::<Route>(bool)` is
  `use_native_back_navigation_with_layer::<Route>(layer_open)`, which takes a
  `Signal<bool>`, `Memo<bool>`, or other readable `bool`.

### Added

- `RouteTransitionPageFrame`, a component for the shell that
  `ROUTE_TRANSITION_PAGE_FRAME_CLASS` marks.

### Removed

- `init_auto_platform`. `platform()` already falls back to `detect_platform()`.

### Fixed

- A navigation that starts while another is still running, such as a quick
  second browser Back, keeps its own styling. The first navigation's cleanup
  used to remove the second's `data-route-transition` attributes before the
  second captured the old page, so it fell back to the browser's default
  cross-fade. Only the newest navigation now cleans up, and a Back no longer
  inherits the skipped navigation's `data-route-transition-to`.
- Overriding a custom property such as `--route-transition-stack-duration` on
  `:root` now applies on Material too. The Material defaults were set with a
  more specific selector than `:root`, so the override only reached iOS. The
  library's defaults now have zero specificity.
- The persistent region's component and class rustdoc said routed sheets
  paint above persistent chrome. They paint below it, as the README and the stylesheet have said
  since 0.4.1.
- `use_native_back_navigation` applies native interception after each render
  instead of writing its signal while the component renders.
- `set_platform` applies process-wide. It was thread-local, so a platform set
  on one thread did not reach navigation started on another.

### Changed

- The navigation functions and hooks need only `Route: Routable +
  RouteTransitions`; the other bounds were implied by `Routable`.
- `animated_navigate_with`, which navigates with an explicit transition while
  keeping the route's history rule, is documented in the README.
- The navigation docs say what happens to a future whose calling component is
  unmounted by the navigation it started: it is dropped, so code after the
  `.await` in a handler on the page being left does not run.

### Internal

- `just check` and `just lint-strict` also build for wasm32, Android and iOS,
  where the browser-history module and the native-back hook compile.
- Runtime navigation tests beneath a real router, and compile-fail tests for
  every derive error.
- The commit hook rejects staged local shared-library dependencies.
- Publishing requires the selected commit's quality gate and verifies the
  parent archive on dry runs.

## [0.4.4] - 2026-10-08

### Added

- `use_route_transition_settled`: false until the transition that brought a
  component in has finished. A navigation animates only once the new page has
  rendered, so a page that draws a first screenful and the rest after the slide
  starts moving sooner and stutters less.

## [0.4.3] - 2026-09-28

### Fixed

- A phone's bottom tab bar no longer vanishes while a routed sheet rises over
  it or falls away. Only the page stayed on screen under a sheet, so chrome
  beside the page left a bare background until the transition ended. A shell
  with the new `ROUTE_TRANSITION_PAGE_FRAME_CLASS` around the page is captured
  as the page during sheet transitions, tab bar included; g3-ui's `TabLayout`
  carries it.

### Added

- `ROUTE_TRANSITION_PAGE_FRAME_CLASS`.

## [0.4.2] - 2026-09-28

### Fixed

- Navigation no longer hangs on a page the browser does not paint: a
  background tab, or an occluded window or preview pane that still reports
  itself visible. The browser captures the old page on its next rendering
  opportunity and only then runs the update that changes the route, so
  neither happened and `animated_navigate` never returned. If the update has
  not started within a second, the transition is skipped, which still runs
  it: the route changes without motion.

## [0.4.1] - 2026-09-22

### Fixed

- Persistent chrome was stacked *below* a routed sheet, contradicting the
  documented promise that it "stays in place above all other snapshots, such
  as a desktop rail beside a rising sheet". A sheet covered a desktop
  navigation rail for the length of the transition, and the live rail then
  popped back on top the moment the transition ended. The sheet-specific
  `z-index` overrides are gone, so persistent chrome now outranks the overlay
  as documented. Chrome that a sheet *should* cover, such as a phone's bottom
  tab bar, must not be marked persistent; mark it only at the widths where it
  should stay reachable and let it fall back into the base region elsewhere.

## [0.4.0] - 2026-09-21

### Added

- `use_browser_history_transitions::<Route>()` animates the browser's Back and
  Forward buttons on the web. It is opt-in: call it in the component that
  renders the router. It wraps the renderer's history and delays the router
  update until the old page has been captured. Traversals the browser already
  animated (`hasUAVisualTransition`) are not animated again.
- `RouteTransitionPersistent` and `ROUTE_TRANSITION_PERSISTENT_CLASS` mark
  chrome that stays in place during every transition, such as a desktop
  navigation rail. It paints above a rising sheet instead of dimming with the
  page, and fades when only one route renders it. The `persistent` snapshot
  name can also be set directly inside a breakpoint.

### Changed

- `use_native_back_navigation` and
  `use_native_back_navigation_with_interception` now work on iOS as well as
  Android. With `native-back` enabled, an iOS swipe in from the left edge runs
  the same animated router pop as Android's Back, using the iOS bridge that
  `g3-native-plugins` provides. At the root the swipe does nothing, as before.
- Replaced the `#[route_transitions]` attribute with the idiomatic
  `#[derive(RouteTransitions)]`. The derive registers `#[transition(...)]` and
  carries the complete option reference so rust-analyzer can show it on hover.
- Rescoped route metadata by responsibility: `layer = stack_root`,
  `layer = stack_page`, `layer = sheet`, `peers(...)`,
  `forward_to`, `history = replace`, and `handoff_from` replace the ambiguous
  `root`, `pushed`, `cover`, `push`, `forward`, `replace`, and
  `replaces` spellings.
- Renamed `NavigationAnimation` to `NavigationTransition`; its variants are now
  semantic (`Forward`, `Backward`, `PresentSheet`, `DismissSheet`, and
  `CrossFade`) rather than encoding CSS direction or implementation details.
- Renamed route layers to `StackRoot`, `StackPage`, and `Sheet`, and
  renamed `Platform::Md` to `Platform::Material`. The corresponding platform
  data value is now `material` instead of `md`.
- Renamed the setup components to `RouteTransitionApp` and
  `RouteTransitionStyles`, and the explicit region components to
  `RouteTransitionBaseRegion` and `RouteTransitionOverlayRegion`. Their public
  class constants and CSS selectors now use the same region vocabulary.
- Renamed Back helpers to `try_animated_back` and
  `animated_back_or_navigate`, making the latter's fallback navigation explicit.
- Renamed public motion custom properties around the same vocabulary, including
  `--route-transition-stack-duration` and `--route-transition-sheet-duration`.
- Removed the unused route-level morph/zoom transition and its stylesheet.
- Renamed the `data-route-transition` values to match the enum: `fade`,
  `push-left`, `push-right`, `cover-up`, and `uncover-down` are now
  `cross-fade`, `forward`, `backward`, `present-sheet`, and `dismiss-sheet`.
  The sheet snapshot is now named `overlay` instead of `cover`, and internal
  `md-` keyframes use `material-`.
- `CrossFade` now gives the base region the same fade as the root snapshot
  (the outgoing image fades while the incoming one stays opaque) instead of
  the browser's default cross-fade.
- The derive rejects repeated transition arguments and `forward_to` pointing
  at its own variant.

### Documentation

- Rewrote the README and crate rustdoc as a consumer guide: the full rule
  order with history behavior, layer pairs that cross-fade, the Back table
  and where Back differs from forward navigation, which snapshot regions each
  transition animates, layout rules for pages, sheets, and segments, the CSS
  contract (attributes, values, snapshot names, custom properties, global
  styles), and a CSS migration table.
- The quick-start example is now a compiled doctest.

### Fixed

- Native Back only worked once per launch. Dioxus's Android and iOS renderers
  close an `eval` channel when its script returns, so the bridge never
  received Rust's reply to the first press and ignored every press after it.
  The bridge now stays alive until it is replaced.

- `animated_navigate` and `try_animated_back` no longer call the
  `use_navigator` hook from inside async tasks, which added a hook slot to the
  calling component on every navigation.

- iOS sheet dismissal now derives its exposed presentation backdrop from the
  incoming page, preventing a light outgoing sheet from flashing behind a
  dark-mode page during sheet dismissal.

## [0.3.0] - 2026-09-13

### Added

- `#[transition(replaces = Route)]` hands a route off to another. Navigating
  from a listed route replaces its history entry and animates by the
  destination's layer, so a cover opened from another cover rises instead of
  fading, and Back returns to the page under both instead of reopening the first.
- Transitions publish `data-route-transition-from` and
  `data-route-transition-to` on `<html>` for their duration, set before the
  outgoing snapshot and cleared afterwards. `to` is omitted on Back, whose
  destination is unknown until the router pops. App CSS can use them to scope
  snapshot naming to the routes a transition moves between.

## [0.2.0] - 2026-09-08

### Changed

- The executable transition showcase now lives in the `g3-ui` playground, so
  every recorded transition uses the real component library instead of a
  second set of standalone demo components.
- Spatial page and cover snapshots now clip to the app shell's resolved bounds,
  so transitions stay inside embedded frames such as the playground phone.
- The transition runtime now carries the outgoing document and route-surface
  colors into the document-level snapshot tree. Cover transitions retain the
  surrounding site's background, and iOS sheet scaling no longer exposes a
  white backdrop behind dark-mode pages.
- The route playground now uses the published `g3-ui` shell, theme, and
  segmented control while continuing to exercise this crate's low-level
  snapshot markers directly.
- `replace` now governs history only, not motion. It still yields
  `NavigationAnimation::None` on its own, but a variant that declares both
  `replace` and `push` slides left or right *and* replaces the history entry,
  instead of the replace short-circuit discarding the push ordering. This is
  what a segmented control needs: the body tracks the selected tab while Back
  leaves the screen rather than retracing every tab the user touched. Routes
  declaring `replace` without `push` are unaffected.

## [0.1.0] - 2026-09-06

Initial release.

- Added the optional `native-back` integration with `g3-native-plugins`,
  including hooks that connect Android system Back directly to animated Dioxus
  router history without app-specific Rust/JavaScript bridges.
- Added `try_animated_go_back`, which preserves the operating system's root
  behavior when no router history exists.
- Back animation selection now depends only on the current route layer rather
  than a fallback route that may not be the actual history destination.
- Added `root` and `pushed` route layers plus directed `forward` edges for
  navigation-stack transitions.
- Added `replace` route metadata so same-page query/filter updates replace
  browser history without animating.
- Added layer-aware back animations while continuing to pop the browser's
  actual previous entry through the Rust/JavaScript acknowledgement bridge.
- Added `RouteTransitionPage` for one stable full-viewport snapshot around
  shells with nested transition markers.
- Made iOS and Material peer fades the same faster cross-dissolve, and made
  Material sheet dismissal faster with full downward travel.
- Route-owned View Transition helpers for Dioxus Router: `animated_navigate`,
  the `RouteTransitions` trait, and the `route_transitions` macro.
- Eight navigation animations (fade, push, cover/uncover, morph) that each
  render with iOS or Material motion depending on the active `Platform`.
- `RouteTransitionProvider` and `RouteTransitionRoot` for wiring the
  stylesheet and layer classes.
- Honors `prefers-reduced-motion`, falling back to an immediate navigation.
