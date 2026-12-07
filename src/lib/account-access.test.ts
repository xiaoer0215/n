import assert from "node:assert/strict";
import test from "node:test";
import { needsSiteLogin } from "./account-access.ts";

test("guests may use workspace and local settings, but not site account pages", () => {
  for (const page of ["chatgpt", "claude", "pi", "opencode", "settings", "tools"]) assert.equal(needsSiteLogin(page), false);
  for (const page of ["account", "wallet", "tickets", "usage", "security", "keys"]) assert.equal(needsSiteLogin(page), true);
});
