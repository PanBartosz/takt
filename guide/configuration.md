# Configuration

The CLI reads `$XDG_CONFIG_HOME/takt/config.json` (normally `~/.config/takt/config.json`) at each invocation. You can start with an empty JSON object. Unknown settings and invalid ranges are rejected. No restart is required.

```sh
takt profiles | jq .active
takt set --session scope=all layout=mixed size=14
takt preview
takt reset
takt set scope=window stable=true
```

`set` merges keys into the saved configuration, writes it atomically, and ends any temporary trial. `set --session` merges into the currently active settings for this Hyprland instance. `reset` only clears the temporary override. `session` and `save` accept a complete JSON object, with missing keys reset to defaults. Use `takt profiles` to inspect defaults and preset options. The `preset` field is a display name. To load an entire preset, use its options.

```sh
takt session "$(takt profiles | jq -c '.presets[2].options')"
takt set --session 'visual_apps=["my-canvas-app"]'
takt preview --layout corner --scope screen
```

Use `takt settings` to open the integrated panel when installed. Otherwise it opens the JSON file with `xdg-open`. Set `TAKT_LANG=en` or `TAKT_LANG=pl` on the launcher to override the locale used for overlay text and the preset catalog. The optional Quickshell reference panel has Polish UI strings.

## Detection and scope

| Key | Default | Meaning |
|---|---|---|
| `scope` | `screen` | `window`, active `screen` or `all` monitors. The recursive grid operates on one output at a time |
| `mode` | `hints` | `hints` or `recursive_grid` |
| `strategy` | `auto` | Use per-window fallback, `atspi` for accessibility only, or `vision` for image detection |
| `targets` | `compact` | Group phrases, prefer `controls` or separate `words` in visual mode |
| `visual_apps` | `[]` | Classes that should use visual detection in Auto. Compare with the class names from `takt query` |
| `bar` | `true` | Include the top bar in screen scans when available |
| `browser` | `true` | Allow an installed Brave adapter in Auto. The installer does not install it by default |

One-shot options include `--scope`, `--strategy`, `--targets`, `--mode`, `--layout`, `--no-bar` and `--filter all|fields|buttons|links|windows`. Semantic filters explicitly request accessible roles, even when the regular strategy is visual.

## Labels and motion

| Key | Default | Meaning |
|---|---|---|
| `alphabet` | `asdfgqwerthjklyuiopn` | 2–26 unique lowercase ASCII letters. Put the easier keys first in each half |
| `alternate` | `true` | Alternate between halves of the alphabet. Requires at least four letters |
| `stable` | `true` | Reuse codes when a target survives a fresh scan |
| `adaptive` | `true` | Consider easier codes after 6, 18, 54 and 162 uses. Counts exclude passwords, links, pinned and visual targets |
| `layout` | `classic` | Reflow centered labels as you type. `corner` anchors the upper left and `mixed` favors the left on wide controls |
| `reverse` / `mixed_reverse` | `false` / `true` | Spread first letters for classic and corner / for mixed |
| `placement` | `top` | `top`, `center` or `bottom`. Corner always uses the top left |
| `size` / `padding` | `12` / `3` | Font size 9–19 and extra horizontal padding −2…3 |
| `font` | `JetBrainsMono Nerd Font Mono` | Font family. Set `font=monospace` for a portable fallback |
| `quiet` / `color` | `true` / `""` | Use a subdued fill or set a fixed `#RRGGBB` label color |
| `outline` / `highlight` | `true` / `true` | Outline targets and highlight matches while typing |
| `ring` / `smooth` | `true` / `true` | Click feedback and brief pointer glide |
| `transitions` | `true` | Fade discarded hints when animations are enabled |
| `modifiers` | `false` | Shift on the last letter for right click, Ctrl for middle click |

The shipped palette works by itself. If present, `desktop-theme/current/palette.json` and `desktop-style/current/style.json` under the config directory supply colors, control radius and animation preference. These are optional read-only inputs.

## Inspect data

```sh
takt adapters
takt status
takt memory
takt query --scope all | jq '.windows[] | {class, adapter, via, api, visual, api_us, vision_us}'
```

`query` returns the current overlay while it is open. Otherwise it runs a fresh scan which may seed stable labels without recording a selection. The service stores pins and local usage in `$XDG_STATE_HOME/takt/preferences/bindings.json` (normally `~/.local/state/takt/preferences/bindings.json`). `takt forget usage` and `takt forget pins` erase the corresponding data. Disable learning with `takt set adaptive=false`.

If a window falls back to visual detection, check `via`. A `no-bus` result indicates a registry lookup failure, `registry-timeout` means discovery exhausted its budget, and `timeout` refers to an individual window. The top-level `registry_us` records discovery time in microseconds.

[Key reference](usage.md) · [Data handling](../SECURITY.md)
