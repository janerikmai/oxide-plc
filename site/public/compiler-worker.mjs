import init, { generate, max_source_bytes } from "./compiler/playground.js";

self.onmessage = async ({ data: { source, target } }) => {
  try {
    await init();
  } catch {
    self.postMessage({
      kind: "error",
      text: "Could not load the WebAssembly compiler. Build the site, serve it over HTTP, and reload.",
    });
    return;
  }
  try {
    const limit = max_source_bytes();
    if (source.length > limit || new TextEncoder().encode(source).length > limit) {
      self.postMessage({ kind: "error", text: "Source exceeds the 256 KiB limit." });
      return;
    }
    self.postMessage({ kind: "output", text: generate(source, target) });
  } catch (error) {
    const text = error instanceof WebAssembly.RuntimeError
      ? "The browser compiler stopped unexpectedly. Try a smaller example."
      : error.message;
    self.postMessage({ kind: "error", text });
  }
};
