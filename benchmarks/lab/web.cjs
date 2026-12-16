// Live public pages only. Playwright shares no profile with the user's browser.
const { chromium } = require("playwright");
const { readFileSync, writeFileSync, mkdirSync } = require("fs");
const { execFileSync: exec } = require("child_process");
const sleep = (t) => new Promise((r) => setTimeout(r, t));
const pages = {
  neru: "https://neru.kylewong.my/guide/using-neru/",
  github: "https://github.com/y3owk1n/neru",
  wiki: "https://pl.wikipedia.org/wiki/Klawiatura_komputerowa",
  mdn: "https://developer.mozilla.org/en-US/docs/Web/CSS/Reference/Properties/display",
  arch: "https://archlinux.org/",
  books: "https://books.toscrape.com/",
  python: "https://docs.python.org/3/library/pathlib.html",
  hn: "https://news.ycombinator.com/",
  kde: "https://kde.org/plasma-desktop/",
  rust: "https://doc.rust-lang.org/book/ch04-01-what-is-ownership.html",
};
function save(path, data) {
  writeFileSync(path, JSON.stringify(data));
}
function geometry() {
  const selector =
    "a[href],button,input:not([type=hidden]),summary,select,[role=button],[role=link],[role=tab],textarea,[contenteditable=true]";
  const boxes = new Set();
  for (const el of document.querySelectorAll(selector)) {
    if (el.matches(":disabled,[aria-disabled=true]") || el.closest("[inert]")) continue;
    const style = getComputedStyle(el);
    if (style.visibility !== "visible" || style.opacity === "0") continue;
    const parts = [];
    for (const { x, y, width: w, height: h } of el.getClientRects()) {
      if (w < 5 || h < 5 || x < 0 || y < 0 || x + w > innerWidth || y + h > innerHeight) continue;
      if (document.elementFromPoint(x + w / 2, y + h / 2)?.closest(selector) !== el) continue;
      parts.push([x, y, w, h]);
    }
    if (parts.length) boxes.add(JSON.stringify(parts));
  }
  return { viewport: [innerWidth, innerHeight], reference: Array.from(boxes, (b) => JSON.parse(b)) };
}
async function run() {
  if (process.cwd() != "/tmp" || process.env.XDG_RUNTIME_DIR != "/tmp/rt")
    throw Error("Nested session required");
  const profile = "/tmp/test";
  mkdirSync(profile + "/Default", { recursive: true });
  save(profile + "/Local State", {
    brave: { p3a: { notice_acknowledged: true, enabled: false }, has_shown_p3a_notice: true },
  });
  save(profile + "/Default/Preferences", {
    browser: { has_seen_welcome_page: true, check_default_browser: false, custom_chrome_frame: false },
    brave: { show_welcome_page: false },
  });
  writeFileSync(profile + "/First Run", "");
  const context = await chromium.launchPersistentContext(profile, {
    executablePath: "/opt/brave-bin/brave",
    headless: false,
    chromiumSandbox: true,
    viewport: null,
    serviceWorkers: "block",
    acceptDownloads: false,
    ignoreDefaultArgs: ["--enable-automation"],
    args: [
      "--disable-background-networking",
      "--disable-component-update",
      "--password-store=basic",
      "--disable-sync",
      "--no-first-run",
      "--no-default-browser-check",
      "--disable-gpu",
      "--disable-dev-shm-usage",
      "--ozone-platform=wayland",
      "--gtk-version=3",
      "--force-renderer-accessibility",
      "--force-dark-mode",
    ],
  });
  const page = context.pages()[0];
  page.setDefaultTimeout(9500);
  for (const [key, url] of Object.entries(pages)) {
    try {
      const response = await page.goto(url, { waitUntil: "domcontentloaded", timeout: 18000 });
      if (!response || !response.ok()) throw Error("HTTP " + response?.status());
      await page.waitForLoadState("load", { timeout: 5200 }).catch(() => {});
      await page.evaluate(() =>
        Promise.race([document.fonts.ready, new Promise((r) => setTimeout(r, 1500))]),
      );
      await page
        .addStyleTag({
          content:
            "*,*::before,*::after{transition:none!important;animation-play-state:paused!important;scroll-behavior:auto!important}",
        })
        .catch(() => {});
      await sleep(900);
      await page.evaluate(() => Array.from(document.querySelectorAll("video")).forEach((v) => v.pause()));
      const {
        at: [x, y],
        size: [w, h],
        class: cls,
      } = JSON.parse(exec("hyprctl", ["-j", "activewindow"]));
      if (cls !== "brave-browser") throw Error("wrong window " + cls);
      const markers = await page.evaluateHandle(() =>
        [
          [14, 14],
          [innerWidth - 60, innerHeight - 60],
        ].map(([x, y]) => {
          const mark = document.createElement("div");
          mark.setAttribute("aria-hidden", "true");
          mark.style.cssText =
            "all:initial!important;position:fixed!important;z-index:2147483647!important;background:rgb(17,243,163)!important;width:24px!important;height:24px!important;left:" +
            x +
            "px!important;top:" +
            y +
            "px!important";
          document.documentElement.append(mark);
          return mark;
        }),
      );
      await sleep(175);
      const viewport = await page.evaluate(() => [innerWidth, innerHeight]);
      const origin = JSON.parse(
        exec("python3", ["/lab/origin.py", ...[x, y, w, h, ...viewport].map(String)]),
      );
      await markers.evaluate((items) => items.forEach((el) => el.remove()));
      await markers.dispose();
      await sleep(220);
      const before = await page.evaluate(geometry);
      if (!before.reference.length) throw Error("empty reference");
      save("/tmp/current.json", before.reference);
      const path = "/out/" + key + ".json";
      console.log(
        exec("python3", ["/lab/collect.py", key, "/tmp/current.json"], { timeout: 100000 }).toString().trim(),
      );
      const after = await page.evaluate(geometry);
      const stable = JSON.stringify(before) === JSON.stringify(after);
      const data = JSON.parse(readFileSync(path));
      Object.assign(data, { url, origin, viewport: before.viewport, stable });
      save(path, data);
      if (!stable) throw Error("DOM changed during collection");
    } catch (e) {
      console.error("FAIL", key, e.message.slice(0, 250));
      process.exitCode = 1;
    }
  }
  await context.close();
}
run().catch((e) => {
  console.error(e.message.slice(0, 450));
  process.exit(1);
});
