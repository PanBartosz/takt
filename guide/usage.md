# Using Takt

Invoke `takt run` from your keybinding, or try `takt preview` for a click-free rehearsal. Uppercase labels represent letters. You can type them in lowercase. The final letter acts immediately. There is no confirmation key.

## Three workflows

1. **Reply in another app.** Invoke Takt, press Space then F, and type the label over its input. Use `takt set scope=all` if that app is on another display. For a busy desktop, start with Space W and choose a window first.
2. **Copy a URL.** Press Space A, then Space Y and type the link label. Takt asks for the URL or accessible name and sends it to the clipboard. The app supplies the data. A visual-only rectangle cannot supply text. Clipboard history may retain what you copy.
3. **Reach a control revealed by hovering.** Choose Space H and a label, wait for the control to appear, then invoke Takt again. If the interface is custom drawn, use Space G to narrow the area instead.

## Overlay keys

Press the keys in order. The letter following Space is a command.

| Key | Action |
|---|---|
| Esc or Insert | Cancel |
| Backspace | Erase one typed letter or go up a grid level |
| Enter | Refresh hints, or click the center in grid mode |
| Tab | Move to the next monitor |
| Period | Rotate overlapping labels in Corner layout |
| Space | Show the action menu |
| Space Space | Return to ordinary click and clear the semantic filter |
| Space F / B / A | Fields, buttons or links. Requires accessible roles or the Brave adapter |
| Space W | Pick a visible window, then a control. The first code never clicks |
| Space Y | Copy URL or accessible label |
| Space K | Pin or unpin a target |
| Space R / M / D | Right click, middle click or double click |
| Space H / L | Hover or Ctrl + click. Herdr also exposes possible terminal captions with L |
| Space C | Click repeatedly with a rescan after each selection. Esc exits |
| Space V | Drag. Select start and end. Tab may switch monitors between selections |
| Space S | Scroll with H/L horizontally and J/K vertically. U/D for larger steps |
| Space G | Recursive 3 × 3 grid. Use the rows QWE, ASD and ZXC. The smallest area clicks automatically |
| Space T | Cycle the display |
| Space P | Settings from `takt run` |

## Pins

Choose **Space K**, type the target's current label and enter one to four letters from your alphabet. Press Enter. A small vertical mark distinguishes pins. To unpin, enter the same flow, erase all letters with Backspace, then press Enter. Takt rejects overlapping prefixes, so a complete code is never also the start of another.

Pins suit toolbar controls with consistent geometry. After an application restart Takt matches the application, role and approximate position relative to the window. A different control can occupy the same spot. Browser extension pins also distinguish site origins. Avoid pinning changing list rows or destructive actions.

## When the screen changes

Stable labels help retain the same keys for surviving controls. Their coordinates are recomputed. Press Enter if you scroll or the app updates. Takt checks the window before acting and the optional Brave adapter checks the selected DOM node. A control that changes inside a native window without a geometry change can still be stale. Use Esc if in doubt.

[Configuration](configuration.md) · [Troubleshooting](install.md#troubleshooting)
