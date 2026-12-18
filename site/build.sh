#!/bin/sh
set -eu

root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
cd "$root"

if [ "$(wasm-bindgen --version)" != "wasm-bindgen 0.2.130" ]; then
    printf '%s\n' 'Install wasm-bindgen-cli 0.2.130 (see site/README.md).' >&2
    exit 1
fi

target="$root/target/playground"
out="$root/build/site"
cargo rustc --manifest-path site/compiler/Cargo.toml --target-dir "$target" \
    --locked --release --target wasm32-unknown-unknown -- \
    -C link-arg=-z -C link-arg=stack-size=33554432

mkdir -p "$out/compiler"
cp site/public/* "$out/"
cp LICENSE NOTICE THIRD_PARTY_NOTICES.md site/DEPENDENCIES.md site/PLAYGROUND_NOTICES.txt "$out/"
wasm-bindgen "$target/wasm32-unknown-unknown/release/oxideplc_playground.wasm" \
    --target web --out-dir "$out/compiler" --out-name playground --no-typescript
printf 'Built %s\n' "$out"
