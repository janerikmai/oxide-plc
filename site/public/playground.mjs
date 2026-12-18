import { highlightEditor } from "./highlight.mjs";
import { hideTank, loadTank, showTank } from "./tank-simulation.mjs";

const source = document.querySelector("#source");
const example = document.querySelector("#example");
const exampleDetail = document.querySelector("#example-detail");
const profile = document.querySelector("#profile");
const iecOption = profile.querySelector('[value="iec-st"]');
const output = document.querySelector("#output");
const outputLabel = document.querySelector("#output-label");
const status = document.querySelector("#status");
const generate = document.querySelector("#compile");
const reset = document.querySelector("#reset");
const copy = document.querySelector("#copy");
const starter = source.defaultValue;
const tankDetail = exampleDetail.textContent;
const highlightSource = highlightEditor(source);
const highlightOutput = highlightEditor(output);

let worker;
let timeout;
let exampleRequest = 0;
let tankSource;

function updateTargets() {
  const builtInTank = example.value === "tank-fill" && source.value.trim() === tankSource?.trim();
  iecOption.disabled = builtInTank;
  if (builtInTank && profile.value === "iec-st") profile.value = "s7-1500";
}

function announce(message, error = false) {
  status.textContent = message;
  status.dataset.error = String(error);
}

function stop() {
  worker?.terminate();
  worker = undefined;
  clearTimeout(timeout);
  generate.disabled = false;
  output.removeAttribute("aria-busy");
}

function clearResult() {
  stop();
  output.value = "";
  highlightOutput();
  outputLabel.textContent = "Generated source";
  copy.disabled = true;
  announce("Ready to generate. Shortcut: Ctrl or ⌘ + Enter in the source editor.");
}

function compile() {
  if (source.readOnly) return;
  clearResult();
  if (!source.value.trim()) {
    announce("Enter some Rust source first.", true);
    return;
  }
  const target = profile.value;
  try {
    const active = new Worker(new URL("./compiler-worker.mjs", import.meta.url), { type: "module" });
    worker = active;
    generate.disabled = true;
    output.setAttribute("aria-busy", "true");
    announce("Compiling in your browser…");
    timeout = setTimeout(() => {
      stop();
      announce("Compilation timed out. Try a smaller example or reload the page.", true);
    }, 15_000);
    active.onmessage = ({ data }) => {
      if (worker !== active) return;
      stop();
      if (data.kind === "output") {
        const ext = target === "iec-st" ? "st" : "scl";
        outputLabel.textContent = `playground.${ext}`;
        output.value = data.text;
        highlightOutput("plc");
        copy.disabled = false;
        announce(`Generated ${ext.toUpperCase()} for ${target}.`);
      } else {
        outputLabel.textContent = "Compiler diagnostic";
        output.value = data.text;
        announce("Generation failed. See the diagnostic.", true);
      }
    };
    active.onerror = () => {
      if (worker !== active) return;
      stop();
      announce("Could not start the playground. Serve the built site over HTTP and reload.", true);
    };
    active.postMessage({ source: source.value, target });
  } catch {
    stop();
    announce("Could not start the playground. Serve the built site over HTTP and reload.", true);
  }
}

generate.addEventListener("click", compile);
source.addEventListener("input", () => {
  updateTargets();
  highlightSource("rust");
  clearResult();
});
source.addEventListener("keydown", (event) => {
  if (event.key === "Enter" && (event.ctrlKey || event.metaKey)) {
    event.preventDefault();
    if (!worker) compile();
  }
});
profile.addEventListener("change", compile);
async function loadExample() {
  const request = ++exampleRequest;
  const isTank = example.value === "tank-fill";
  hideTank();
  if (isTank) {
    clearResult();
    source.readOnly = true;
    generate.disabled = true;
    announce("Loading the tank controller…");
    try {
      const module = await loadTank();
      if (request !== exampleRequest) return;
      tankSource = module.tank_source();
      source.value = tankSource;
      exampleDetail.textContent = tankDetail;
      showTank(module);
    } catch {
      if (request !== exampleRequest) return;
      source.readOnly = false;
      generate.disabled = false;
      announce("Could not load the tank example. Reload the page and try again.", true);
      return;
    }
  } else {
    source.value = starter;
    exampleDetail.textContent = "A Boolean start condition supported by all three targets.";
  }
  source.readOnly = false;
  updateTargets();
  highlightSource("rust");
  compile();
}

example.addEventListener("change", loadExample);
reset.addEventListener("click", loadExample);
copy.addEventListener("click", async () => {
  const value = output.value;
  try {
    await navigator.clipboard.writeText(value);
    if (output.value === value) announce("Generated source copied.");
  } catch {
    if (output.value !== value) return;
    output.focus();
    output.select();
    announce("Generated source selected. Use your keyboard to copy it.");
  }
});

reset.disabled = false;
example.disabled = false;
loadExample();
