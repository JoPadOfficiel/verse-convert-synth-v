import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { createRequire } from "node:module";
import { test } from "node:test";
import ts from "typescript";

const source = await readFile(new URL("../src/components/LecturaStatus.tsx", import.meta.url), "utf8");
const compiled = ts.transpileModule(source, {
  compilerOptions: { module: ts.ModuleKind.CommonJS, jsx: ts.JsxEmit.ReactJSX },
}).outputText;
const exports = {};
new Function("require", "exports", compiled)(createRequire(import.meta.url), exports);

test("status distinguishes checking, unavailable and unvalidated", () => {
  assert.equal(exports.lecturaStatusLabel(null, true), "Checking status…");
  assert.equal(exports.lecturaStatusLabel(null, false), "Status unknown");
  for (const [state, label] of [
    ["available", "Available"], ["unavailable", "Unavailable"], ["unvalidated", "Version not validated"],
  ]) {
    assert.equal(exports.lecturaStatusLabel({ lectura: { state } }, false), label);
  }
});

test("usage is local and scoped to the current UTC day", () => {
  const day = { utcDay: 10, lireRequests: 2, lireCharacters: 40 };
  const service = { usageAvailable: true, usage: [day] };
  assert.equal(exports.lecturaToday(service, 10 * 86_400_000), day);
  assert.equal(exports.lecturaToday(service, 11 * 86_400_000).lireRequests, 0);
  assert.equal(exports.lecturaToday({ ...service, usageAvailable: false }, 0), null);
});
