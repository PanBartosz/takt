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
  clearTimeout(clearHit);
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
    event.defaultPrevented ||
    event.target.isContentEditable
  )
    return;
  const box = demo.getBoundingClientRect();
  if (
    box.bottom < 35 ||
    box.top > innerHeight - 35 ||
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
  if (button.disabled) return;
  button.disabled = true;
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
  button.setAttribute("aria-label", button.textContent);
  setTimeout(() => {
    button.innerHTML = original;
    button.setAttribute("aria-label", "Copy install commands");
    button.disabled = false;
  }, 1600);
});
window.addEventListener("blur", () => {
  if (prefix) {
    labels("");
    feedback.innerHTML = prompt;
  }
});
