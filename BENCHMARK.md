# Linux keyboard hints on Hyprland

**17 December 2026** · [Interactive results and point maps](https://panbartosz.github.io/takt/benchmarks.html) · [Po polsku](guide/benchmark-pl.md) · [Run the lab](benchmarks/lab/README.md)

When you ask for keyboard hints, you need a point on the control you want. Ten points on that same control make it harder to find the right label. We measured both coverage and density, with a separate activation test for Takt’s mixed strategy.

On the [Neru documentation page](https://panbartosz.github.io/takt/benchmarks.html?set=web&view=web-neru&vs=segment#map), Takt Auto and Neru Segment both reached all 37 reference controls. They returned **63 and 290 points** respectively across the whole window. Segment put 35 additional points inside those controls, Auto just one. Unmatched points can still be useful, for example on the browser toolbar.

## Main results

At 3840 × 2160 and 166.7% scaling, ten sites supplied 681 controls and ten apps supplied another 120. **Reached** counts controls containing at least one candidate center. **Coverage** gives each control one vote. **View mean** gives each view one vote. **Duplicates** count additional centers on a control. **Outside** counts centers beyond the active window. All candidates count toward density, including duplicates and those outside the window. Query time excludes drawing.

| Mode | Reached | Coverage | View mean | Candidates | Duplicates | Outside | Query |
|---|---:|---:|---:|---:|---:|---:|---:|
| Takt Auto | 792 / 801 | 98.9% | 96.55% | 1,632 | 15 | 0 | 13.08 ms |
| Neru AXTree | 193 / 801 | 24.1% | 45.60% | 1,547 | 73 | 183 | 28.25 ms |
| Neru Segment | 777 / 801 | 97.0% | 96.78% | 5,484 | 1,170 | 0 | 54.32 ms |
| Hints | 212 / 801 | 26.5% | 52.84% | 2,602 | 112 | 785 | — |
| wl-kbptr Detect | 796 / 801 | 99.4% | 98.89% | 6,112 | 1,302 | 0 | — |
| Takt AT-SPI | 791 / 801 | 98.8% | 96.14% | 1,582 | 10 | 0 | 12.36 ms |
| Takt Visual | 738 / 801 | 92.1% | 92.04% | 2,546 | 282 | 0 | 19.90 ms |
| Neru Contour | 729 / 801 | 91.0% | 95.68% | 4,912 | 940 | 0 | 55.96 ms |
| Neru Vision | 542 / 801 | 67.7% | 70.57% | 1,567 | 108 | 0 | 399.57 ms |

- Auto reached 15 more controls than Segment with **70.2% fewer candidates**. Giving each view equal weight puts Segment slightly ahead on coverage, 96.78% against 96.55%. The aggregation changes the conclusion because the native apps have fewer marked controls.
- wl-kbptr Detect reached the most controls, four more than Auto. It returned 4,480 more candidates. These are potential click locations. A tool can still adjust positions, group points into layers or filter labels before display.
- At fractional scaling, the default Neru AXTree and Hints results on web pages included many displaced centers. Read the [100% repeat](#same-sites-at-100) before drawing conclusions about either tool.

## What mixing changes

**Auto** is Takt’s default detection strategy. It looks up accessibility information per window, keeps usable results and can analyze pixels in uncovered areas. A window with no provider can use visual detection while its neighbor keeps the controls it reported. The `layout=mixed` setting independently controls where labels are drawn.

In 17 of the 20 main views, Auto returned only accessibility targets. The other three combined both sources.

| View | From AT-SPI | From pixels | Regions inspected visually | Reached with AT-SPI alone | Reached with Auto |
|---|---:|---:|---:|---:|---:|
| [Archive Manager](https://panbartosz.github.io/takt/benchmarks.html?set=apps&view=apps-archiver&vs=api#map) | 12 | 6 | 1 | 11 / 12 | 12 / 12 |
| [Inkscape](https://panbartosz.github.io/takt/benchmarks.html?set=apps&view=apps-inkscape&vs=api#map) | 195 | 31 | 3 | 12 / 12 | 12 / 12 |
| [MDN](https://panbartosz.github.io/takt/benchmarks.html?set=web&view=web-mdn&vs=api#map) | 96 | 15 | 1 | 56 / 56 | 56 / 56 |

In Archive Manager, the extra region picked up the **Documents** row. Five other points repeated hits on marked controls. In the other two views visual detection added candidates without increasing measured coverage. Good accessibility data and coordinate handling account for most of Takt’s performance on these 20 views.

### Two windows, one missing accessibility provider

We opened two copies of a [GTK test application](tests/wayland/half.py) side by side, with twelve buttons and three headings each. The app logged actual button geometry. One copy started with its AT-SPI bridge disabled. We took one screen-wide scan in each mode.

| Takt 0.2.0 | Buttons reached | Candidates |
|---|---:|---:|
| Accessibility only | 12 / 24 | 12 |
| Visual only | 24 / 24 | 30 |
| Auto | 24 / 24 | 28 |

Auto kept 12 semantic targets in the accessible window and returned 16 visual candidates in the other. We then opened the real Auto overlay for each button, read the current labels, sent label keystrokes with a virtual keyboard and checked the GTK `clicked` log. We alternated windows and required exactly the intended event on every attempt. **24 of 24 passed.** The fixture tests activation when the intended label is known. It does not measure a person’s speed or ability to spot it.

[Switch modes in the diagram](https://panbartosz.github.io/takt/#how) · [Activation script](benchmarks/lab/mixed.py) · [Recorded coordinates and click log](benchmarks/measurements.json)

## Ten sites at 166.7%

| Mode | Reached | Coverage | View mean | Candidates | Duplicates | Outside | Query |
|---|---:|---:|---:|---:|---:|---:|---:|
| Takt Auto | 680 / 681 | 99.9% | 99.77% | 956 | 6 | 0 | 16.75 ms |
| Neru AXTree | 102 / 681 | 15.0% | 15.36% | 1,034 | 70 | 170 | 28.78 ms |
| Neru Segment | 662 / 681 | 97.2% | 97.73% | 4,196 | 1,065 | 0 | 52.11 ms |
| Hints | 104 / 681 | 15.3% | 15.68% | 1,679 | 80 | 736 | — |
| wl-kbptr Detect | 677 / 681 | 99.4% | 98.60% | 4,841 | 1,211 | 0 | — |
| Takt AT-SPI | 680 / 681 | 99.9% | 99.77% | 943 | 6 | 0 | 16.77 ms |
| Takt Visual | 630 / 681 | 92.5% | 94.08% | 1,783 | 257 | 0 | 14.35 ms |
| Neru Contour | 613 / 681 | 90.0% | 94.69% | 3,865 | 859 | 0 | 53.63 ms |
| Neru Vision | 462 / 681 | 67.8% | 74.46% | 1,052 | 85 | 0 | 630.49 ms |

## Same sites at 100%

We repeated just the web run at 2304 × 1296, scale 1. Both displays have the same logical dimensions. The browser content viewport stayed at 1097 × 1157. The number of reference controls on each page was unchanged. This control run is separate from the main results.

| Mode | Reached | Coverage | View mean | Candidates | Duplicates | Outside | Query |
|---|---:|---:|---:|---:|---:|---:|---:|
| Takt Auto | 680 / 681 | 99.9% | 99.77% | 958 | 7 | 0 | 14.79 ms |
| Neru AXTree | 667 / 681 | 97.9% | 97.27% | 1,517 | 251 | 10 | 31.21 ms |
| Neru Segment | 659 / 681 | 96.8% | 95.85% | 3,571 | 734 | 0 | 33.01 ms |
| Hints | 667 / 681 | 97.9% | 97.27% | 1,678 | 330 | 19 | — |
| wl-kbptr Detect | 610 / 681 | 89.6% | 94.50% | 4,118 | 987 | 0 | — |
| Takt AT-SPI | 680 / 681 | 99.9% | 99.77% | 941 | 7 | 0 | 14.31 ms |
| Takt Visual | 555 / 681 | 81.5% | 88.36% | 1,571 | 159 | 0 | 8.58 ms |
| Neru Contour | 496 / 681 | 72.8% | 82.12% | 2,018 | 354 | 0 | 33.26 ms |
| Neru Vision | 484 / 681 | 71.1% | 75.25% | 1,111 | 103 | 0 | 410.03 ms |

For example, the first link on the Neru documentation page was centered near (64, 111) relative to the window at 166.7%. One Neru AXTree rectangle there was (40, 159, 134, 51), with a center at (107, 184), close to a factor of 5/3 on each axis. [Compare the fractional map](https://panbartosz.github.io/takt/benchmarks.html?set=web&view=web-neru&vs=neru#map) and [the 100% map](https://panbartosz.github.io/takt/benchmarks.html?set=scale1&view=scale1-neru&vs=neru#map).

That pattern is consistent with different coordinate units. The experiment cannot establish the exact cause or how a final overlay might compensate. We used the coordinates returned with factory settings. We did not add per-application scale overrides or apply a correction after seeing the results. Different toolkit or compositor versions can change the outcome.

## Ten applications at 166.7%

| Mode | Reached | Coverage | View mean | Candidates | Duplicates | Outside | Query |
|---|---:|---:|---:|---:|---:|---:|---:|
| Takt Auto | 112 / 120 | 93.3% | 93.33% | 676 | 9 | 0 | 9.27 ms |
| Neru AXTree | 91 / 120 | 75.8% | 75.83% | 513 | 3 | 13 | 24.85 ms |
| Neru Segment | 115 / 120 | 95.8% | 95.83% | 1,288 | 105 | 0 | 56.28 ms |
| Hints | 108 / 120 | 90.0% | 90.00% | 923 | 32 | 49 | — |
| wl-kbptr Detect | 119 / 120 | 99.2% | 99.17% | 1,271 | 91 | 0 | — |
| Takt AT-SPI | 111 / 120 | 92.5% | 92.50% | 639 | 4 | 0 | 8.86 ms |
| Takt Visual | 108 / 120 | 90.0% | 90.00% | 763 | 25 | 0 | 21.55 ms |
| Neru Contour | 116 / 120 | 96.7% | 96.67% | 1,047 | 81 | 0 | 57.18 ms |
| Neru Vision | 80 / 120 | 66.7% | 66.67% | 515 | 23 | 0 | 258.82 ms |

We sampled twelve controls per window, including buttons, sidebar entries, fields and document items. For example, on Dolphin Auto reached 9 of 12 and Segment reached 12. On Firefox, Neru AXTree reached all 12 with 36 candidates and Auto reached 11 with 40. [Inspect missed controls by name](https://panbartosz.github.io/takt/benchmarks.html?set=apps&view=apps-firefox&vs=neru#map).

## Results by view

Each cell gives **reached / candidates**. The second column is the reference count. Use the [interactive map](https://panbartosz.github.io/takt/benchmarks.html#map) for the four other modes and the separate scaling run.

| View | Targets | Takt Auto | Neru AXTree | Neru Segment | Hints | wl-kbptr Detect |
|---|---:|---:|---:|---:|---:|---:|
| [Neru docs](https://neru.kylewong.my/guide/using-neru/) | 37 | 37 / 63 | 16 / 81 | 37 / 290 | 16 / 101 | 37 / 319 |
| [GitHub · Neru](https://github.com/y3owk1n/neru) | 109 | 109 / 137 | 6 / 137 | 108 / 374 | 7 / 248 | 109 / 426 |
| [Wikipedia PL](https://pl.wikipedia.org/wiki/Klawiatura_komputerowa) | 44 | 43 / 75 | 3 / 70 | 42 / 527 | 4 / 111 | 41 / 540 |
| [MDN · display](https://developer.mozilla.org/en-US/docs/Web/CSS/Reference/Properties/display) | 56 | 56 / 111 | 9 / 102 | 55 / 359 | 9 / 160 | 56 / 376 |
| [Arch Linux](https://archlinux.org/) | 73 | 73 / 95 | 2 / 81 | 72 / 494 | 2 / 136 | 73 / 681 |
| [Books to Scrape](https://books.toscrape.com/) | 67 | 67 / 88 | 4 / 78 | 67 / 375 | 4 / 170 | 67 / 374 |
| [Python · pathlib](https://docs.python.org/3/library/pathlib.html) | 51 | 51 / 73 | 6 / 97 | 51 / 358 | 6 / 127 | 51 / 400 |
| [Hacker News](https://news.ycombinator.com/) | 188 | 188 / 209 | 44 / 279 | 175 / 572 | 44 / 460 | 188 / 619 |
| [KDE Plasma](https://kde.org/plasma-desktop/) | 14 | 14 / 36 | 2 / 34 | 13 / 275 | 2 / 54 | 13 / 375 |
| [The Rust Book](https://doc.rust-lang.org/book/ch04-01-what-is-ownership.html) | 42 | 42 / 69 | 10 / 75 | 42 / 572 | 10 / 112 | 42 / 731 |
| Dolphin | 12 | 9 / 33 | 9 / 33 | 12 / 71 | 10 / 38 | 12 / 89 |
| GNOME Files | 12 | 12 / 27 | 8 / 14 | 12 / 87 | 12 / 44 | 12 / 74 |
| Okular | 12 | 10 / 40 | 10 / 40 | 12 / 123 | 12 / 54 | 12 / 105 |
| Visual Studio Code | 12 | 12 / 87 | 3 / 34 | 12 / 159 | 4 / 87 | 12 / 175 |
| Archive Manager | 12 | 12 / 18 | 10 / 11 | 12 / 28 | 11 / 22 | 12 / 27 |
| Inkscape | 12 | 12 / 226 | 10 / 183 | 11 / 211 | 12 / 377 | 11 / 250 |
| LibreOffice Writer | 12 | 11 / 91 | 8 / 71 | 9 / 198 | 11 / 111 | 12 / 182 |
| Firefox | 12 | 11 / 40 | 12 / 36 | 12 / 177 | 12 / 50 | 12 / 164 |
| GIMP | 12 | 12 / 96 | 10 / 71 | 11 / 207 | 12 / 113 | 12 / 181 |
| Transmission | 12 | 11 / 18 | 11 / 20 | 12 / 27 | 12 / 27 | 12 / 24 |

## Versions and collection

We checked the upstream release pages on the test date. The test used the published versions below with fresh profiles. Neru reports Linux support as beta. We used one focused window for all nine modes. The two-window exercise above is separate.

| Release | How we collected coordinates |
|---|---|
| [Takt 0.2.0](https://github.com/PanBartosz/takt/releases/tag/v0.2.0) | Linux x86-64 release binary. `takt query --scope window` for Auto. Added `--strategy atspi` or `--strategy vision` for each component on its own. No browser extension, Herdr adapter or personal configuration. |
| [Neru 1.64.0](https://github.com/y3owk1n/neru/releases/tag/v1.64.0) | Upstream `neru-linux-amd64.zip`, SHA-256 `8625be3da44245db0747b167901fbc4a78f4b73f893e8aef6d725bab0545f792`. `neru query hints --json --capture-scope window` returned AXTree sources in every view. We also passed `--strategy segment`, `--strategy contour` and `--strategy vision` separately, keeping [other defaults](https://github.com/y3owk1n/neru/blob/v1.64.0/configs/default-config.toml). |
| [Hints 0.1.1](https://github.com/AlfredoSequeida/hints/releases/tag/0.1.1) | Tag `1b23d729d59f5946426c0dc747cc722b2621b6ca`. Called the daemon’s [gather_hints](https://github.com/AlfredoSequeida/hints/blob/0.1.1/hints/hints.py#L202-L252) function with factory settings, a fresh active-window lookup and the Hyprland adapter selected explicitly in the nested session. It tries AT-SPI, then OpenCV if needed, returning the first nonempty result. We recorded absolute positions and extents before overlay offsets. |
| [wl-kbptr 0.4.1](https://github.com/moverest/wl-kbptr/releases/tag/v0.4.1) | Tag `6191d1725515830b8c51db25b57f9eeceb1565e5`. [OpenCV detection](https://github.com/moverest/wl-kbptr/tree/v0.4.1#auto-detection) with `-r WxH+X+Y -o modes=floating,click -o mode_floating.source=detect` over the focused window. A separate [link-time observer](benchmarks/lab/areas.c) records the original detector’s rectangles before the picker opens. OpenCV 5 required including a moved geometry header at compile time. |

### Environment and references

- One AMD Ryzen AI MAX+ 395 machine running Arch Linux. Sway 1.12 with a headless output hosted Hyprland 0.57.2 in an isolated session. Fresh home directories, private Wayland and D-Bus sockets, AT-SPI 2.62.2, GTK 3.24.52, Qt 6.12.1, OpenCV 5.1.0 and English Tesseract data. The default runs used a 3840 × 2160 output at scale 5/3.
- Brave 1.101.63 ran on Wayland with `--force-renderer-accessibility`, GPU acceleration disabled and no Takt extension. [Page collection](benchmarks/lab/web.cjs) enumerates eligible links, buttons, form controls, summaries, editable elements and selected ARIA roles. It excludes disabled or inert elements and filters by computed visibility and opacity. Each rectangle must be at least 5 × 5 CSS pixels, fully inside the viewport and return the same nearest eligible element under its center. Wrapped links count once across their qualifying rectangles. Identical rectangle lists count once. This excludes many custom JavaScript controls and nested frames.
- Two temporary color markers calibrated the page offset in a compositor readback. Their inferred origins had to agree within one logical pixel. We removed both markers and required identical reference geometry before and after each measurement. The test used live public pages, which may change between runs.
- We marked [120 named controls](benchmarks/lab/controls.json) by hand from app screenshots before evaluating the scores. Window size was 1380 × 1100 logical pixels, except Writer at 2304 × 1296. Versioned fixtures used Dolphin and Okular 26.12.0, GNOME Files 51.2, Visual Studio Code 1.150.0, Archive Manager 44.8, Inkscape 1.4.4, LibreOffice Writer 26.8.3, Firefox 162.0, GIMP 3.2.8 and Transmission Qt 4.1.4.

### Scoring and timing

1. [Collect rectangles](benchmarks/lab/collect.py) and translate them into window coordinates. Use the integer center of each rectangle for every tool. Subtract the calibrated page origin for web references. Reject centers outside the window or the reference viewport for coverage. Left and top edges are inclusive, right and bottom exclusive.
2. Count a reference once when at least one center falls inside any of its rectangles. Count additional hits per reference as duplicates. Overlapping references can share a center. Candidate totals include the entire window query, including chrome, unmarked areas and off-window points. These partial references cannot establish precision or a false-positive rate.
3. For Takt and Neru, warm each mode once with the daemon running, then rotate order across five measured queries per mode and view. Keep the third measured set of rectangles, chosen in advance. Store all five counts and wall-clock durations, including CLI startup, IPC, serialization and reading stdout. Stop timing before parsing JSON. Report the median of each view’s median. Drawing, typing and pointer latency are outside the timer. Hints and wl-kbptr use different collection paths without comparable query CLIs, so we omit their timing.

This is a project-maintained test on one setup. App selection, layout, fonts, accessible roles, cached state and scale all matter. We did not measure cold start, memory, final label length, user preference or success on arbitrary desktops.

## Recalculate the results

Use Python 3.10+ and the standard library. The replay works offline on a machine without Wayland.

```sh
python3 benchmarks/replay.py
python3 benchmarks/site.py
git diff --exit-code -- docs/results.json docs/points.json
```

[Raw geometry and timings](benchmarks/measurements.json) · [Scoring code](benchmarks/replay.py) · [Fresh collection instructions](benchmarks/lab/README.md) · [Earlier development study](benchmarks/archive/README.md)

Please include your compositor, scale, app versions, tool versions and public fixtures when sharing a reproduction. Keep browser profiles, personal screenshots and accessibility dumps private.
