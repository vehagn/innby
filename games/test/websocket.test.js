// The server's end of a WebSocket, with Node's own client at the other, and raw bytes for
// what no browser would send.
import assert from "node:assert/strict";
import { once } from "node:events";
import { createServer } from "node:http";
import { connect } from "node:net";
import { test } from "node:test";

import { accept } from "../lib/websocket.js";

/** A server that hands each connection to `take`: its port. */
async function serve(t, take) {
  const server = createServer((request, response) => response.end());
  server.on("upgrade", (request, socket, head) => {
    const connection = accept(request, socket, head);
    if (connection) take(connection);
  });
  server.listen(0);
  await once(server, "listening");
  t.after(() => server.close());
  return server.address().port;
}

/** A frame as a browser sends it, masked. */
function frame(first, data, second = 0x80 | data.length) {
  const mask = [1, 2, 3, 4];
  return Buffer.from([first, second, ...mask, ...Buffer.from(data).map((byte, i) => byte ^ mask[i % 4])]);
}

/** Opens a connection by hand and sends `bytes` on it: what comes back, after the handshake. */
async function raw(port, bytes) {
  const socket = connect(port, "localhost");
  const parts = [];
  socket.on("data", (part) => parts.push(part));
  socket.write("GET / HTTP/1.1\r\nHost: x\r\nConnection: Upgrade\r\nUpgrade: websocket\r\n" +
    "Sec-WebSocket-Version: 13\r\nSec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\n\r\n");
  socket.write(bytes);
  await once(socket, "end");
  socket.end();
  const all = Buffer.concat(parts);
  const end = all.indexOf("\r\n\r\n") + 4;
  // The answer RFC 6455 gives for that key.
  assert.match(all.subarray(0, end).toString(), /^HTTP\/1\.1 101 [^]*s3pPLMBiTxaQ9kYGzzhZRbK\+xOo=/);
  return [...all.subarray(end)];
}

test("messages of every size go both ways, as they were sent", async (t) => {
  const port = await serve(t, (connection) => connection.on("message", (message) => connection.send(message)));
  const socket = new WebSocket(`ws://localhost:${port}/`);
  socket.binaryType = "arraybuffer";
  await once(socket, "open");
  for (const size of [0, 1, 125, 126, 16_384]) {
    const text = "å".repeat(size / 2);
    socket.send(text);
    assert.equal((await once(socket, "message"))[0].data, text);
    const bytes = Uint8Array.from({ length: size }, (_, i) => i % 251);
    socket.send(bytes);
    assert.deepEqual(new Uint8Array((await once(socket, "message"))[0].data), bytes);
  }
  socket.close();
  assert.equal((await once(socket, "close"))[0].wasClean, true);
});

test("the server's goodbye, and how long the way there and back is", async (t) => {
  let closes = 0;
  const port = await serve(t, async (connection) => {
    connection.on("close", () => { closes += 1; });
    const trip = await connection.ping();
    connection.send(String(trip > 0 && trip < 1000));
    connection.send(new Uint8Array(70_000));
    connection.close(4001);
    connection.close();
    connection.send("too late");
  });
  const socket = new WebSocket(`ws://localhost:${port}/`);
  socket.binaryType = "arraybuffer";
  const messages = [];
  socket.addEventListener("message", ({ data }) => messages.push(data));
  const [closed] = await once(socket, "close");
  assert.equal(closed.code, 4001);
  assert.equal(messages[0], "true");
  assert.equal(messages[1].byteLength, 70_000);
  assert.equal(messages.length, 2);
  assert.equal(closes, 1);
});

test("a message in parts is one, and may have a ping between them", async (t) => {
  const got = [];
  const port = await serve(t, (connection) => connection.on("message", (message) => got.push(message)));
  const answer = await raw(port, Buffer.concat([
    frame(0x01, "go"), frame(0x89, "?"), frame(0x80, "ne"), frame(0x88, []),
  ]));
  assert.deepEqual(got, ["gone"]);
  // The pong, with what the ping had, and goodbye.
  assert.deepEqual(answer, [0x8a, 1, "?".charCodeAt(0), 0x88, 2, 0x03, 0xe8]);
});

test("what breaks the rules ends the connection", async (t) => {
  const port = await serve(t, (connection) => connection.on("message", () => assert.fail("it was taken")));
  const wrong = { 0x03ea: [
    [0x81, 0x01, 0x20], // not masked
    frame(0xc1, "x"), // compressed, which wasn't agreed to
    frame(0x80, "x"), // more of nothing
    frame(0x83, "x"), // of no known kind
    frame(0x09, "x"), // a ping in parts
  ], 0x03f1: [
    [0x82, 0xfe, 0x40, 0x01], // one byte over the most
    [0x82, 0xff, 0, 0, 0, 0, 0, 1, 0, 0],
    Buffer.concat([frame(0x02, "x"), ...Array(64).fill(frame(0x00, ""))]), // in too many parts
  ] };
  for (const [code, all] of Object.entries(wrong)) {
    for (const bytes of all) assert.deepEqual(await raw(port, Buffer.from(bytes)), [0x88, 2, code >> 8, code & 0xff]);
  }
});

test("a request that isn't for a WebSocket is refused", async (t) => {
  const port = await serve(t, () => assert.fail("it was taken"));
  const socket = connect(port, "localhost");
  socket.end("GET / HTTP/1.1\r\nHost: x\r\nConnection: Upgrade\r\nUpgrade: websocket\r\nSec-WebSocket-Version: 13\r\n\r\n");
  assert.match(String((await once(socket, "data"))[0]), /^HTTP\/1\.1 400 /);
});
