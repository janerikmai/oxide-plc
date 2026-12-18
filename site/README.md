# OxidePLC landing page

This static site links to the existing public docs and runs the same OxidePLC
compiler as the CLI in a WebAssembly worker. Source stays in memory in the
browser. No backend, account, analytics, npm install, or external script is
required. The worker applies the compiler's input size limit and can be stopped
if compilation takes too long. It generates source only.

The playground opens with **Tank filling controller** selected. Drag the water level,
enter a sensor reading directly, or toggle the supply and automatic mode. While
the pump is on, the simulator adds one percentage point every 200 ms and runs
another scan. The level holds while the pump is off. The simulator uses the
original Rust example and keeps its state between scans.

## Local preview

From the repository root, with the repository's Rust toolchain:

```sh
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.130 --locked
sh site/build.sh
python3 -m http.server 8765 --bind 127.0.0.1 --directory build/site
```

Open [localhost:8765](http://127.0.0.1:8765/). Serve the built directory over HTTP
rather than opening `index.html` as a file, because the worker loads an ES module
and a WebAssembly file. Rebuild and reload after changes.

Run the browser compiler parity checks from the repository root with Node 24+
after building the site:

```sh
cargo build -p oxideplc-cli --locked
node --test site/playground.test.mjs
```

The [project website](https://oxide-plc.github.io/oxide-plc/) uses GitHub Pages
with GitHub Actions as its publishing source.
The [website workflow](../.github/workflows/pages.yml) builds and tests the WebAssembly
playground on pull requests, then uploads only `build/site/` to Pages after checks
pass on `main`. All site assets use relative URLs for the project site subpath.

The monogram is the unchanged `assets/icon.png` from the
[extension's v0.1.1 source](https://github.com/oxide-plc/vscode-oxideplc/blob/15866c8faaefa1843c4d61f8c6991ea90e5ebab8/assets/icon.png).
See [browser build dependencies](DEPENDENCIES.md) for dependency scope and notices.
