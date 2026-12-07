import assert from "node:assert/strict";
import test from "node:test";
import { changeSite, readSites, reorderSites, siteAddress } from "./custom-sites.ts";

test("sites are scoped to the tool, deduplicated and removable", () => {
  const values = new Map<string, string>();
  Object.defineProperty(globalThis, "localStorage", { configurable: true, value: {
    getItem: (key: string) => values.get(key) ?? null,
    setItem: (key: string, value: string) => values.set(key, value),
  } });
  Object.defineProperty(globalThis, "window", { configurable: true, value: new EventTarget() });
  changeSite("codex", "https://A.example.test/", "A");
  changeSite("codex", "https://a.example.test", "First");
  changeSite("codex", "https://b.example.test/v1", "B");
  changeSite("gemini_cli", "https://a.example.test", "Gemini");
  assert.equal(readSites("codex").length, 2);
  changeSite("codex", "https://a.example.test", null);
  assert.deepEqual(readSites("codex"), [{ name: "B", url: "https://b.example.test/v1" }]);
  assert.equal(readSites("gemini_cli")[0]?.name, "Gemini");
  for (const bad of ["https://user:token@site.test", "https://a.test?key=secret", "http://a.test"]) {
    assert.equal(siteAddress(bad), "");
    changeSite("codex", bad, "Invalid");
  }
  assert.equal(readSites("codex").length, 1);
  changeSite("codex", "https://b.example.test/v1", "A", "model-a");
  changeSite("codex", "https://b.example.test/v1", "B", "model-b");
  changeSite("codex", "https://b.example.test/v1", "B2", "model-b");
  assert.equal(readSites("codex").length, 3);
  changeSite("codex", "https://b.example.test/v1", null, "model-a");
  assert.equal(readSites("codex")[0].model, "model-b");
  reorderSites("codex", 0, 1);
  assert.equal(readSites("codex")[1].model, "model-b");
  reorderSites("codex", 4, 0);
  assert.equal(readSites("codex").length, 2);
  const old = readSites("codex")[1];
  changeSite("codex", old.url, "Renamed", "model-c", undefined, {
    notes:"note", models:["model-c", "model-d", "model-c"],
  }, old);
  assert.equal(readSites("codex")[1].model,"model-c");
  assert.deepEqual(readSites("codex")[1].models, ["model-c", "model-d"]);
  assert.equal(readSites("codex").length,2);
});

test("model lists are editable per profile and unrelated provider metadata is preserved", () => {
  const values = new Map<string, string>();
  Object.defineProperty(globalThis, "localStorage", { configurable: true, value: {
    getItem: (key: string) => values.get(key) ?? null,
    setItem: (key: string, value: string) => values.set(key, value),
  } });
  Object.defineProperty(globalThis, "window", { configurable: true, value: new EventTarget() });
  changeSite("codex", "https://models.example.test/v1", "Models", "alpha", undefined, {
    models: ["alpha", "beta"],
    codexOptions: { effort: "high", maxThreads: 4 },
  });
  const profile = readSites("codex")[0]!;
  changeSite("codex", profile.url, profile.name, "beta", undefined, { models: ["beta", "gamma"] }, profile);
  assert.deepEqual(readSites("codex")[0]?.models, ["beta", "gamma"]);
  assert.deepEqual(readSites("codex")[0]?.codexOptions, { effort: "high", maxThreads: 4 });
  assert.deepEqual(readSites("claude_code"), []);
});
