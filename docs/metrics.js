// The interactive views are derived from the same recorded geometry as the CLI report.
const $ = (s) => document.querySelector(s);
const number = (n) => n.toLocaleString("en-US");
const percent = (row) => ((100 * row.hits) / row.total).toFixed(1) + "%";
function switches(node, field, change, first) {
  const choices = [...node.querySelectorAll("button")];
  function pick(key) {
    for (const button of choices) button.setAttribute("aria-pressed", String(key === button.dataset[field]));
    change(key);
  }
  for (const button of choices) button.addEventListener("click", () => pick(button.dataset[field]));
  if (first) pick(first);
}
function svgElement(name, attributes) {
  const el = document.createElementNS("http://www.w3.org/2000/svg", name);
  for (const [key, value] of Object.entries(attributes)) el.setAttribute(key, value);
  return el;
}

async function readJSON(file) {
  const res = await fetch(file);
  if (!res.ok) throw Error(file);
  return res.json();
}
