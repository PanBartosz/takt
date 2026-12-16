const captions = {
  auto: "27 candidates in the window · 1 for Browser.js",
  vision: "37 candidates in the window · 3 for Browser.js",
  before: "GNOME Files · overlay closed",
};
const descriptions = {
  auto: "GNOME Files with the default Takt Auto overlay. Browser.js has a single L label.",
  vision: "Visual-only overlay. The file Browser.js has labels L, O and PG.",
  before: "GNOME Files showing two rows of files and folders, with no keyboard hints.",
};
switches($("#gallery"), "image", (name) => {
  const url = "assets/files-" + name + ".png";
  $("#capture").src = url;
  $("#capture").alt = descriptions[name];
  $("#image-link").href = url;
  $("#gallery-caption").textContent = captions[name];
});

function showMixed(data) {
  const copy = {
    api: "Linux reports twelve buttons on the right. With accessibility disabled on the left, that window stays empty.",
    pixels:
      "Both windows are searched as images. Every button gets a point, along with extra points on headings and other details.",
    auto: "Takt keeps the twelve buttons reported on the right and searches only the left window for visual targets.",
  };
  const svg = $("#split-map");
  switches(
    $("#mix-tabs"),
    "mix",
    (key) => {
      const mode = data.modes[key];
      svg.replaceChildren();
      for (const x of [0, 1166]) {
        svg.append(svgElement("rect", { x, y: 0, width: 1138, height: 1296, rx: 38, fill: "#f1f3eb" }));
      }
      for (const [x, y, w, h] of data.reference) {
        const hit = mode.points.some(([[i, j]]) => x <= i && i < x + w && y <= j && j < y + h);
        svg.append(
          svgElement("rect", {
            x,
            y,
            width: w,
            height: h,
            rx: 11,
            fill: hit ? "#fff" : "#e7e9e1",
            stroke: hit ? "#7f8e80" : "#bbc4b8",
            "stroke-width": 5,
          }),
        );
      }
      for (const [[cx, cy], source] of mode.points) {
        if (source === "atspi") svg.append(svgElement("circle", { cx, cy, r: 18, fill: "#22614b" }));
        else
          svg.append(
            svgElement("rect", {
              x: cx - 15,
              y: cy - 15,
              width: 30,
              height: 30,
              rx: 6,
              fill: "#c55629",
              transform: "rotate(45 " + cx + " " + cy + ")",
            }),
          );
      }
      $("#mix-score").textContent = mode.hits + " / " + data.reference.length;
      $("#mix-text").textContent = copy[key];
      $("#mix-count").textContent = mode.hints + " candidates · " + (mode.hints - mode.hits) + " extra";
    },
    "auto",
  );
  $("#split").hidden = false;
}

function addMetric(tr, display, value) {
  const cell = tr.insertCell();
  const bar = document.createElement("i");
  bar.style.setProperty("--fill", 100 * value + "%");
  bar.setAttribute("aria-hidden", "true");
  const span = document.createElement("span");
  span.textContent = display;
  cell.append(bar, span);
}
const mainTools = ["auto", "neru", "segment", "hints", "kbptr"];
const subtitles = {
  auto: "0.2.0 · mixed",
  neru: "1.64.0 · accessibility",
  segment: "1.64.0 · image regions",
  hints: "0.1.1 · first method with results",
  kbptr: "0.4.1 · OpenCV",
};
const scopes = {
  all: "801 targets across 20 views. Sites account for 681 of them.",
  web: "681 controls checked against the page itself. Counts include the browser toolbar.",
  apps: "120 hand-marked controls, twelve per app. Counts include the rest of each window.",
  scale1: "The same ten sites at 100% scaling. This separate run is excluded from All 20.",
};
function showScores(data) {
  function headline(selector, value, suffix) {
    const small = document.createElement("small");
    small.textContent = " " + suffix;
    $(selector).replaceChildren(String(value), small);
  }
  switches(
    $("#groups"),
    "set",
    (key) => {
      const group = data.summary[key];
      const { auto, segment } = group;
      const delta = auto.hits - segment.hits;
      const fewer = Math.round(100 * (1 - auto.hints / segment.hints));
      headline("#headline-hits", auto.hits, "/ " + auto.total);
      headline("#headline-density", Math.abs(fewer) + "%", fewer >= 0 ? "fewer" : "more");
      $("#density-note").textContent =
        "candidates than Neru Segment, with " +
        (delta === 0 ? "the same number of" : Math.abs(delta) + (delta > 0 ? " more" : " fewer")) +
        " targets reached";
      headline("#headline-time", auto.ms.toFixed(1), "ms");
      const max = Math.max(...mainTools.map((k) => group[k].hints));
      $("#metrics").replaceChildren();
      for (const tool of mainTools) {
        const entry = group[tool];
        const tr = $("#metrics").insertRow();
        const name = document.createElement("th");
        name.scope = "row";
        const sub = document.createElement("small");
        sub.textContent = subtitles[tool];
        name.append(data.tools[tool], sub);
        tr.append(name);
        addMetric(tr, entry.hits + " / " + entry.total, entry.hits / entry.total);
        addMetric(tr, number(entry.hints), entry.hints / max);
      }
      $("#chart-scale").textContent = key === "scale1" ? "2304 × 1296 · 100% scale" : "4K · 166.7% scale";
      $("#chart-status").textContent = scopes[key] + " Bars are scaled within each column.";
      $(".study-links .primary").href = "benchmarks.html?set=" + key;
    },
    "all",
  );
  $("#chart-body").hidden = false;
}
readJSON("results.json")
  .then((data) => {
    showMixed(data.mixed);
    showScores(data);
  })
  .catch(() => {
    $(".case-note").firstElementChild.textContent =
      "The recorded diagram could not load. The split test logged 24 correct clicks.";
  });
