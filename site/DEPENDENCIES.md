# Browser build dependencies

The private adapter uses the workspace's `oxide-compiler` through a path
dependency. Its own lockfile keeps browser tooling out of the native release
graph. The bundled tank simulation also uses the workspace's native
`oxideplc` annotations to compile the exact demo source. `wasm-bindgen` 0.2.130 provides string and error conversion across the
WebAssembly boundary; the matching CLI generates JavaScript glue at build time
and is not shipped. The binding crate declares Rust 1.81 as its minimum; building
the complete adapter requires the compiler's Rust 1.95 or later.

The compiler's existing registry dependencies are documented in
[THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) in the generated site (in the
repository, see [the root notices](../THIRD_PARTY_NOTICES.md)). Additional locked
browser adapter dependencies are covered by
[PLAYGROUND_NOTICES.txt](PLAYGROUND_NOTICES.txt).
