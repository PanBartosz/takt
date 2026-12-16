# How Takt selects targets

A user service holds the Wayland connection. Each CLI invocation loads the current configuration, locale and palette and sends a request over a private Unix socket. The overlay receives keyboard events from the compositor while active. It has an empty pointer input region.

1. [Desktop geometry](../src/desktop.rs) reads the active workspaces and clients from Hyprland. Window rectangles are clipped to each output and obstacles are subtracted before scanning.
2. [AT-SPI discovery](../src/ax.rs) matches processes and frames, prefers Collection and falls back to walking the accessible tree. It filters roles and state, corrects scaling and reduces duplicate wrappers. Independent windows have their own D-Bus connections. The 60 ms AT-SPI budget allows up to 28 ms for registry discovery and up to 46 ms for concurrent window queries. Each millisecond of discovery beyond 14 ms reduces the time available for the windows by one millisecond. The GPUI adapter allows an extra 36 ms for a repaint. Capture and rendering have separate costs.
3. [Adapters](../src/adapters.rs) can refine a snapshot. In Auto, missing controls or uncovered regions may lead to screen capture. [Capture](../src/capture.rs) requests one bounding rectangle per output containing the requested regions. [Visual detection](../src/vision.rs) processes only the crops. Multiple crops can therefore share a buffer containing pixels between them. The pipeline uses edges, connected components, shape heuristics and grouping. It does not transcribe screen text.
4. [Label memory](../src/labels.rs) reserves pins before reusing object identities and then approximate positions. It allocates free prefix-tree branches to new targets. A dense change can force relabeling. [Placement](../src/badges.rs) is a separate step, so moving a badge does not change the click point.
5. [Session handling](../src/app.rs) rejects late scan results with generation numbers. The overlay can narrow visible labels locally. Before activation the daemon verifies window identity and geometry. Browser handles and Herdr links have additional checks. [Wayland input](../src/platform.rs) sends virtual pointer events. Native Ctrl + click also requires the virtual keyboard protocol.

## Extend one application

Implement the compile-time `Adapter` trait and list the implementation before the catch-all `Standard` adapter. Keep identification in `supports`, list capabilities for `takt adapters` and bound work by the supplied deadline. Return early with the original snapshot if the provider is unavailable or ambiguous. Never substitute unverified screen coordinates from another window.

- `enrich` receives one window and its accessibility snapshot. Keep visible native controls and validate every extra rectangle.
- `fallback` returns `None` for ordinary rules, an empty vector for no capture, or specific clipped areas.
- `refine` postprocesses one visual crop in its own local logical coordinates.
- Preserve the separation between metadata in public reports and provider handles kept in memory. Add a fallback test, a stale-selection test and an isolated interaction test.

[Brave](../src/browser.rs) demonstrates an optional external provider. [Herdr](../src/ax/gpui.rs) demonstrates a compositor-aware accessibility refresh. Runtime loading of arbitrary plugins is outside the present API.
