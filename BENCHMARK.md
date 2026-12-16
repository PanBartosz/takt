# How we compared Takt and Neru

[Interactive results](https://panbartosz.github.io/takt/#compare) · [Raw geometry and timings](benchmarks/measurements.json) · [Replay script](benchmarks/replay.py) · [Polski](guide/benchmark-pl.md)

This is a historical, single-machine comparison from the first Takt development cycle. It predates the 0.2.0 label allocator, Brave bridge and Herdr adapter. It compares Takt Auto against a local build of [Neru](https://github.com/y3owk1n/neru) with tuned segmentation (`85d2cd1`, segment/compact). That identifier belongs to the local fork. These results cannot characterize every Neru strategy, current release or machine.

## Results

| Dataset | Reference targets | Takt hits | Neru hits | Takt labels | Neru labels | Takt duplicates | Neru duplicates |
|---|---:|---:|---:|---:|---:|---:|---:|
| 10 websites | 670 | 669 | 637 | 960 | 2,032 | 8 | 241 |
| 10 applications | 533 | 530 | 407 | 675 | 1,496 | 32 | 154 |
| Total | 1,203 | 1,199 | 1,044 | 1,635 | 3,528 | 40 | 395 |

A **hit** means that at least one hint center is inside a reference target. A wrapped link can have several rectangles. A **duplicate** is an additional point in the same target. Labels are counted for the whole window. Web references cover page content, excluding browser chrome. Extra labels are not necessarily false positives. This measures geometric coverage, not successful actions or the time it took a person to find a label.

The largest difference came from Inkscape. Takt covered 111 additional controls there and showed 40 more labels. In Firefox it missed the tab close button and in GIMP it missed two go-down controls. The other missed target was an edit link on Wikipedia. In a separate, older visual-only tuning set, Neru covered 1,080 of 1,255 targets and Takt covered 1,050. That set is not part of this archive.

## Per-view query cost

Times are milliseconds, measured at the CLI including IPC and JSON but excluding rendering, one warm-up pair and seven timed calls per view. The median of view medians was 12.8 ms for Takt and 49.6 ms for Neru. Do not treat this as key-to-pixel latency.

| View | Targets | Neru hits | Takt hits | Neru labels | Takt labels | Neru ms | Takt ms |
|---|---:|---:|---:|---:|---:|---:|---:|
| [Neru docs](https://neru.kylewong.my/guide/using-neru/) | 34 | 34 | 34 | 131 | 66 | 54.8 | 13.1 |
| [GitHub · Neru](https://github.com/y3owk1n/neru) | 101 | 101 | 101 | 248 | 139 | 49.2 | 21.2 |
| [Wikipedia PL](https://pl.wikipedia.org/wiki/Klawiatura_komputerowa) | 44 | 43 | 43 | 175 | 75 | 64.7 | 14.3 |
| [MDN · CSS](https://developer.mozilla.org/en-US/docs/Web/CSS/Reference/Properties/display) | 56 | 55 | 56 | 233 | 111 | 58.8 | 52.3 |
| [Arch Linux](https://archlinux.org/) | 71 | 71 | 71 | 221 | 92 | 50.3 | 12.5 |
| [Books to Scrape](https://books.toscrape.com/) | 67 | 67 | 67 | 180 | 88 | 47.7 | 14.4 |
| [Python · pathlib](https://docs.python.org/3/library/pathlib.html) | 51 | 50 | 51 | 175 | 73 | 47.3 | 42.5 |
| [Hacker News](https://news.ycombinator.com/) | 190 | 161 | 190 | 316 | 211 | 48.0 | 22.2 |
| [KDE · Plasma](https://kde.org/plasma-desktop/) | 14 | 13 | 14 | 194 | 36 | 45.6 | 7.5 |
| [The Rust Book](https://doc.rust-lang.org/book/ch04-01-what-is-ownership.html) | 42 | 42 | 42 | 159 | 69 | 49.3 | 16.0 |
| Dolphin | 24 | 24 | 24 | 62 | 33 | 49.6 | 6.3 |
| GNOME Files | 23 | 23 | 23 | 69 | 27 | 47.3 | 10.3 |
| Okular | 20 | 20 | 20 | 111 | 40 | 49.5 | 5.8 |
| Code OSS | 47 | 46 | 47 | 601 | 87 | 62.0 | 10.0 |
| Archive Manager | 11 | 11 | 11 | 23 | 17 | 49.7 | 15.7 |
| Inkscape | 196 | 85 | 196 | 186 | 226 | 60.9 | 33.5 |
| LibreOffice Writer | 78 | 68 | 78 | 140 | 91 | 79.0 | 9.3 |
| Firefox | 35 | 35 | 34 | 100 | 40 | 55.9 | 7.5 |
| GIMP | 88 | 84 | 86 | 181 | 96 | 46.3 | 8.5 |
| Transmission | 11 | 11 | 11 | 23 | 18 | 45.0 | 4.5 |

## Key to first visible change

Both daemons were already running. A virtual keyboard triggered identical compositor bindings. A fixed area was checked for a visible change after a stable baseline, with one warm-up and 13 samples per tool in alternating order. The capture overhead of grim and display refresh timing affect the result. These are software timing observations.

| View | Takt p50 | Neru p50 | Takt p90 | Neru p90 |
|---|---:|---:|---:|---:|
| GTK with AT-SPI | 36.1 ms | 124.6 ms | 58.6 ms | 126.8 ms |
| Brave with Neru docs | 59.9 ms | 124.9 ms | 61.3 ms | 126.3 ms |
| GTK without AT-SPI | 76.6 ms | 107.5 ms | 81.3 ms | 126.6 ms |

## Environment and bias

Tests ran in a nested Sway and Hyprland 0.57.2 session on Arch Linux with a private D-Bus, temporary profiles, a 3840 × 2160 output and scale 5/3. Brave ran on Wayland with renderer accessibility enabled. A separate DOM pass collected visible link, button, ARIA and editable rectangles and checked center visibility with `elementFromPoint`. Live page content can change between runs.

The native reference came from a separate PyGObject libatspi traversal of visible, enabled controls, excluding large containers, correcting geometry for Code and Writer, and adding 13 Nautilus file targets. **This shares an information source with Takt**, which favors Takt and leaves some custom controls unmeasured.

## Recalculate and retest

```sh
python3 benchmarks/replay.py
python3 benchmarks/site.py
```

The first command recomputes scores and timings. The second regenerates the data behind the site chart. These rerun the analysis on the recorded rectangles. They cannot reconstruct the original screen contents or reproduce the timing experiment from scratch. The historical comparison does not ship private screenshots or browser profiles.

For new tests use [the isolated Wayland fixtures](CONTRIBUTING.md#desktop-tests). The local Brave fixture has ten visible controls among sixteen candidates. In the release run on the original machine, AT-SPI reached all ten and returned four additional hidden or obstructed candidates. The optional DOM bridge kept the ten visible targets and removed those four. This is a deliberately constructed regression case.
