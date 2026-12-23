// Games played on their server: who plays, and how a round ends, at both ends.
import assert from "node:assert/strict";
import { EventEmitter, once } from "node:events";
import { createServer } from "node:http";
import { test } from "node:test";
import { setTimeout as sleep } from "node:timers/promises";

import { connect } from "../lib/client.js";
import { liveApi } from "../lib/server.js";

/** An Innby that keeps what it's sent. */
function innby() {
  const sent = [];
  return {
    sent,
    send: async (token, score, lang) => {
      sent.push([token, score, lang]);
      return { status: 200, body: { scores: [{ score }], yours: score } };
    },
  };
}

/** Serves a game at /, and returns what opens a round of it for someone. */
async function serve(t, ...game) {
  const { upgrade } = liveApi(...game);
  const server = createServer();
  server.on("upgrade", (request, socket, head) => upgrade(request, socket, head, "play"));
  server.listen(0);
  await once(server, "listening");
  t.after(() => server.close());
  const url = `localhost:${server.address().port}/`;
  const open = async (hello) => {
    const socket = new WebSocket(`ws://${url}`);
    const said = [];
    socket.addEventListener("message", ({ data }) => said.push(JSON.parse(data)));
    const closed = once(socket, "close").then(() => said);
    await once(socket, "open");
    socket.send(typeof hello === "string" ? hello : JSON.stringify(hello));
    return { socket, said, closed };
  };
  return Object.assign(open, { url });
}

test("the score is the server's, and goes to Innby with the guest's token", async (t) => {
  const site = innby();
  const open = await serve(t, async (connection) => {
    // Whatever the page says of its score is only something it says.
    assert.equal((await once(connection, "message"))[0], '{"score":999}');
    return 7;
  }, site);
  const { socket, closed } = await open({ token: "kari", lang: "nb" });
  await sleep(20);
  socket.send('{"score":999}');
  assert.deepEqual(await closed, [{ score: 7, saved: true, scores: [{ score: 7 }], yours: 7 }]);
  assert.deepEqual(site.sent, [["kari", 7, "nb"]]);
});

test("a round nobody can keep the score of is played all the same", async (t) => {
  const play = async () => 7;
  const cases = [
    [[play, null], {}, { score: 7, saved: false }],
    [[play, innby()], {}, { score: 7, saved: false }],
    [[play, innby()], "hello", { score: 7, saved: false }],
    [[async () => undefined, innby()], { token: "kari" }, { error: "no score" }],
  ];
  for (const [game, hello, answer] of cases) {
    assert.deepEqual(await (await (await serve(t, ...game))(hello)).closed, [answer]);
  }
});

test("someone who comes back leaves the round they were in, and only so many play at once", async (t) => {
  const site = innby();
  const rounds = new EventEmitter();
  const open = await serve(t, (connection) => new Promise((resolve) => {
    rounds.once("over", () => resolve(3));
    connection.once("close", () => resolve());
  }), site, 2);
  const first = await open({ token: "kari" });
  const other = await open({ token: "ola" });
  await sleep(20);
  assert.deepEqual(await (await open({ token: "per" })).closed, [{ error: "full" }]);
  const again = await open({ token: "kari" });
  assert.deepEqual(await first.closed, [], "its page isn't told a score");
  rounds.emit("over");
  assert.equal((await again.closed)[0].score, 3);
  assert.equal((await other.closed)[0].score, 3);
  assert.deepEqual(site.sent.map(([token]) => token).sort(), ["kari", "ola"]);
});

test("a game that breaks, or an Innby that doesn't answer, ends the round and not the server", async (t) => {
  t.mock.method(console, "error", () => {});
  const broken = await serve(t, async () => { throw new Error("broken"); }, innby());
  assert.deepEqual(await (await broken({ token: "kari" })).closed, [{ error: "failed" }]);
  const site = { send: async () => { throw new Error("away"); } };
  const unkept = await serve(t, async () => 7, site);
  assert.deepEqual(await (await unkept({ token: "kari" })).closed, [{ score: 7, saved: false }]);
});

test("the page hears what the server says, and when the connection is lost", async (t) => {
  t.after(() => { delete globalThis.location; });
  const hear = async (play) => {
    const open = await serve(t, play, innby());
    globalThis.location = { href: `http://${open.url}#part` };
    return new Promise((resolve) => {
      const all = [];
      const socket = connect({ token: "kari", lang: "nb" }, (words) => {
        all.push(words);
        if (words.ready) socket.send("on with it");
      });
      socket.addEventListener("close", () => setTimeout(resolve, 0, all));
    });
  };
  assert.deepEqual(await hear(async (connection) => {
    connection.send('{"ready":true}');
    assert.equal((await once(connection, "message"))[0], "on with it");
    return 0;
  }), [{ ready: true }, { score: 0, saved: true, scores: [{ score: 0 }], yours: 0 }]);
  assert.deepEqual(await hear(async (connection) => connection.close()), [{ error: "lost" }]);
});
