import assert from "node:assert/strict";
import test from "node:test";
import { parsePublishedApiEndpoints } from "./api-endpoints.ts";

const site = "https://ne.aineapi.com";

test("accepts the configured API host when it is also the site host", () => {
  assert.deepEqual(
    parsePublishedApiEndpoints(
      [{ url: site, is_default: true }],
      site,
      site,
    ),
    [{ url: site, isDefault: true }],
  );
});

test("does not prefer the site homepage when a gateway is available", () => {
  assert.deepEqual(
    parsePublishedApiEndpoints(
      [
        { url: site, is_default: true },
        { url: "https://api-backup.example.test", is_default: false },
      ],
      site,
      site,
    ),
    [
      { url: "https://api-backup.example.test", isDefault: true },
      { url: site, isDefault: false },
    ],
  );
});

test("uses a configured gateway default among non-homepage nodes", () => {
  assert.deepEqual(
    parsePublishedApiEndpoints(
      [
        { url: "https://api-a.example.test", is_default: false },
        { url: "https://api-b.example.test", is_default: true },
      ],
      site,
      site,
    ),
    [
      { url: "https://api-b.example.test", isDefault: true },
      { url: "https://api-a.example.test", isDefault: false },
    ],
  );
});

test("rejects a site homepage that is not the configured API host", () => {
  assert.deepEqual(
    parsePublishedApiEndpoints(
      [
        { url: site, is_default: true },
        { url: "https://api.example.test", is_default: false },
      ],
      site,
      "https://api.example.test",
    ),
    [{ url: "https://api.example.test", isDefault: true }],
  );
});
