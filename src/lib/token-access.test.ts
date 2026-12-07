import assert from "node:assert/strict";
import test from "node:test";
import { accessToken, matchMaskedToken, passwordRequired, expiredKey, noPassword } from "./token-access.ts";

test("normal access never asks or rotates", async () => {
  assert.equal(await accessToken(4, async () => "ok", assert.fail, async () => assert.fail()), "ok");
});
test("password is used only for a fresh read of the same key", async () => {
  const reads: (string|undefined)[] = [];
  assert.equal(await accessToken(4, async (password) => {
    reads.push(password);
    if (!password) throw passwordRequired;
    return "ok";
  }, assert.fail, async c => {
    assert.deepEqual(c, { tokenId: 4, kind: "password" });
    return {password:"fixture"};
  }), "ok");
  assert.deepEqual(reads, [undefined, "fixture"]);
});
test("replacement requires a matching challenge and affirmative answer", async () => {
  for (const code of [noPassword, expiredKey]) {
    const read = async (): Promise<string> => { throw code; };
    await assert.rejects(accessToken(4, read, assert.fail, async () => null));
    await assert.rejects(accessToken(4, read, assert.fail, async () => ({password:"fixture"})));
    assert.equal(await accessToken(4, read, async () => "new", async () => ({rotate:true})), "new");
  }
  await assert.rejects(accessToken(4, async () => { throw passwordRequired; }, assert.fail, async () => ({rotate:true})));
});
test("metadata lookup never guesses between masked matches", () => {
  const m = {key:"abcd**********wxyz"};
  assert.equal(matchMaskedToken([m], "sk-abcd1234wxyz"), m);
  assert.equal(matchMaskedToken([m, m], "sk-abcd1234wxyz"), undefined);
  assert.equal(matchMaskedToken([m], "sk-abcd4321dcba"), undefined);
});
