const summaries = {
  all: "Takt Auto reached 15 more controls than Neru Segment with 70% fewer candidates. Web pages account for 681 of 801 checks.",
  web: "Takt Auto and Takt AT-SPI each missed one control. Compare the same ten sites at 100% to see how scale affects placement.",
  apps: "wl-kbptr Detect covered 119 of 120 sampled controls. Takt Auto covered 112 with 595 fewer candidates.",
  scale1:
    "We repeated just the web test at 100%. Neru AXTree and Hints each reached 667 controls here. This run is separate from the main 20 views.",
};
const query = new URLSearchParams(location.search);
const view = $("#view");
const opponent = $("#opponent");
const ratio = (item) => item.hits + " / " + item.total;
function headerCell(tr, label) {
  const th = document.createElement("th");
  th.scope = "row";
  th.append(label);
  tr.append(th);
}
function cells(tr, ...labels) {
  for (const label of labels) tr.insertCell().textContent = label;
}
function showSummary(set, data) {
  $("#resolution").textContent = set === "scale1" ? "2304 × 1296 · 100% scale" : "4K · 166.7% scale";
  $("#result-note").textContent = summaries[set];
  const body = $("#summary");
  body.replaceChildren();
  for (const [key, name] of Object.entries(data.tools)) {
    const row = body.insertRow();
    const item = data.summary[set][key];
    headerCell(row, name);
    cells(
      row,
      ratio(item),
      percent(item),
      item.meanCoverage.toFixed(2) + "%",
      number(item.hints),
      number(item.duplicates),
      number(item.outside),
      item.ms === null ? "—" : item.ms.toFixed(2) + " ms",
    );
  }
}
function draw(figure, data, entry, map, key) {
  const result = entry.tools[key],
    [width, height] = map.viewport;
  const svg = svgElement("svg", {
    viewBox: [0, 0, width, height].join(" "),
    role: "img",
    "aria-label": entry.title + " · " + data.tools[key] + " · " + ratio(result) + " targets reached",
  });
  const heading = document.createElement("h3");
  heading.textContent = data.tools[key];
  const stats = document.createElement("p");
  stats.textContent = ratio(result) + " reached · " + number(result.hints) + " candidates";
  const missed = new Set(result.misses);
  map.reference.forEach((rects, i) => {
    const g = svgElement("g", { class: missed.has(i) ? "miss" : "hit" });
    const title = svgElement("title", {});
    title.textContent =
      (map.names?.[i] || "Control " + (i + 1)) + (missed.has(i) ? " · missed" : " · reached");
    g.append(title);
    for (const [x, y, w, h] of rects) g.append(svgElement("rect", { x, y, width: w, height: h, rx: 3 }));
    svg.append(g);
  });
  const dots = map.tools[key].filter(([x, y]) => x >= 0 && y >= 0 && x < width && y < height);
  for (const [cx, cy] of dots) svg.append(svgElement("circle", { cx, cy, r: Math.max(width, height) / 228 }));
  const caption = document.createElement("figcaption");
  caption.textContent =
    number(dots.length) +
    " points in the map · " +
    number(result.duplicates) +
    (result.duplicates === 1 ? " duplicate hit · " : " duplicate hits · ") +
    number(result.outside) +
    " outside the window";
  if (key === "auto") {
    const sources = document.createElement("p");
    sources.className = "sources";
    const { api, visual } = entry.autoSources;
    sources.textContent = api + " from accessibility · " + visual + " from image detection";
    caption.append(sources);
  }
  if (map.names && missed.size) {
    const names = document.createElement("p");
    names.textContent = "Missed — " + result.misses.map((i) => map.names[i]).join(", ");
    caption.append(names);
  }
  figure.replaceChildren(heading, stats, svg, caption);
}

function start(data) {
  let maps, rows, dataset;
  const match = (row, group) => (group === "all" ? row.group !== "scale1" : row.group === group);
  const groups = $("#groups");
  const first = Object.hasOwn(summaries, query.get("set")) ? query.get("set") : "all";
  for (const [key, label] of Object.entries(data.tools)) {
    if (key !== "auto") opponent.add(new Option(label, key));
  }
  opponent.value = [...opponent.options].some((o) => o.value === query.get("vs"))
    ? query.get("vs")
    : "segment";
  function updateMap() {
    if (!maps) return;
    const entry = rows.find((row) => row.id === view.value);
    const vs = opponent.value;
    const map = maps[entry.id];
    draw($("#left"), data, entry, map, "auto");
    draw($("#right"), data, entry, map, vs);
    $("#map-summary").textContent =
      entry.title +
      ". Takt Auto reached " +
      ratio(entry.tools.auto) +
      ". " +
      data.tools[vs] +
      " reached " +
      ratio(entry.tools[vs]) +
      ".";
    $("#map-note").textContent =
      (dataset === "scale1" ? "100%" : "166.7%") +
      " scale · " +
      map.viewport.join(" × ") +
      " logical pixels. " +
      (entry.group === "apps"
        ? "Only twelve hand-marked controls are outlined. Unmarked points can still be useful."
        : "The map shows the page viewport. Candidate totals also include the browser toolbar and coordinates beyond the window.");
    const url = new URL(location.href);
    url.search = new URLSearchParams({ set: dataset, view: view.value, vs });
    url.hash = "map";
    $("#permalink").href = url.href;
    for (const button of $("#by-view").querySelectorAll("button"))
      button.setAttribute("aria-current", String(button.value === view.value));
  }
  function compare() {
    if (!maps) return;
    const vs = opponent.value;
    $("#other-tool").textContent = data.tools[vs];
    const body = $("#by-view");
    body.replaceChildren();
    for (const row of rows) {
      const tr = body.insertRow();
      const choose = document.createElement("button");
      choose.value = row.id;
      choose.textContent = row.title;
      choose.addEventListener("click", () => {
        view.value = row.id;
        updateMap();
        view.focus({ preventScroll: true });
        $("#map").scrollIntoView();
      });
      headerCell(tr, choose);
      const a = row.tools.auto,
        b = row.tools[vs];
      cells(tr, ratio(a), number(a.hints), ratio(b), number(b.hints));
    }
    updateMap();
  }
  switches(
    groups,
    "set",
    (key) => {
      dataset = key;
      showSummary(key, data);
      const wanted = view.value || query.get("view");
      rows = data.views.filter((row) => match(row, key));
      view.replaceChildren(...rows.map((row) => new Option(row.title, row.id)));
      const name = wanted?.split("-").slice(1).join("-");
      const selected = rows.find((row) => row.id === wanted || row.id.split("-").slice(1).join("-") === name);
      if (selected) view.value = selected.id;
      compare();
    },
    first,
  );
  $("#loading").hidden = true;
  $("#dashboard").hidden = false;
  view.addEventListener("change", updateMap);
  opponent.addEventListener("change", compare);
  readJSON("points.json")
    .then((points) => {
      maps = points;
      compare();
      $("#map-fallback").hidden = true;
      $("#explorer").hidden = false;
      if (location.hash === "#map" || location.hash === "#method")
        $(location.hash).scrollIntoView({ behavior: "instant" });
    })
    .catch(() => $("#map-fallback").prepend("The point maps could not load. "));
}
readJSON("results.json")
  .then(start)
  .catch(() => $("#loading").prepend("Interactive results could not load. "));
