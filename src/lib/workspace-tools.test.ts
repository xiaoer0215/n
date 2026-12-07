import assert from "node:assert/strict";
import test from "node:test";
import { groupWorkspaceTools } from "./workspace-tools.ts";

test("workspace tool picker keeps native clients separate from token profiles", () => {
  const groups = groupWorkspaceTools([
    { id: "claude", label: "Claude Code" },
    { id: "opencode", label: "OpenCode", capability: "custom_api" },
    {
      id: "claude_desktop",
      label: "Claude Desktop",
      capability: "api_profile",
    },
  ]);
  assert.deepEqual(
    groups.map((group) => group.category),
    ["builtin", "native", "profile"],
  );
  assert.equal(groups[1].options[0].id, "opencode");
  assert.equal(groups[2].options[0].id, "claude_desktop");
});

test("workspace picker preserves each tool identifier exactly once", () => {
  const ids = ["claude", "chatgpt", "gemini_cli", "grok_build", "workbuddy"];
  const groups = groupWorkspaceTools(
    ids.map((id, index) => ({
      id,
      label: id,
      capability:
        index === 2 ? "custom_api" : index === 3 ? "api_profile" : undefined,
    })),
  );
  assert.deepEqual(
    groups.flatMap((group) => group.options.map((option) => option.id)).sort(),
    ids.sort(),
  );
});
