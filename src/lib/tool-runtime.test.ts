import assert from "node:assert/strict";
import test from "node:test";
import { processTargetForTool, restartTargetForTool } from "./tool-runtime.ts";

test("maps known native tools to process probes", () => {
  assert.equal(processTargetForTool("claude_code"), "claude");
  assert.equal(processTargetForTool("opencode"), "opencode");
  assert.equal(processTargetForTool("not-a-tool"), null);
});

test("only enables restart when a real launcher exists", () => {
  assert.equal(restartTargetForTool("claude_code"), "claude");
  assert.equal(restartTargetForTool("codex"), "codex");
  assert.equal(restartTargetForTool("opencode"), null);
});
