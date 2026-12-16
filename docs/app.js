// The demo only operates on the mock desktop below. No audio or OS access.
const demo = document.querySelector("#demo");
const keys = [...demo.querySelectorAll("[data-label]")];
const count = document.querySelector("#count");
const feedback = document.querySelector("#feedback");
const prompt = feedback.innerHTML;
const path = document.querySelector("#path");
const title = document.querySelector("#track");
const play = demo.querySelector(".play use");
const tracks = ["Parallel Lines", "Orbit", "Slow Signal"];
let prefix = "",
  track = 0,
  playing = false,
  seconds = 72,
  clearHit;

function labels(value) {
  prefix = value;
  let left = 0;
  for (const target of keys) {
    const code = target.dataset.label;
    const matches = code.startsWith(prefix);
    if (matches) left++;
    target.classList.toggle("dimmed", !matches);
    target.classList.toggle("matched", matches && prefix !== "");
    target.classList.remove("hit");
    const hint = target.querySelector(".hint");
    hint.replaceChildren();
    if (matches && prefix) {
      const typed = document.createElement("em");
      typed.textContent = prefix;
      hint.append(typed, code.slice(prefix.length));
    } else hint.textContent = code;
  }
  count.textContent = left + (left === 1 ? " target" : " targets");
}
function clock() {
  demo.querySelector(".progress div").style.width = (seconds / 204) * 100 + "%";
  document.querySelector("#elapsed").textContent =
    Math.floor(seconds / 60) + ":" + String(seconds % 60).padStart(2, "0");
}
function player() {
  document.querySelector("#desktop").classList.toggle("playing", playing);
  title.textContent = tracks[track];
  play.setAttribute("href", "assets/icons.svg#" + (playing ? "pause" : "play"));
  clock();
}
function folder(target) {
  demo.querySelector(".chosen")?.classList.remove("chosen");
  target.classList.add("chosen");
  path.textContent = target.querySelector("span").textContent;
}
function reset() {
  labels("");
  seconds = 72;
  track = 0;
  playing = false;
  folder(keys[0]);
  player();
  feedback.innerHTML = prompt;
}
function choose(target) {
  labels("");
  const code = target.dataset.label;
  if (code[0] === "S") {
    if (code === "SJ") playing = !playing;
    else {
      track = (track + (code === "SK" ? 1 : tracks.length - 1)) % tracks.length;
      seconds = 0;
    }
    player();
    feedback.textContent = code + " · " + (playing ? "Playing " : "Paused · ") + tracks[track];
  } else {
    folder(target);
    feedback.textContent = code + " · Opened " + path.textContent;
  }
  target.classList.add("hit");
  clearTimeout(clearHit);
  clearHit = setTimeout(() => target.classList.remove("hit"), 700);
}
keys.forEach((target) => target.addEventListener("click", () => choose(target)));
document.querySelector("#restart").addEventListener("click", reset);
setInterval(() => {
  if (!playing || document.hidden) return;
  if (++seconds >= 204) {
    seconds = 0;
    track = (track + 1) % tracks.length;
    player();
  }
  clock();
}, 1000);

// Accept the advertised example when the page first loads. Never consume a
// modifier shortcut, a keystroke on another control, or input below the fold.
document.addEventListener("keydown", (event) => {
  if (
    event.ctrlKey ||
    event.altKey ||
    event.metaKey ||
    event.repeat ||
    event.isComposing ||
    event.defaultPrevented
  )
    return;
  const box = demo.getBoundingClientRect();
  if (
    box.bottom < 0 ||
    box.top > innerHeight ||
    (event.target !== document.body && !demo.contains(event.target))
  )
    return;
  if (event.key === "Escape" || event.key === "Backspace") {
    if (prefix) {
      event.preventDefault();
      labels("");
      feedback.innerHTML = prompt;
    }
    return;
  }
  if (!/^[a-z]$/i.test(event.key)) return;
  const key = event.key.toUpperCase();
  const next = prefix + key;
  const matches = keys.filter((t) => t.dataset.label.startsWith(next));
  if (!matches.length) {
    if (prefix) {
      labels("");
      feedback.textContent = "Try AJ for Projects or SJ for play.";
    }
    return;
  }
  if (matches[0].dataset.label === next) {
    choose(matches[0]);
    return;
  }
  labels(next);
  feedback.textContent = prefix + " · Next key  " + matches.map((t) => t.dataset.label[1]).join(" / ");
});
document.querySelector("#copy").addEventListener("click", async (event) => {
  const button = event.currentTarget,
    original = button.innerHTML;
  const block = document.querySelector("#commands");
  try {
    await navigator.clipboard.writeText(block.textContent);
    button.textContent = "Copied";
  } catch {
    const range = document.createRange();
    range.selectNodeContents(block);
    const selection = getSelection();
    selection.removeAllRanges();
    selection.addRange(range);
    button.textContent = "Selected";
  }
  button.disabled = true;
  setTimeout(() => {
    button.innerHTML = original;
    button.disabled = false;
  }, 1600);
});

const format = (n) => n.toLocaleString("en-US");
const metrics = document.querySelector("#metrics");
const results = document.querySelector("#results");
const groups = [...document.querySelectorAll("[data-set]")];
function plot(rows, group) {
  groups.forEach((b) => b.setAttribute("aria-pressed", String(b.dataset.set === group)));
  const selected = rows.filter((r) => group === "all" || r.group === group);
  const sum = (tool, key) => selected.reduce((a, r) => a + r[tool][key], 0);
  const total = sum("takt", "total");
  metrics.replaceChildren();
  results.replaceChildren();
  for (const [key, label, help] of [
    ["hits", "Targets reached", "At least one hint inside a reference target."],
    ["hints", "Labels shown", "All labels across the sampled windows."],
    ["duplicates", "Duplicate hits", "Additional points inside a target already reached."],
  ]) {
    const max = key === "hits" ? total : Math.max(sum("takt", key), sum("neru", key), 1);
    const el = document.createElement("div");
    el.className = "metric";
    const heading = document.createElement("h3");
    heading.textContent = label;
    el.append(heading);
    for (const [tool, name] of [
      ["takt", "Takt"],
      ["neru", "Neru"],
    ]) {
      const n = sum(tool, key);
      const text = format(n) + (key === "hits" ? " / " + format(total) : "");
      const line = document.createElement("div");
      line.className = "row";
      const bar = document.createElement("span");
      bar.className = "meter";
      const fill = document.createElement("i");
      fill.style.width = (n / max) * 100 + "%";
      bar.append(fill);
      const val = document.createElement("span");
      val.className = "values";
      val.textContent = text;
      val.setAttribute("aria-label", name + " " + text);
      line.append(bar, val);
      el.append(line);
    }
    const note = document.createElement("small");
    note.textContent = help;
    el.append(note);
    metrics.append(el);
  }
  for (const row of selected) {
    const tr = results.insertRow();
    for (const v of [
      row.name,
      row.takt.hits + " / " + row.takt.total,
      row.neru.hits + " / " + row.neru.total,
      row.takt.hints,
      row.neru.hints,
    ]) {
      tr.insertCell().textContent = v;
    }
  }
}
fetch("results.json")
  .then((res) => res.json())
  .then((rows) => {
    plot(rows, "all");
    groups.forEach((button) => button.addEventListener("click", () => plot(rows, button.dataset.set)));
  })
  .catch(() => {
    metrics.textContent = "Results unavailable. The full dataset is in the methodology link below.";
  });
