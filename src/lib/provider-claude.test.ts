import assert from "node:assert/strict";
import test from "node:test";
import {
  defaultClaudeOptions,
  keyMask,
  projectClaude,
  parseClaude,
} from "./provider-claude.ts";

test("projected settings round trip card metadata separately from global fields", () => {
  const opts = {
    ...defaultClaudeOptions,
    mappings: {
      ANTHROPIC_DEFAULT_FABLE_MODEL: "test-model[1m]",
      ANTHROPIC_DEFAULT_FABLE_MODEL_NAME: "Fable",
    },
  };
  const global = { language: "fr", env: { TEAM: "local" } };
  const display = projectClaude(global, opts, "https://b.invalid", "main");
  assert.equal(display.env.ANTHROPIC_API_KEY, keyMask);
  const edit = parseClaude(JSON.stringify(display), "main");
  assert.deepEqual(edit.options, opts);
  assert.deepEqual(edit.globals, global);
  assert.equal(edit.apiKey, undefined);
  assert.equal(
    parseClaude(JSON.stringify({ ...display, model: "new" }), "main").model,
    "new",
  );
});

test("reject ambiguous authentication and conflicting model overrides", () => {
  const display = projectClaude(
    {},
    defaultClaudeOptions,
    "https://b.invalid",
    "main",
  );
  assert.throws(() =>
    parseClaude(
      JSON.stringify({
        ...display,
        env: { ...display.env, ANTHROPIC_AUTH_TOKEN: "other" },
      }),
      "main",
    ),
  );
  assert.throws(() =>
    parseClaude(
      JSON.stringify({
        ...display,
        model: "one",
        env: { ...display.env, ANTHROPIC_MODEL: "two" },
      }),
      "main",
    ),
  );
});
