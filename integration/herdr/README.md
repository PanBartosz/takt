# Herdr adapter for custom mods

The default Takt installation does not patch Herdr. The integration here is a **developer reference** for people maintaining their own GPUI mods. The maintainer's mod sources and their local role patch are intentionally outside the public tree. Unmodified Herdr can still use ordinary discovery and visual fallback.

The tested setup uses Herdr-app 0.1.21. Its user pane mod imports `listen` and `terminalHints` from [takt.js](takt.js) alongside [terminal.js](terminal.js). The mod calls `listen(cx)` during initialization and attaches `terminalHints(root, pane, size)` when rendering a pane. Annotate your own actionable controls with GPUI roles. See the [adapter](../../src/ax/gpui.rs) for expected regions and clipping.

The optional relay expects `~/.local/bin/herdr-app` and a mod at `~/.config/herdr-app/mods/personal-pane/takt.js`. It asks for a fresh accessibility frame, keeping the Herdr control socket outside the main daemon sandbox. Terminal text stays inside the mod. Takt sees geometry and invokes Ctrl + click so Herdr and its link handler resolve the destination. Space L exposes possible link captions. Copying terminal contents with Space Y is intentionally unavailable.

`node --test tests/herdr.mjs` exercises the text-to-cell mapping on synthetic data without Herdr. The integration installer and `tests/herdr-install.py` require a locally supplied `roles.patch` for a matching mod tree. Do not apply a patch from another profile. `tests/wayland.sh --herdr` also needs the local mods, layout, Herdr-app and herdr-core. These tests are separate from portable CI.

[Notes on the original mod setup in Polish](README.pl.md)
