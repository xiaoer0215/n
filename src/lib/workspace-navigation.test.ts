import assert from "node:assert/strict";
import test from "node:test";
import { readWorkspaceTool, workspaceUrl } from "./workspace-navigation.ts";

const tools = [
  { id: "claude", toolId: "claude_code", label: "Claude Code" },
  { id: "pi", label: "Pi" },
];
const base = new URL("http://localhost/?lang=zh#top");
test("detail links use the stable catalog ID, preserve other parameters and reload", () => {
  const href = workspaceUrl(base, tools[0]);
  assert.equal(href.searchParams.get("workspaceTool"), "claude_code");
  assert.equal(href.searchParams.get("lang"), "zh");
  assert.equal(href.hash, "#top");
  assert.equal(readWorkspaceTool(href, tools)?.id, "claude");
  assert.equal(base.searchParams.has("workspaceTool"), false);
});
test("returning to the grid removes only the tool; stale or missing links have no selection", () => {
  assert.equal(workspaceUrl(workspaceUrl(base, tools[1]), null).href, base.href);
  assert.equal(readWorkspaceTool(new URL("?workspaceTool=gone", base), tools), null);
  assert.equal(readWorkspaceTool(base, tools), null);
});
