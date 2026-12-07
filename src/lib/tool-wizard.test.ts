import assert from "node:assert/strict";
import test from "node:test";
import { firstIncompleteToolStep } from "./tool-wizard.ts";

const valid = { baseUrl: "https://api.example.test", apiKey: "fixture-key", keyPresent: false, model: "fixture-model", profileOnly: false, toolId: "opencode", contextWindow: 32768 };

test("wizard sends missing node and key back to the correct step", () => {
  assert.equal(firstIncompleteToolStep({ ...valid, baseUrl: " " }), 0);
  assert.equal(firstIncompleteToolStep({ ...valid, apiKey: " " }), 1);
  assert.equal(firstIncompleteToolStep({ ...valid, apiKey: "", keyPresent: true }), 3);
});
test("native model is required but a token profile may omit it", () => {
  assert.equal(firstIncompleteToolStep({ ...valid, model: " " }), 2);
  assert.equal(firstIncompleteToolStep({ ...valid, model: "", profileOnly: true }), 3);
});
test("Kimi requires an integer context budget within the supported range", () => {
  for (const contextWindow of [0, 1023, 10000001, 32768.5, NaN]) {
    assert.equal(firstIncompleteToolStep({ ...valid, toolId: "kimi_code", contextWindow }), 2);
  }
  assert.equal(firstIncompleteToolStep({ ...valid, toolId: "kimi_code" }), 3);
});
