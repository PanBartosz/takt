import { div } from "gpui-kit";
import { checking, nextCommand, settings, terminalRows, terminals } from "herdr";
import { metrics, scanRows, viewport, words } from "./terminal.js";

// Each visible header receives the command. Invalidate the JS views of
// all panes, but ask GPUI for only one complete accessibility frame.
let frame;
export function listen(cx) {
  if (checking()) return;
  cx.spawn(async (cx) => {
    for (;;) {
      const cmd = await nextCommand();
      const m = /^takt-(\d{2,3})(-words)?(?:-(\d+))?$/.exec(cmd);
      if (cmd !== "takt-dialog" && (!m || +m[1] < 60 || +m[1] > 600)) continue;
      const now = Date.now();
      // Delivery to two splits can straddle a render. Group by the relay's
      // sequence number, never by the time between callbacks.
      if (frame?.cmd !== cmd || now > frame.until || (!m?.[3] && frame.start + 2 < now)) {
        frame = {
          cmd,
          scale: m ? +m[1] / 120 : 0,
          words: !!m?.[2],
          start: now,
          until: now + 120,
          cache: new Map(),
        };
        // Ask for a full window frame before notifying the local headers.
        // Otherwise the first tree can contain only the terminals and pet.
        globalThis.window.refresh();
        // Animated views such as the desktop pet may evict every other
        // node from AccessKit in the very next frame. Bridge two frames,
        // reusing the computed ranges without re-reading any terminal.
        const request = frame;
        cx.spawn(async (task) => {
          for (let i = 0; i < 2; i++) {
            await task.sleep(9);
            if (frame !== request) break;
            globalThis.window.refresh();
          }
        });
      }
      cx.notify();
    }
  });
}

function collect(pane, size) {
  const all = (frame.terms ??= terminals().map((t) => ({
    address: t.address,
    cols: t.cols,
    rows: t.rows,
  })));
  const t = all.find((t) => t.address === pane.terminal);
  const grid = metrics(settings(), frame.scale, size, t?.cols);
  if (!grid) return null;
  const page = viewport(pane, t, terminalRows);
  if (!page) return null;
  const targets = frame.words
    ? { links: words(page.rows) }
    : scanRows(
        page.rows,
        t.cols,
        all.map((t) => t.address),
        page.atBottom,
      );
  return { ...grid, ...targets, cols: t.cols, rows: page.rows.length };
}

export function terminalHints(root, pane, size) {
  if (!pane.terminal || !frame?.scale || Date.now() > frame.until) return root;
  if (!frame.cache.has(pane.pane)) {
    try {
      frame.cache.set(pane.pane, collect(pane, size));
    } catch (_) {
      frame.cache.set(pane.pane, null);
    }
  }
  const g = frame.cache.get(pane.pane);
  if (!g) return root;
  // Empty absolute GPUI elements provide AccessKit geometry only. They
  // neither paint nor intercept input. Real clicks go to Herdr's terminal.
  const region = div()
    .id("takt-log-" + frame.start)
    .role(frame.words ? "document" : "log")
    .absolute()
    .left(g.x)
    .top(g.y)
    .w(g.cols * g.cw)
    .h(g.rows * g.ch);
  for (const { row, col, width } of g.links) {
    region.child(
      div()
        .id("takt-link-" + row + "-" + col)
        .role("link")
        .absolute()
        .left(col * g.cw)
        .top(row * g.ch)
        .w(width * g.cw)
        .h(g.ch),
    );
  }
  if (frame.words) return root.child(region);
  const input = g.prompt >= 0 ? g.prompt : g.rows - 1;
  const width = Math.min(g.cols, 14);
  let start = 0;
  for (const l of g.links) {
    if (l.row === input && l.col < start + width) start = Math.max(start, l.col + l.width + 1);
  }
  if (g.cols - start >= 2)
    region.child(
      div()
        .id("takt-input")
        .role("text_input")
        .accessibility_label("Terminal input")
        .absolute()
        .left(start * g.cw)
        .top(input * g.ch)
        .w(Math.min(width, g.cols - start) * g.cw)
        .h(g.ch),
    );
  return root.child(region);
}
