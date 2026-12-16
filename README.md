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

A file manager knows that the icon and the words “Open containing folder” belong to one control. An image detector may offer a different key for every word. More labels cover more of the screen and can turn a two-letter code into three. Yet a drawing app beside it might expose only a toolbar to Linux.

**Takt Auto mixes two ways of finding targets in one overlay.** It asks each window for its controls through AT-SPI, the Linux accessibility interface. It keeps usable answers, then looks for shapes and text in windows or regions where that information is missing. A slow or inaccessible app can fall back independently.

[<img src="docs/assets/files-auto.png" width="850" alt="Real GNOME Files capture. Takt gives Browser.js a single L label.">](https://panbartosz.github.io/takt/#screens)

*GNOME Files on Hyprland. Compare [one label on Browser.js](docs/assets/files-auto.png) with [three from visual detection alone](docs/assets/files-vision.png). Or [switch detection methods in a two-window experiment](https://panbartosz.github.io/takt/#how).*

### What you can do with one shortcut

Run `takt run`, then type the letters on a control. For more precise actions, start with Space.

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

[<img src="docs/assets/benchmark.png" width="850" alt="The same 37 controls reached on the Neru documentation page, with 63 candidates from Takt Auto and 290 from Neru Segment. View both maps.">](https://panbartosz.github.io/takt/benchmarks.html?set=web&view=web-neru&vs=segment#map)

On the [Neru documentation page](https://panbartosz.github.io/takt/benchmarks.html?set=web&view=web-neru&vs=segment#map), Takt Auto and Neru Segment both reached **all 37** reference controls. Takt returned **63** candidate points across the window. Neru Segment returned **290**. The map shows where those extra points fall, including clusters on lines of text.

We tested public releases on **10 sites and 10 apps** under Hyprland at 166.7% scale. Each candidate is a potential click location. A control counts once if any candidate center falls inside it.

| Selected modes · 17 Dec 2026 | Controls reached | Candidates | Duplicate hits | Warm query |
|---|---:|---:|---:|---:|
| **Takt 0.2.0 Auto** | **792 / 801** | **1,632** | **15** | **13.08 ms** |
| [Neru 1.64.0](https://github.com/y3owk1n/neru/releases/tag/v1.64.0) AXTree | 193 / 801 | 1,547 | 73 | 28.25 ms |
| Neru 1.64.0 Segment | 777 / 801 | 5,484 | 1,170 | 54.32 ms |
| [Hints 0.1.1](https://github.com/AlfredoSequeida/hints/releases/tag/0.1.1) | 212 / 801 | 2,602 | 112 | — |
| [wl-kbptr 0.4.1](https://github.com/moverest/wl-kbptr/releases/tag/v0.4.1) Detect | 796 / 801 | 6,112 | 1,302 | — |

- **Density.** Auto returned 70% fewer candidates than Segment while reaching 15 more controls. wl-kbptr reached four more than Auto with 3.75 times as many candidates. On the [120 sampled app controls](https://panbartosz.github.io/takt/benchmarks.html?set=apps), wl-kbptr led with 119. Segment reached 115 and Auto reached 112.
- **Scale matters.** At 166.7% some coordinates in Neru AXTree and Hints fell outside the window. At [100% on the same sites](https://panbartosz.github.io/takt/benchmarks.html?set=scale1), both reached 667 of 681 controls. Auto reached 680 at each scale.
- **When mixing helps.** Accessibility alone already reached 791 of 801 here. Auto also found the [Documents row in Archive Manager](https://panbartosz.github.io/takt/benchmarks.html?set=apps&view=apps-archiver&vs=api#map). In a separate test with accessibility disabled in one of two windows, Auto activated **24 of 24 buttons**. Accessibility alone could locate 12.

These are candidate positions from one machine. Tools may adjust or hide labels when drawing. Only the separate button test verifies actual clicks. Query times exclude drawing, and we omit timings where there was no comparable command. Web targets account for 681 of 801 checks. The report also gives each view equal weight.

[Explore nine modes and individual maps](https://panbartosz.github.io/takt/benchmarks.html) · [Read the protocol](BENCHMARK.md) · [Recalculate offline](benchmarks/replay.py)

### Which tool fits your workflow?

| Tool | A reason to try it |
|---|---|
| **Takt** | Combine accessible and custom-drawn windows across Hyprland monitors. Keep familiar labels, filter fields and choose a fallback for individual apps. |
| [Neru](https://github.com/y3owk1n/neru) | Use several detection strategies, grids and Vim-style navigation across platforms. |
| [Hints](https://github.com/AlfredoSequeida/hints) | Work in the focused window with an ordered list of accessibility and image backends. |
| [wl-kbptr](https://github.com/moverest/wl-kbptr) | Control the pointer on Wayland, detect regions visually or supply your own rectangles. |
| [Vimium](https://github.com/philc/vimium) | Work inside the browser with links, tabs, frames, history and bookmarks. It can coexist with Takt. |

## Fit and limits

Takt is built around Hyprland IPC. Other compositors and X11 sessions are outside the current support matrix. Custom canvases, stale accessibility trees, overlapping popups and pages changing mid-selection can all produce missed or misplaced targets. Use Enter to rescan. If a click matters, check the target first.

The standard install works without Quickshell, Herdr, a particular keyboard or a theme framework. The optional [Brave integration](integration/brave/README.md) checks visible page elements before activation. The [Herdr mod adapter](integration/herdr/README.md) and [Quickshell panel](integration/quickshell/README.md) are integration references for custom setups.

## Development

[Contributing and tests](CONTRIBUTING.md) · [Architecture and adapters](guide/architecture.md) · [Changes](CHANGELOG.md) · [Report a bug](https://github.com/PanBartosz/takt/issues/new/choose)

Takt is distributed under the [MIT license](LICENSE). The visual detector builds on work from [Neru](LICENSE-Neru). The site uses [Manrope](docs/assets/Manrope-OFL.txt) under the SIL Open Font License.
