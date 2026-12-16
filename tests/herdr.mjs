import assert from "node:assert/strict";
import { test } from "node:test";
import { metrics, scanRows, viewport, words } from "../integration/herdr/terminal.js";

const row = (text, wrapped = false) => ({
  wrapped,
  cells: Array.from(new Intl.Segmenter("pl").segment(text), ({ segment }) => ({
    text: segment === " " ? "" : segment,
    wide: /中|😀/.test(segment),
  })),
});

test("URLs, punctuation and file coordinates share a row without duplicates", () => {
  const { links } = scanRows([row("https://example.invalid/a.md, ./src/ą.rs:80:4.")], 100);
  assert.deepEqual(links, [
    { row: 0, col: 0, width: 28 },
    { row: 0, col: 30, width: 15 },
  ]);
});

test("the column is a cell offset even after combined characters, emoji and CJK", () => {
  const { links } = scanRows([row("e\u0301 中😀 ~/żółć.txt")], 80);
  assert.deepEqual(links, [{ row: 0, col: 7, width: 10 }]);
});

test("wrapped links use a single point on the longer visible segment", () => {
  assert.deepEqual(scanRows([row("see https://", true), row("example.invalid/file")], 80).links, [
    { row: 1, col: 0, width: 20 },
  ]);
  assert.equal(scanRows([row("common words / punctuation / 1/2 x/y foo.bar")], 80).links.length, 0);
});

test("living terminal addresses, OSC 8 file captions and prompt", () => {
  const { links, prompt } = scanRows(
    [row("t1 t2 t3 report.pdf"), row(" › prompt"), row(""), row("Help")],
    80,
    ["t2"],
  );
  assert.deepEqual(
    links.map((l) => l.col).sort((a, b) => a - b),
    [3, 9],
  );
  assert.equal(prompt, 1);
  assert.equal(scanRows([row("› old command")], 80, [], false).prompt, -1);
  assert.equal(scanRows([row("[me@work ~]$ "), row(""), row("")], 80).prompt, 0);
});

test("manual captions use exact terminal cells, bounded work, no plain text in results", () => {
  const labels = words([row("  Docs 中 😀"), row("  🔎")]);
  assert.deepEqual(labels.slice(0, 3), [
    { row: 0, col: 2, width: 4 },
    { row: 0, col: 7, width: 2 },
    { row: 0, col: 10, width: 2 },
  ]);
  assert.equal(words(Array(10).fill(row("a ".repeat(120)))).length, 512);
  assert.ok(!JSON.stringify(labels).includes("Docs"));
});

test("viewport reads only visible scrollback, rejects mid-read reflow", () => {
  const calls = [];
  const read = (_, at, n) => {
    calls.push([at, n]);
    return { total: 450, rows: Array(n).fill(row("")) };
  };
  const pane = { terminal: "t2", scroll: { offset: 27, len: 135, total: 450 } };
  const term = { cols: 120, rows: 135 };
  assert.equal(viewport(pane, term, read).atBottom, false);
  assert.deepEqual(calls, [
    [27, 128],
    [155, 7],
  ]);
  assert.equal(
    viewport(pane, term, (_, at, n) => ({ ...read(_, at, n), total: at === 27 ? 450 : 451 })),
    null,
  );
  calls.length = 0;
  assert.equal(viewport({ terminal: "t2" }, term, read).atBottom, true);
  assert.deepEqual(calls, [
    [0, 1],
    [315, 128],
    [443, 7],
  ]);
});

test("JetBrains Mono at fractional scale follows Herdr zoom and reflow", () => {
  const base = { font_family: "JetBrainsMono Nerd Font Mono", font_size: 15, terminal_padding: [8, 8] };
  const size = { width: 852, height: 26 };
  const grid = metrics(base, 5 / 3, size, 92);
  assert.equal(grid.cw, 9);
  assert.equal(grid.ch, 19.8);
  assert.equal(metrics({ ...base, zoom: 1.2 }, 5 / 3, { width: 798, height: 31.2 }, 72).cw, 9);
  assert.equal(metrics({ ...base, font_family: "Other" }, 5 / 3, size, 92), null);
  assert.equal(metrics(base, 5 / 3, size, 60), null);
});
