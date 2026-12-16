// Isolated world. Never watch keystrokes or poll the page. Node handles are
// private to this document. The one operation returning text is explicit Copy.
(() => {
  const page = crypto.getRandomValues(new Uint32Array(1))[0];
  const ids = new WeakMap();
  let hoverUntil = 0;
  let next = 1,
    live = new Map(),
    factor = 1;
  function key(title) {
    let h = 2166136261;
    for (let i = 0; i < title.length; i++) h = Math.imul(h ^ title.charCodeAt(i), 16777619);
    return h >>> 0;
  }
  const titleKey = () => key(document.title.trim());
  const site = key(location.origin);
  const semantic =
    "a[href],area[href],button,input,textarea,select,summary,[contenteditable],[role],[onclick],[tabindex],[aria-haspopup],audio[controls],video[controls]";
  const roles = {
    button: 43,
    link: 88,
    textbox: 79,
    searchbox: 79,
    tab: 37,
    switch: 130,
    checkbox: 7,
    radio: 44,
    menuitem: 35,
    combobox: 11,
  };
  const parentOf = (el) => el.parentElement || el.getRootNode()?.host;
  function findAt(x, y) {
    let el = document.elementFromPoint(x, y);
    for (let i = 0; el?.shadowRoot && i < 12; i++) {
      const child = el.shadowRoot.elementFromPoint(x, y);
      if (!child || child === el) break;
      el = child;
    }
    return el;
  }
  function within(el, child) {
    for (let p = child; p; p = parentOf(p)) if (el === p) return true;
    return false;
  }
  function kind(el) {
    if (el.matches("input[type=password]")) return 40;
    const role = el.getAttribute("role")?.split(" ")[0];
    if (Object.hasOwn(roles, role)) return roles[role];
    if (el.matches("a[href],area[href]")) return 88;
    if (el.matches("input[type=checkbox]")) return 7;
    if (el.matches("input[type=radio]")) return 44;
    if (
      el.matches(
        "button,summary,input[type=button],input[type=submit],input[type=reset],input[type=image],[aria-haspopup]",
      )
    )
      return 43;
    if (el.matches("select")) return 11;
    if (el.matches("textarea,input:not([type=hidden])") || el.isContentEditable) return 79;
    if (
      el.matches("[onclick]") ||
      (el.hasAttribute("tabindex") && el.tabIndex >= 0) ||
      getComputedStyle(el).cursor === "pointer"
    )
      return 85;
    return 0;
  }
  function permitted(el) {
    return (
      el &&
      el.isConnected &&
      !el.closest("[inert],[hidden],[aria-disabled=true],:disabled") &&
      el.checkVisibility({ opacityProperty: true, visibilityProperty: true }) &&
      getComputedStyle(el).pointerEvents !== "none"
    );
  }
  function targetBox(el, hover) {
    if (!permitted(el)) return;
    for (const rect of el.getClientRects()) {
      const x = Math.ceil(Math.max(0, rect.left) * factor),
        y = Math.ceil(Math.max(0, rect.top) * factor);
      const w = Math.floor(Math.min(innerWidth, rect.right) * factor) - x,
        h = Math.floor(Math.min(innerHeight, rect.bottom) * factor) - y;
      if (w < 4 || h < 4) continue;
      for (const [a, b] of [
        [0.5, 0.5],
        [0.18, 0.5],
        [0.82, 0.5],
        [0.5, 0.2],
        [0.5, 0.8],
      ]) {
        const u = x + Math.floor(w * a),
          v = y + Math.floor(h * b);
        const child = findAt(u / factor, v / factor);
        if (!within(el, child)) continue;
        if (!hover && el !== child && child.closest(semantic) !== el && within(el, child.closest(semantic)))
          continue;
        if (a === 0.5 && b === 0.5) return [x, y, w, h];
        const dx = Math.min(18, u - x, x + w - u),
          dy = Math.min(9, v - y, y + h - v);
        if (dx >= 2 && dy >= 2) return [u - dx, v - dy, 2 * dx, 2 * dy];
      }
    }
  }
  function scan(q) {
    if (q.title !== titleKey() || !(q.scale > 0)) return null;
    const ratio = devicePixelRatio / q.scale;
    const width = Math.round(innerWidth * ratio),
      height = Math.round(innerHeight * ratio);
    if (Math.abs(width - q.width) > 4 || Math.abs(height - q.height) > 4) return null;
    factor = ratio;
    const hits = [],
      reject = [],
      found = new Map(),
      seen = new Set(),
      obscured = [],
      roots = [document];
    const start = performance.now();
    function add(el, hover = false) {
      if (seen.has(el) || hits.length >= 1000) return;
      seen.add(el);
      const role = kind(el) || (hover ? 85 : 0);
      if (!role) return;
      const rect = targetBox(el, hover);
      if (!rect) {
        if (role !== 85 && obscured.length < 512) obscured.push(el.getBoundingClientRect());
        return;
      }
      if (!ids.has(el)) ids.set(el, next++);
      const id = ids.get(el);
      hits.push([id, role, rect]);
      found.set(id, { el, role, href: el.href || el.getAttribute("href"), hover, hoverMode: q.hover });
    }
    // Reveal controls hidden behind a CSS hover state, only on explicit
    // Hover. Ignore inaccessible sheets and avoid duplicating whole panels.
    if (q.hover) {
      for (const sheet of document.styleSheets) {
        if (performance.now() - start > 5) break;
        try {
          for (const rule of sheet.cssRules) {
            if (performance.now() - start > 5) break;
            const selector = rule.selectorText;
            if (!selector || !/:hover\s+[>+~\w.#[]/.test(selector)) continue;
            const trigger = selector.split(":hover")[0].split(",").pop().trim();
            if (!trigger) continue;
            for (const el of document.querySelectorAll(trigger)) {
              if (performance.now() - start > 5) break;
              const b = el.getBoundingClientRect();
              if (b.width * b.height < (innerWidth * innerHeight) / 3) add(el, true);
            }
          }
        } catch {
          /* Cross-origin styles are intentionally inaccessible. */
        }
      }
    }
    for (const root of roots) {
      for (const el of root.querySelectorAll(semantic)) {
        if (seen.size > 5000 || performance.now() - start > 14) break;
        const r = el.getBoundingClientRect();
        if (r.bottom > 0 && r.right > 0 && r.top < innerHeight && r.left < innerWidth) add(el);
      }
      // Open shadow roots are not traversed by querySelectorAll.
      const walker = document.createTreeWalker(root, NodeFilter.SHOW_ELEMENT);
      for (let n = 0; n < 4000 && roots.length < 40 && performance.now() - start < 14; n++) {
        const el = walker.nextNode();
        if (!el) break;
        if (el.shadowRoot) roots.push(el.shadowRoot);
      }
    }
    for (const [index, [x, y]] of q.points.entries()) {
      if (performance.now() - start > 17) break;
      const top = findAt(x / factor, y / factor);
      if (top?.matches("iframe,embed,object,canvas,video,audio")) continue;
      const candidate = top?.closest(semantic) || top;
      if (!permitted(candidate)) {
        reject.push(index);
        continue;
      }
      if (!seen.has(candidate)) add(candidate);
      if (
        !found.has(ids.get(candidate)) &&
        !candidate.closest("label") &&
        getComputedStyle(candidate).cursor !== "pointer" &&
        obscured.some(
          (r) => r.left <= x / factor && x / factor < r.right && r.top <= y / factor && y / factor < r.bottom,
        )
      )
        reject.push(index);
    }
    live = found;
    return { page, site, width, height, hits, reject };
  }
  function resolve(q) {
    const node = live.get(q.id);
    if (!node || page !== q.page || !permitted(node.el)) return null;
    const { el, role, href } = node;
    if (
      (!node.hover && kind(el) !== role) ||
      (el.href || el.getAttribute("href")) !== href ||
      !within(el, findAt(q.point[0] / factor, q.point[1] / factor))
    )
      return null;
    if (q.op === "check") {
      if (node.hoverMode) hoverUntil = performance.now() + 5000;
      return { ok: true };
    }
    if (q.op !== "copy" || role === 40) return null;
    const link = el.closest("a[href],area[href]");
    const text =
      link && /^(https?:|mailto:|tel:)$/.test(link.protocol)
        ? link.href
        : el.getAttribute("aria-label") ||
          el.getAttribute("title") ||
          (el.isContentEditable || el.matches("input,textarea,select") ? "" : el.innerText);
    return text?.trim() ? { ok: true, text: text.trim().slice(0, 8192) } : null;
  }
  chrome.runtime.onMessage.addListener((q, sender, reply) => {
    if (sender.id !== chrome.runtime.id || document.visibilityState !== "visible") return;
    const answer = () => {
      try {
        reply(q.op === "scan" ? scan(q) : resolve(q));
      } catch {
        reply(null);
      }
    };
    // When the Wayland keyboard overlay maps, Chromium can momentarily
    // clear :hover until the first frame after blur. Only wait in this case.
    if (
      q.op === "scan" &&
      !q.hover &&
      !document.hasFocus() &&
      performance.now() < hoverUntil &&
      q.title === titleKey()
    ) {
      let answered = false;
      const finish = () => {
        if (answered) return;
        answered = true;
        answer();
      };
      hoverUntil = 0;
      requestAnimationFrame(() => requestAnimationFrame(finish));
      setTimeout(finish, 19);
      return true;
    }
    answer();
  });
})();
