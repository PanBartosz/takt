<div align="center">

<img src="docs/assets/mark.svg" width="56" alt="">

# Takt

**Type a short label to click anywhere on your Hyprland desktop.**

[Try the demo](https://panbartosz.github.io/takt/#demo) · [Download](https://github.com/PanBartosz/takt/releases/latest) · [Install](guide/install.md) · [Key reference](guide/usage.md) · [Benchmarks](BENCHMARK.md) · [Po polsku](guide/PL.md)

[![CI](https://github.com/PanBartosz/takt/actions/workflows/ci.yml/badge.svg)](https://github.com/PanBartosz/takt/actions/workflows/ci.yml)
![Rust 1.96+](https://img.shields.io/badge/Rust-1.96%2B-263d31)
![Hyprland](https://img.shields.io/badge/Linux-Hyprland-d0fc58)
[![MIT](https://img.shields.io/badge/license-MIT-263d31)](LICENSE)

[<img src="docs/assets/demo.png" width="740" alt="Simulated desktop with short keyboard labels over a file manager and player. Type SJ to start the player in the interactive demo.">](https://panbartosz.github.io/takt/#demo)

<sub>Interactive simulation · Try <kbd>S</kbd> <kbd>J</kbd> in the browser. No installation or desktop access required.</sub>

</div>

## Why Takt?

A file manager knows that “Open containing folder” is one button. A screenshot can make it look like three targets. On a dense screen, those extra labels hide the interface and make the useful codes longer. Meanwhile, an editor next door may draw its whole canvas without exposing any buttons at all.

Takt makes the choice **per window**. It first asks Linux accessibility (AT-SPI) for controls and their bounds. When information is missing, it can detect shapes and text in the affected window or region. A stalled provider in one app can time out while the others keep their semantic targets.

- **Jump into a conversation.** Press <kbd>Space</kbd> <kbd>F</kbd> to isolate text fields across visible apps.
- **Work across monitors.** Share one alphabet across both screens, or choose a window first with <kbd>Space</kbd> <kbd>W</kbd>.
- **Keep your hands on a small keyboard.** Pick the letters, alternate hands, keep labels stable between scans and pin your own codes.
- **Reach the awkward cases.** Hover, copy a URL, drag between windows, scroll or zoom into a precise point with a recursive grid.
- **Keep processing local.** Rust, Wayland and AT-SPI. The core needs no model, cloud account or browser extension. You can turn off both screen capture and usage learning.

## Quick start

**Linux x86-64 · Hyprland · Wayland.** Tested on Arch Linux with Hyprland 0.57.2. The prebuilt archive requires glibc 2.39 or newer. [Check runtime packages](guide/install.md#requirements) or [build from source](guide/install.md#build-from-source).

Download [the archive](https://github.com/PanBartosz/takt/releases/download/v0.2.0/takt-v0.2.0-linux-x86_64.tar.gz) and [SHA256SUMS](https://github.com/PanBartosz/takt/releases/download/v0.2.0/SHA256SUMS) into the same folder. From a terminal in Hyprland, run as your desktop user.

```sh
sha256sum -c SHA256SUMS &&
tar -xzf takt-v0.2.0-linux-x86_64.tar.gz &&
cd takt-v0.2.0-linux-x86_64 &&
python3 install.py --apply --start &&
~/.local/bin/takt doctor &&
~/.local/bin/takt preview --scope window
```

Preview cannot click. Press <kbd>Esc</kbd> to close it. [Bind a free key](guide/install.md#bind-a-key) to `~/.local/bin/takt run`. The installer leaves your compositor bindings alone.

| While hints are visible | What happens |
|---|---|
| Type a label | Click on the last letter |
| Space F / B / A | Show text fields, buttons or links |
| Space W | Choose a window, then a control |
| Space Y / H / M | Copy an address or name, hover, or middle click |
| Space K | Pin or remove a personal code |
| Space S / G | Scroll or open the recursive grid |
| Space, Enter, Esc | Open actions, refresh, or cancel |

[Full controls](guide/usage.md) · [Configuration](guide/configuration.md) · [Troubleshooting](guide/install.md#troubleshooting) · [Privacy](SECURITY.md)

## How does it compare?

| Start with | When you want |
|---|---|
| **Takt** | Hyprland-specific handling of visible windows, semantic filters, visual fallback and sticky labels in one overlay |
| [Neru](https://github.com/y3owk1n/neru) | A cross-platform tool with hints, grids, Vim-style navigation and multiple detection strategies |
| [wl-kbptr](https://github.com/moverest/wl-kbptr) | Wayland pointer control with selectable areas you can supply yourself or detect visually |
| [Vimium](https://github.com/philc/vimium) | Browser-native navigation, including history, frames, tabs and bookmarks |

In an earlier **20-view test** on one desktop, Takt Auto reached more reference targets with fewer labels than the tuned Neru segment build we used. The result depends on the application and detection mode.

| Same 10 sites and 10 apps | Takt Auto | Neru segment, tuned |
|---|---:|---:|
| Reference targets reached | 1,199 / 1,203 | 1,044 / 1,203 |
| Labels on screen, summed | 1,635 | 3,528 |
| Duplicate hits inside reference targets | 40 | 395 |
| Median of per-view query medians | 12.8 ms | 49.6 ms |

Neru reached more controls in **Firefox and GIMP**, and led on coverage in a separate visual-only test. The app reference partly uses AT-SPI, which favors Takt. Query time excludes rendering. The comparison predates this release and does not rank every mode or current upstream build.

[Explore the chart](https://panbartosz.github.io/takt/#compare) · [Read the methods and per-view results](BENCHMARK.md) · [Recalculate from recorded geometry](benchmarks/replay.py)

## Fit and limits

Takt is built around Hyprland IPC. Other compositors and X11 sessions are outside the current support matrix. Custom canvases, stale accessibility trees, overlapping popups and pages changing mid-selection can all produce missed or misplaced targets. Use Enter to rescan. If a click matters, check the target first.

The standard install works without Quickshell, Herdr, a particular keyboard or a theme framework. The optional [Brave integration](integration/brave/README.md) checks visible page elements before activation. The [Herdr mod adapter](integration/herdr/README.md) and [Quickshell panel](integration/quickshell/README.md) are integration references for custom setups.

## Development

[Contributing and tests](CONTRIBUTING.md) · [Architecture and adapters](guide/architecture.md) · [Changes](CHANGELOG.md) · [Report a bug](https://github.com/PanBartosz/takt/issues/new/choose)

Takt is distributed under the [MIT license](LICENSE). The visual detector builds on work from [Neru](LICENSE-Neru). The site uses [Manrope](docs/assets/Manrope-OFL.txt) under the SIL Open Font License.
