import test from "node:test";
import assert from "node:assert/strict";
import { webSocketUrl } from "./src/connection.ts";

test("uses secure WebSockets for HTTPS pages and preserves the current host", () => {
  assert.equal(
    webSocketUrl("https:", "radio.example:8443"),
    "wss://radio.example:8443/ws",
  );
});

test("uses regular WebSockets for local HTTP pages and preserves the port", () => {
  assert.equal(
    webSocketUrl("http:", "127.0.0.1:3791"),
    "ws://127.0.0.1:3791/ws",
  );
});
