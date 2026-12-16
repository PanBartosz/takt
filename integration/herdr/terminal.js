// Pure helpers. Terminal text stays in this JS engine, never in shared state,
// accessible names, the clipboard, or the Takt protocol. All columns are cells.
const uri =
  /(?:https?:\/\/|ftp:\/\/|mailto:|file:|ssh:|git:\/\/|tel:|magnet:|ipfs:\/\/|ipns:\/\/|gemini:\/\/|gopher:\/\/|news:|cursor:\/\/|vscode:\/\/)[^\s<>"'`│┃]+/giu;
const file =
  /(?:^|[\s(["'`=:{<│┃])((?:(?:\.{1,2}|~|\$[A-Za-z_]\w*|\.[\w.-]+)?\/|[\p{L}\p{N}_-][\p{L}\p{N}_.-]*\/)[\p{L}\p{N}_.+%~@#:/=-]+|(?:[\p{L}\p{N}_.-]+\.(?:toml|jsonc?|ya?ml|html?|css|scss|[cm]?[jt]sx?|py|rs|sh|mdx?|txt|lua|go|rb|c|h|cpp|hpp|qml|conf|log|sql|pdf|png|jpe?g|svg|webp))(?:[:#]L?\d+(?::\d+)?)?)(?=$|[\s,;)]|[.!?:\]}"'`>│┃])/giu;
const address = /(?:^|[^\w./-])((?:[\w-]+\/)?t[a-z0-9]+)(?![\w./-])/giu;

// OSC 8 destinations aren't exposed in terminalRows. For the explicit
// link action, make the words of arbitrary captions reachable by cell,
// including short labels that disappear during visual segmentation.
export function words(rows) {
  const links = [];
  for (const [row, data] of rows.entries()) {
    let col = 0,
      word;
    for (const cell of data.cells) {
      const width = cell.wide ? 2 : 1;
      if (!cell.text || /^[\s│┃─━╭╮╰╯]+$/u.test(cell.text)) {
        word = null;
      } else {
        if (!word) {
          if (links.length >= 512) return links;
          word = { row, col, width: 0 };
          links.push(word);
        }
        word.width += width;
      }
      col += width;
    }
  }
  return links;
}

// Return the longest visible stretch of a soft-wrapped target. A bounding box
// around a multi-line URL would put its click on unrelated text.
export function scanRows(rows, columns, peers = [], atBottom = true) {
  const links = [];
  let prompt = -1,
    lastText = -1,
    line = "",
    spans = [];
  function flush() {
    const claimed = [];
    function add(start, length) {
      const end = start + length;
      if (claimed.some(([a, b]) => a < end && start < b)) return;
      claimed.push([start, end]);
      let best, part;
      for (const { row, offset, limit } of spans) {
        if (start >= limit || end <= offset) continue;
        // RegExp indices use UTF-16. Only map the rows with actual hits.
        let i = offset,
          col = 0;
        part = null;
        for (const cell of rows[row].cells) {
          if (i >= end) break;
          i += cell.text.length || 1;
          if (i > start && !part) part = { row, col, width: 0 };
          col += cell.wide ? 2 : 1;
        }
        if (!part) continue;
        part.width = col - part.col;
        if (!best || best.width < part.width) best = part;
      }
      if (best && best.width > 1 && links.length < 256) links.push(best);
    }
    // Reuse compiled expressions. QuickJS matchAll clones the Unicode
    // pattern for every row, which can cost more than reading the viewport.
    let m;
    if (line.includes(":"))
      while ((m = uri.exec(line))) {
        const s = m[0].replace(/[.,;:!?)\]}]+$/u, "");
        if (s.length > s.indexOf(":") + 1) add(m.index, s.length);
      }
    if (line.includes("/") || line.includes("."))
      while ((m = file.exec(line))) {
        const s = m[1].replace(/[.:]+$/u, "");
        if (s.length < 3 || s.startsWith("//")) continue;
        // Herdr only recognizes unrooted paths when there's a dot. A basename
        // can itself be an OSC 8 caption from an agent.
        if (/^[\p{L}\p{N}_-]/u.test(s) && !s.includes(".")) continue;
        add(m.index + m[0].length - m[1].length, s.length);
      }
    if (peers.length && line.includes("t"))
      while ((m = address.exec(line))) {
        if (peers.includes(m[1])) add(m.index + m[0].length - m[1].length, m[1].length);
      }
    spans = [];
    line = "";
  }
  for (const [row, data] of rows.entries()) {
    const start = line.length;
    const text = data.cells
      .slice(0, columns)
      .map((cell) => cell.text || " ")
      .join("");
    if (text.trim()) lastText = row;
    line += data.wrapped ? text : text.trimEnd();
    spans.push({ row, offset: start, limit: line.length });
    if (atBottom && !start && /^\s*(?:[│┃]\s*)?(?:[›❯➜❱❮▶]|[$#>](?:\s|$)|\[[^\]]+\][$#])/u.test(line))
      prompt = row;
    if (!data.wrapped || line.length > 8192) flush();
  }
  if (line) flush();
  return { links, prompt: prompt < 0 && atBottom ? lastText : prompt };
}

export function viewport(pane, term, read) {
  const n = pane.scroll?.len ?? term?.rows;
  if (!Number.isInteger(n) || n < 1 || n > 512 || !(term.cols > 0 && term.cols <= 1024)) return null;
  const total = pane.scroll?.total ?? read(pane.terminal, 0, 1)?.total;
  const first = pane.scroll?.offset ?? total - n;
  if (!Number.isInteger(first) || first < 0 || first + n > total) return null;
  const rows = [];
  for (let i = 0; i < n; i += 128) {
    const count = Math.min(128, n - i);
    const page = read(pane.terminal, first + i, count);
    if (!page || page.total !== total || page.rows.length !== count) return null;
    rows.push(...page.rows);
  }
  return { rows, atBottom: first + n === total };
}

// Herdr snaps the FreeType em, face and cell adjustments to device pixels
// separately. Use the actual pane width to reject a stale or reflowing grid.
// GPUI-Kit element sizes are in unzoomed units.
export function metrics(s, scale, size, cols) {
  const zoom = s.zoom ?? 1,
    factor = zoom * scale;
  const [px, py] = s.terminal_padding;
  if (!size || !cols || !/JetBrains\s*Mono/i.test(s.font_family) || s.terminal_rtl) return null;
  const em = s.font_size * factor;
  const dw = Math.round(Math.round(em * 0.6) * (s.terminal_cell_width ?? 1));
  const dh = Math.round(Math.round(Math.round(em) * 1.32) * (s.terminal_line_height ?? 1));
  const spare = (size.width / zoom - 2 * px) * factor - dw * cols;
  if (spare < -3 || spare > dw + 3 || dw < 1 || dh < 1) return null;
  const cw = dw / factor,
    ch = dh / factor;
  // The host centers unused vertical space (less than one row). Aim at
  // the middle of the intersection of all possible positions of this row.
  return { cw, ch, x: px, y: size.height / zoom + py + 0.24 * ch };
}
