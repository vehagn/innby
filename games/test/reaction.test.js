// Reaction's server times the click, and knows which don't count.
import assert from "node:assert/strict";
import { EventEmitter } from "node:events";
import { test } from "node:test";
import { setTimeout as sleep } from "node:timers/promises";

import { play } from "../reaction/server.js";

/** A page at the other end of a connection: its way there and back takes `trip`. */
function page(trip, click) {
  const connection = new EventEmitter();
  connection.ping = () => sleep(trip, trip);
  connection.send = (message) => {
    assert.equal(message, '{"go":true}');
    if (click !== undefined) setTimeout(() => connection.emit("message", "click"), click);
  };
  return connection;
}

test("the server times the click itself, less the way there and back", async () => {
  const took = await play(page(30, 200), 120);
  assert.ok(took >= 130 && took < 1000, `${took}`);
});

test("a click before green, at once on it, or never, is no score", async () => {
  const early = page(1);
  setTimeout(() => early.emit("message", "click"), 20);
  assert.equal(await play(early, 60), undefined);
  assert.equal(await play(page(1, 5), 20), undefined);
  // Nor does saying the way is long make it good.
  assert.equal(await play(page(80, 90), 100), undefined);
  const gone = page(1);
  setTimeout(() => gone.emit("close"), 40);
  assert.equal(await play(gone, 20), undefined);
});
