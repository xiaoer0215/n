import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { TOOL_CATALOG_FALLBACK } from "./tool-registry.ts";
import { resolveToolIcon } from "./tool-icons.ts";

test("each registered tool has a readable local asset with a distinct identity", () => {
  const seen = new Set<string>();
  for (const { id } of TOOL_CATALOG_FALLBACK) {
    const icon = resolveToolIcon(id);
    assert.ok(icon, id);
    const url = new URL(icon.src);
    assert.equal(url.protocol, "file:", id);
    assert.ok(!seen.has(url.href), id);
    seen.add(url.href);
    const bytes = readFileSync(url);
    if (url.pathname.endsWith(".png")) {
      assert.equal(bytes.subarray(0, 8).toString("hex"), "89504e470d0a1a0a");
    } else {
      assert.match(bytes.toString(), /<svg\b/);
      assert.doesNotMatch(bytes.toString(), /<script\b|<foreignObject\b|(?:xlink:)?href\s*=\s*["'](?:https?:|\/\/)/i);
    }
  }
});

test("tool icons do not guess based on a display name or inherited object key", () => {
  for (const id of ["Kimi Code", "other-opencode", "constructor", "__proto__"]) {
    assert.equal(resolveToolIcon(id), null);
  }
  assert.notEqual(resolveToolIcon("claude_desktop")?.src, resolveToolIcon("claude_code")?.src);
  assert.match(resolveToolIcon("copilot_cli")!.src, /githubcopilot\.svg$/);
});
