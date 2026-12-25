import assert from "node:assert/strict";
import { mkdtemp, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";

import { random } from "../lib/random.js";
import { Rounds, gameKey } from "../lib/server.js";
import * as balloon from "../balloon/logic.js";
import * as snake from "../snake/logic.js";
import * as spot from "../spot/logic.js";
import * as tetris from "../tetris/logic.js";

/** Plays a round as a browser does, with random moves, noting them. */
function play(logic, seed) {
  const pick = random(99);
  const state = logic.start(seed);
  const moves = [];
  while (!state.over) {
    const now = pick() < 0.2 ? [logic.MOVES[pick.below(logic.MOVES.length)]] : [];
    for (const name of now) moves.push([state.tick, name]);
    logic.step(state, now);
  }
  return { state, moves };
}

for (const [name, logic] of Object.entries({ snake, tetris, balloon, spot })) {
  test(`${name}: the server scores a round as the browser played it`, () => {
    const rounds = new Rounds();
    const { round, seed } = rounds.start(0);
    const { state, moves } = play(logic, seed);
    const took = state.tick * logic.TICK_MS;
    assert.deepEqual(rounds.finish(logic, round, moves, took), { score: state.score });
    // Once only.
    assert.match(rounds.finish(logic, round, moves, took).error, /no such round/);
  });

  test(`${name}: a round can't be faster than its moves`, () => {
    const rounds = new Rounds();
    const { round, seed } = rounds.start(0);
    const { state, moves } = play(logic, seed);
    // Well under the time its ticks take, beyond the slack.
    const result = rounds.finish(logic, round, moves, state.tick * logic.TICK_MS - 5_000);
    if (state.tick * logic.TICK_MS > 5_000) assert.match(result.error, /faster/);
  });
}

test("moves must be in order, and known", () => {
  const rounds = new Rounds();
  for (const moves of [[[2, "up"], [1, "up"]], [[0, "jump"]], "up", [[0.5, "up"]]]) {
    const { round } = rounds.start(0);
    assert.match(rounds.finish(snake, round, moves, 60_000).error, /moves are/);
  }
});

test("a game's key is in its variable, or in its file", async (t) => {
  const folder = await mkdtemp(join(tmpdir(), "keys-"));
  t.after(() => rm(folder, { recursive: true }));
  await writeFile(join(folder, "big-game"), "from-the-file\n");
  const files = { INNBY_GAME_KEYS_DIR: folder };
  assert.equal(await gameKey("big-game", files), "from-the-file");
  assert.equal(await gameKey("big-game", { ...files, INNBY_GAME_KEY_BIG_GAME: "its-own" }), "its-own");
  // One that Innby doesn't offer has no file, and one that nobody gave a key has neither.
  assert.equal(await gameKey("snake", files), undefined);
  assert.equal(await gameKey("snake", { INNBY_GAME_KEY_SNAKE: "" }), undefined);
  // A folder that can't be read is a fault, not a game without a key.
  await assert.rejects(gameKey("snake", { INNBY_GAME_KEYS_DIR: join(folder, "big-game") }), { code: "ENOTDIR" });
});
