# Data handling and security reports

Takt can drive the desktop. Run it as your normal user. Bind a deliberate activation key, review the target before typing the final letter, and use preview to test layouts.

- The bundled systemd unit starts a bubblewrap sandbox. It exposes the Wayland display, the compositor IPC socket, AT-SPI when available, Takt's own sockets, the optional Brave bridge, runtime dependencies and a writable private preferences directory. It does not grant raw input devices or network access. The compositor protocols themselves are powerful. A foreground `takt serve` has the launching user's ordinary process access.
- Auto and visual modes can read screen pixels. Temporary capture buffers can include intervening pixels when several regions share an output. Takt does not save screenshots or send them to a server. Select `takt set strategy=atspi` to disable capture in regular scans.
- Local selection history stores hashed identities, codes and bounded counts. Hashing is not encryption. Disable learning and erase counters using `takt set adaptive=false` and `takt forget usage`. Erase pins separately with `takt forget pins`.
- Only an explicit copy action requests a selected label or URL for `wl-copy`. Clipboard managers can retain copied text. The optional Brave extension can read the DOM of visible HTTP(S) pages. The native host and optional Herdr relay run outside the main sandbox. See [Brave](integration/brave/README.md) and [Herdr](integration/herdr/README.md).
- Visual detection and stale native controls can lead to incorrect clicks. Avoid destructive actions based solely on a remembered code.

For a suspected vulnerability, use [private vulnerability reporting](https://github.com/PanBartosz/takt/security/advisories/new). Include a minimal synthetic example, affected version and environment. Do not post private screenshots, terminal output, browser profiles, keys or tokens in public issues. For ordinary hint detection problems use the issue templates.
