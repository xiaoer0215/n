import assert from "node:assert/strict";
import test from "node:test";
import { runToolSaveFlow } from "./tool-save-flow.ts";

test("a failed probe never writes configuration", async () => {
  let writes = 0;
  await assert.rejects(
    runToolSaveFlow({
      probe: async () => ({
        success: false,
        statusCode: 401,
        latencyMs: 1,
        protocol: "chat",
        error: "http",
      }),
      save: async () => {
        writes++;
      },
      onStage: () => {},
    }),
  );
  assert.equal(writes, 0);
});
test("successful probe precedes save and success is only reported after write", async () => {
  const events: string[] = [];
  await runToolSaveFlow({
    probe: async () => {
      events.push("probe");
      return {
        success: true,
        statusCode: 200,
        latencyMs: 1,
        protocol: "chat",
        error: null,
      };
    },
    save: async () => {
      events.push("write");
    },
    onStage: (stage) => events.push(stage),
  });
  assert.deepEqual(events, [
    "testing",
    "probe",
    "tested",
    "saving",
    "write",
    "saved",
  ]);
});
test("a failed write never reports saved", async () => {
  const events: string[] = [];
  await assert.rejects(
    runToolSaveFlow({
      probe: async () => ({
        success: true,
        statusCode: 200,
        latencyMs: 1,
        protocol: "models",
        error: null,
      }),
      save: async () => {
        throw Error("fixture");
      },
      onStage: (stage) => events.push(stage),
    }),
  );
  assert.ok(!events.includes("saved"));
});
