// What a game's server needs, in plain Node with no packages: rounds, their scores, and
// passing those to Innby's internal API. See docs/games.md. There are two kinds of round.
//
// One that's played in the browser and replayed here, `gameApi`, goes:
//   1. POST {game}/api/rounds: the server makes a seed, and notes when.
//   2. The browser plays with the game's logic and that seed, noting every move.
//   3. POST {game}/api/rounds/{round} with {moves, token, lang}: the server replays the
//      moves from the seed with the same logic, which gives the score, and sends it to
//      Innby with the guest's token and the game's key. A round can be finished once.
//
// The browser never says what it scored, so it can't make a score up. It could still
// send moves a program chose, but only in real time: a round whose moves need longer
// than it took is refused.
//
// One that's played here as it happens, `liveApi`, is for a game that can't be replayed,
// or is over before a replay would tell anything. It goes:
//   1. The page opens a WebSocket, {game}/api/play, and says who's playing: {token, lang}.
//   2. The server plays the round with it, over that connection, and works the score out.
//   3. It sends the score to Innby, and the page the score and the table.
import { randomInt, randomUUID } from "node:crypto";
import { readFile } from "node:fs/promises";
import { join } from "node:path";

import { replay } from "./replay.js";
import { accept } from "./websocket.js";

/** How long a round may last before it can't be finished. */
const ROUND_LIFETIME_MS = 2 * 60 * 60 * 1000;
/** Rounds kept at once; the oldest go first. */
const MOST_ROUNDS = 10_000;
/** Room for the network and timers, when checking a round took as long as its moves. */
const SLACK_MS = 2_000;
/** The most moves a round may send. */
const MOST_MOVES = 50_000;

export class Rounds {
  #rounds = new Map();

  /** A new round: its id, and the seed the browser plays it with. */
  start(now = Date.now()) {
    const round = randomUUID();
    const seed = randomInt(2 ** 32);
    this.#rounds.set(round, { seed, startedAt: now });
    if (this.#rounds.size > MOST_ROUNDS) {
      this.#rounds.delete(this.#rounds.keys().next().value);
    }
    return { round, seed };
  }

  /**
   * The round's score, from its moves, or why it doesn't count. Takes the round, so
   * it can't be finished twice.
   */
  finish(logic, round, moves, now = Date.now()) {
    const started = this.#rounds.get(round);
    this.#rounds.delete(round);
    if (!started || now - started.startedAt > ROUND_LIFETIME_MS) {
      return { error: "no such round, or it's too old" };
    }
    if (!validMoves(logic, moves)) {
      return { error: "moves are [tick, move] pairs, in order" };
    }
    // As many ticks as the round had time for: no more.
    const maxTicks = Math.floor((now - started.startedAt + SLACK_MS) / logic.TICK_MS);
    const state = replay(logic, started.seed, moves, maxTicks);
    if (!state.over) {
      return { error: "the round isn't over, or was played faster than it could be" };
    }
    return { score: state.score };
  }
}

function validMoves(logic, moves) {
  if (!Array.isArray(moves) || moves.length > MOST_MOVES) return false;
  let last = 0;
  for (const move of moves) {
    if (!Array.isArray(move) || move.length !== 2) return false;
    const [tick, name] = move;
    if (!Number.isInteger(tick) || tick < last || !logic.MOVES.includes(name)) return false;
    last = tick;
  }
  return true;
}

/**
 * A game's key, from `innby game-key {id}`: in INNBY_GAME_KEY_{ID}, or in the file named by
 * the game's id in the folder INNBY_GAME_KEYS_DIR, where `innby game-key --dir` puts it.
 * Undefined without one.
 */
export async function gameKey(game, env = process.env) {
  const key = env[`INNBY_GAME_KEY_${game.toUpperCase().replaceAll("-", "_")}`];
  if (key || !env.INNBY_GAME_KEYS_DIR) return key || undefined;
  try {
    return (await readFile(join(env.INNBY_GAME_KEYS_DIR, game), "utf8")).trim() || undefined;
  } catch (error) {
    // Innby doesn't offer the game. Anything else, such as a folder it may not read, is a fault.
    if (error.code === "ENOENT") return undefined;
    throw error;
  }
}

/** Innby's internal API, for one game: where it is (INNBY_INTERNAL_URL) and the game's key. */
export class Innby {
  constructor(url, game, key) {
    this.url = url.replace(/\/$/, "");
    this.game = game;
    this.key = key;
  }

  /** Sends a score, and answers Innby's status and high score table. */
  send(token, score, lang) {
    return this.#call("POST", token, lang, { score });
  }

  /** The guest's event's high score table. */
  table(token, lang) {
    return this.#call("GET", token, lang);
  }

  async #call(method, token, lang, body) {
    const query = new URLSearchParams({ lang: lang || "en" });
    const response = await fetch(
      `${this.url}/internal/games/${this.game}/scores?${query}`,
      {
        method,
        headers: {
          Authorization: `Bearer ${this.key}`,
          "Innby-Token": token,
          "Content-Type": "application/json",
        },
        body: body && JSON.stringify(body),
      },
    );
    const text = await response.text();
    return { status: response.status, body: response.ok ? JSON.parse(text) : { error: text } };
  }
}

/** Gives Innby a round's score, when there's someone to keep it for, and answers the page. */
async function keep(innby, { token, lang }, score) {
  // Without a token, as when someone opens the game by itself, the score isn't kept.
  if (!token || !innby) return { status: 200, body: { score, saved: false } };
  const kept = await innby.send(token, score, lang);
  return { status: kept.status, body: { score, saved: kept.status === 200, ...kept.body } };
}

function answer(response, { status, body }) {
  response.writeHead(status, { "Content-Type": "application/json", "Cache-Control": "no-store" });
  response.end(JSON.stringify(body));
}

/** Answers `GET scores` with the guest's event's table, and returns false for the rest. */
async function table(innby, request, response, path) {
  if (request.method !== "GET" || path !== "scores") return false;
  const token = request.headers.authorization?.replace(/^Bearer /, "");
  const lang = new URL(request.url, "http://game").searchParams.get("lang");
  const none = { status: 401, body: { error: "no token" } };
  answer(response, token && innby ? await innby.table(token, lang) : none);
  return true;
}

/**
 * The API a game's page calls, under `{game}/api/`: rounds, and the table. Answers a
 * request it handles, and returns false for one it doesn't.
 */
export function gameApi(logic, innby) {
  const rounds = new Rounds();
  return async (request, response, path) => {
    if (request.method === "POST" && path === "rounds") {
      answer(response, { status: 200, body: rounds.start() });
      return true;
    }
    const finishing = path.match(/^rounds\/([0-9a-f-]{36})$/);
    if (request.method === "POST" && finishing) {
      const body = await readJson(request);
      const result = rounds.finish(logic, finishing[1], body?.moves);
      answer(response, result.error ? { status: 422, body: result } : await keep(innby, body, result.score));
      return true;
    }
    return table(innby, request, response, path);
  };
}

/** How long a page has to say who's playing. */
const HELLO_MS = 10_000;

/**
 * The API of a game that's played on its server: the table, as above, and rounds, each a
 * WebSocket to `{game}/api/play`. `play(connection)` plays one, and resolves to its score,
 * or to nothing when the round doesn't count; what the page and it say to each other is
 * theirs. The page then gets `{score, saved, …}` with Innby's table, or `{error}`.
 *
 * There are at most `most` rounds at once, and one for each player.
 */
export function liveApi(play, innby, most = 1000) {
  const playing = new Map();

  async function round(connection, who) {
    // Someone who's come back, as by loading the page again, is done with the round they left.
    const player = who.token || connection;
    playing.get(player)?.close();
    if (playing.size >= most) return { error: "full" };
    playing.set(player, connection);
    connection.once("close", () => {
      if (playing.get(player) === connection) playing.delete(player);
    });
    const score = await play(connection);
    if (score === undefined || connection.closed) return { error: "no score" };
    try {
      return (await keep(innby, who, score)).body;
    } catch (error) {
      console.error(error);
      return { score, saved: false };
    }
  }

  return {
    request: (request, response, path) => table(innby, request, response, path),
    upgrade(request, socket, head, path) {
      if (path !== "play") return false;
      const connection = accept(request, socket, head);
      if (!connection) return true;
      const late = setTimeout(() => connection.close(1008), HELLO_MS);
      connection.once("close", () => clearTimeout(late));
      connection.once("message", async (hello) => {
        clearTimeout(late);
        const { token, lang } = parse(hello) ?? {};
        const result = await round(connection, { token: token && String(token), lang }).catch((error) => {
          console.error(error);
          return { error: "failed" };
        });
        connection.send(JSON.stringify(result));
        connection.close();
      });
      return true;
    },
  };
}

function parse(text) {
  try {
    return JSON.parse(text);
  } catch {
    return null;
  }
}

/** A request's JSON body, up to 1 MiB, or null. */
async function readJson(request) {
  let size = 0;
  const chunks = [];
  for await (const chunk of request) {
    size += chunk.length;
    if (size > 1024 * 1024) return null;
    chunks.push(chunk);
  }
  return parse(Buffer.concat(chunks).toString("utf8"));
}
