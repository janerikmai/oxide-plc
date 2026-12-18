import assert from "node:assert/strict";
import { execFileSync, spawnSync } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { after, test } from "node:test";
import init, { generate, max_source_bytes, new_tank, tank_source } from "../build/site/compiler/playground.js";

await init({ module_or_path: readFileSync(new URL("../build/site/compiler/playground_bg.wasm", import.meta.url)) });
const exe = `target/debug/oxideplc${process.platform === "win32" ? ".exe" : ""}`;
const work = mkdtempSync(join(tmpdir(), "oxideplc-playground-"));
after(() => rmSync(work, { recursive: true, force: true }));

for (const target of ["s7-1200", "s7-1500", "iec-st"]) {
  test(`WASM output matches the CLI for ${target}`, () => {
    const input = "examples/valid/motor_control.rs";
    const path = join(work, `${target}.${target === "iec-st" ? "st" : "scl"}`);
    execFileSync(exe, ["build", input, "--target", target, "--output", path]);
    assert.equal(generate(readFileSync(input, "utf8"), target), readFileSync(path, "utf8"));
  });
}

test("WASM errors preserve the native diagnostic code and source location", () => {
  const source = "pub fn valid() -> bool { true }\n\npub fn invalid() -> bool { loop {} }";
  const path = join(work, "invalid.rs");
  writeFileSync(path, source);
  const native = spawnSync(exe, ["--message-format", "json", "check", path, "--target", "s7-1500"], { encoding: "utf8" });
  assert.equal(native.status, 1, native.error?.message);
  const { code, location } = JSON.parse(native.stderr);
  assert.throws(
    () => generate(source, "s7-1500"),
    ({ message }) => message.includes(`error[${code}]`)
      && message.includes(`playground.rs:${location.line}:${location.column}`),
  );
});

test("WASM enforces the compiler input limit", () => {
  assert.throws(() => generate(" ".repeat(max_source_bytes() + 1), "iec-st"), /source exceeds the 256 KiB limit/);
});

test("the bundled tank compiles and its simulation preserves hysteresis and fault state", () => {
  for (const target of ["s7-1200", "s7-1500"]) {
    const scl = generate(tank_source(), target);
    assert.match(scl, /^FUNCTION_BLOCK "ox_TankFill"/m);
    assert.equal(scl.match(/^DATA_BLOCK /gm)?.length, 2);
  }
  const tank = new_tank();
  try {
    assert.equal(tank.scan(26, true, true, false), false);
    assert.equal(tank.scan(25, true, true, false), true);
    assert.equal(tank.scan(79, true, true, false), true);
    assert.equal(tank.scan(80, true, true, false), false);
    assert.equal(tank.scan(20, true, true, false), true);
    assert.equal(tank.scan(20, true, false, false), false);
    assert.equal(tank.phase(), "Fault");
    assert.equal(tank.scan(20, true, false, true), false);
    assert.equal(tank.phase(), "Fault");
    assert.equal(tank.scan(101, true, true, true), false);
    assert.equal(tank.phase(), "Fault");
    assert.equal(tank.scan(20, true, true, false), false);
    assert.equal(tank.phase(), "Fault");
    assert.equal(tank.scan(20, true, true, true), false);
    assert.equal(tank.phase(), "Idle");
    assert.equal(tank.scan(20, true, true, false), true);
    assert.equal(tank.scan(-1, true, true, false), false);
    assert.equal(tank.phase(), "Fault");
  } finally {
    tank.free();
  }
});
