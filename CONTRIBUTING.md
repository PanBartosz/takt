# Contributing to Takt

Use the [architecture guide](guide/architecture.md) to find the appropriate layer. Keep the standard install independent of private shell components. Test control coverage, label churn and latency separately. A smaller label count alone can hide a regression.

## Local checks

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked --release
./scripts/build.sh
python3 tests/themes.py
node --test tests/herdr.mjs
python3 benchmarks/replay.py
python3 benchmarks/site.py
python3 tests/project.py
```

The theme test uses public fixtures on a clean machine and can use local theme/style TOML profiles when present. The site in `docs/` is static. Serve it with `python3 -m http.server 8080 --bind 127.0.0.1 --directory docs`. Test typing SJ, switching detection modes, the gallery, all four datasets and a point-map permalink. Check keyboard navigation, reduced motion and a narrow viewport.

Use the [collection guide](benchmarks/lab/README.md) for a new study. Run `python3 benchmarks/site.py` after changing the measurements and commit both generated files, `docs/results.json` and `docs/points.json`. Check the published claims, sample counts, versions and links against the replay before changing expectations in `tests/project.py`.

## Desktop tests

`tests/wayland.sh` creates an isolated nested session with Sway, Hyprland, GTK and a virtual pointer. It needs a DRM render node, bubblewrap, D-Bus, GTK3, PyGObject, GCC, libxkbcommon, Wayland development files and wl-clipboard. Set `SWAY_PREFIX` to an installation prefix and `RENDER_NODE` to a render device if needed. The fixtures expect Hyprland's Lua configuration and the tested Arch paths.

`tests/wayland.sh --brave-base` and `tests/wayland.sh --brave` use a temporary profile with local HTTP fixtures, the Arch Brave launcher and `/opt/brave-bin`. The optional [Herdr environment](integration/herdr/README.md) has additional local prerequisites. Never run the inner fixture scripts directly against a personal session.

## Send a change

Include a synthetic reproduction, intended target and test result. For geometry bugs report scale and layout. Avoid personal window titles, screenshots of real conversations, browser profiles and dumps of accessibility trees. Please keep changes focused and retain upstream license notices.

## Release checklist

Build from a clean tagged commit using `./scripts/build.sh`, then `./scripts/package.sh`. Test `python3 tests/install.py target/dist/takt-v*-linux-x86_64.tar.gz` against the generated archive. Verify the checksum, CI, Pages deployment and release links. The package includes the repository sources and the same executable used for local installs. Release signing is not currently configured.
