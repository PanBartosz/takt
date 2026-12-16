# Install Takt

[Overview](../README.md) · [Controls](usage.md) · [Configuration](configuration.md)

## Requirements

- A running **Hyprland** session with its IPC socket and a Wayland display. The tested setup is Arch Linux on x86-64, Hyprland 0.57.2, two 4K monitors at scale 5/3. Other distributions with the same interfaces may work.
- The release archive targets Linux x86-64, glibc 2.39+, Cairo and libsystemd. Check with `getconf GNU_LIBC_VERSION`. Build locally if you use an older libc.
- The installer uses Python 3.10+. The user service uses systemd, Bash, bubblewrap, coreutils, GLib tools (`gdbus`, `gsettings`) and a conventional merged `/usr`. A readable sans or monospace font is enough. Fontconfig substitutes missing fonts.
- Install AT-SPI and a session D-Bus for semantic hints. Install `wl-clipboard` for copying and `xdg-utils` for the default settings editor. Rofi, Quickshell and the browser extension are optional.

On Arch Linux the relevant packages are listed below. Install any you are missing with your usual package manager.

```text
python  bash  coreutils  systemd  glib2  cairo  at-spi2-core
gsettings-desktop-schemas  bubblewrap  wl-clipboard  xdg-utils  ttf-dejavu
```

## Prebuilt archive

Download the archive and checksum file from the [same release](https://github.com/PanBartosz/takt/releases/tag/v0.2.0) into one folder. The checksum detects damaged or inconsistent downloads. It is not a signature.

```sh
sha256sum -c SHA256SUMS &&
tar -xzf takt-v0.2.0-linux-x86_64.tar.gz &&
cd takt-v0.2.0-linux-x86_64 &&
python3 install.py &&
python3 install.py --apply --start &&
~/.local/bin/takt doctor &&
~/.local/bin/takt preview --scope window
```

Only continue if verification succeeds. Run these commands as your desktop user. The first installer call lists changes. With `--apply` it writes five files and an installation manifest. Adding `--start` imports the current display and Hyprland instance into the user manager, enables the service and restarts **Takt**. Finish any active hint selection first. Press Esc to exit preview.

## Build from source

Use Rust and Cargo 1.96+, a C toolchain, pkg-config, Cairo and libsystemd development files. On Arch these come from `base-devel`, `rust` or `rustup`, `cairo` and `systemd-libs`. On Debian-family build hosts look for `build-essential pkg-config libcairo2-dev libsystemd-dev`.

```sh
git clone https://github.com/PanBartosz/takt.git
cd takt
git switch --detach v0.2.0
./scripts/build.sh
python3 install.py --apply --start
~/.local/bin/takt doctor
```

For a foreground test without systemd, run `target/release/takt serve` in one terminal and `target/release/takt preview` in another. Stop the foreground process with Ctrl+C before starting the service. This route runs outside the bundled sandbox and keeps preferences under the runtime directory unless `TAKT_MEMORY` is set.

## Bind a key

Choose **one** unused key. Takt does not register a global shortcut itself. For the Lua configuration used during testing, add this example to the file where you declare keybindings.

```lua
hl.bind("Insert", function()
    hl.exec_cmd("~/.local/bin/takt run")
end, {description="Takt keyboard hints"})
```

For configurations using Hyprlang syntax the equivalent is

```ini
bind = , Insert, exec, ~/.local/bin/takt run
```

See [Hyprland keybindings](https://wiki.hypr.land/Configuring/Binds/) for the syntax supported by your installation. Avoid binding an unmodified letter or Enter globally. If you have no Insert key, choose a chord such as `SUPER + F` after checking for conflicts. The desktop entry also works in a launcher. `Space P` opens settings when invoked via `takt run`.

If Hyprland starts without activating `graphical-session.target` or starts it before the user manager receives the display environment, run the following from the Hyprland session startup hook.

```sh
systemctl --user import-environment WAYLAND_DISPLAY HYPRLAND_INSTANCE_SIGNATURE
systemctl --user restart takt.service
```

## Check accessibility

Run `takt query --scope all --strategy atspi`. A positive `api` count means that window supplied controls. The optional command below changes a desktop-wide setting, so record the previous value if you plan to revert it.

```sh
gsettings get org.gnome.desktop.interface toolkit-accessibility
gsettings set org.gnome.desktop.interface toolkit-accessibility true
```

Some applications need a full restart after a change. For an isolated comparison launch an affected app with `GTK_A11Y=atspi` (GTK), `QT_LINUX_ACCESSIBILITY_ALWAYS_ON=1` (Qt) or `--force-renderer-accessibility` (Chromium/Electron). Toolkit support varies. Test one application first. Some apps change their UI in accessibility mode. Takt does not set the screen reader flag.

## Troubleshooting

| Symptom | Check |
|---|---|
| No overlay | Run `~/.local/bin/takt doctor` inside Hyprland. Inspect `systemctl --user status takt.service` and `journalctl --user -u takt.service -n 40`. Verify the keybinding separately with `takt show`. |
| Service skipped after login | Import both session variables and restart the service as above. The wrapper expects a `wayland-N` display, user namespaces and the usual Hyprland socket location. |
| Labels on individual words | Compare `takt query --strategy atspi` and `takt query --strategy auto`. If only visual detection works, try `takt set --session targets=controls`. |
| Blank filter | Filters require roles. Try Space twice for the regular view or Space G for a precise point. An app with no visible input field can correctly yield zero fields. |
| Wrong location after scrolling | Press Enter for a fresh scan. Include display scale, window layout and `via` in a report. |
| Clipboard unavailable | Check that `/usr/bin/wl-copy` exists and the selected element exposes a name or URL. |
| Too many hints | Try `takt set --session scope=window bar=false`. Run `takt reset` to end the trial. |
| Composer or game rejects virtual input | Check support for layer shell, virtual pointer and screencopy. Takt cannot bypass an app's restrictions. |

## Upgrades and removal

Install an updated archive with the same command. The installer checks that the new executable can start before restarting the service. If the loader fails, the previous executable is restored. Default paths are `~/.local/bin/takt`, `~/.config/takt/sandbox`, `~/.config/systemd/user/takt.service`, two launchers under `~/.local/share/applications` and a manifest under `~/.local/state/takt`. XDG config, data and state overrides are honored. Keep them consistent across updates. Modified files require an explicit `--replace`, which saves backup copies first.

```sh
python3 install.py --remove
python3 install.py --remove --apply
```

The installer stops and disables the managed user unit when the session bus is available, then removes unchanged managed files. It leaves local edits, settings, pins, counts, optional integrations and your keybinding in place. If installed, [disable the Brave launcher entry](../integration/brave/README.md) separately. Remove your binding from the compositor when finished.
