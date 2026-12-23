// The server's end of a WebSocket (RFC 6455), in plain Node with no packages: as much of it
// as a game played on its server needs, which is small messages both ways, soon. No
// extensions, so nothing is compressed.
import { createHash } from "node:crypto";
import { EventEmitter } from "node:events";

/** The largest message the browser may send. */
const LARGEST = 16 * 1024;
/** The most parts it may come in. */
const MOST_PARTS = 64;
/** How much may wait for a browser that's fallen behind, before it's given up on. */
const MOST_WAITING = 1024 * 1024;

const [MORE, TEXT, BINARY, CLOSE, PING, PONG] = [0x0, 0x1, 0x2, 0x8, 0x9, 0xa];

/**
 * Takes a request to upgrade, from an `http.Server`'s "upgrade" event, and returns its
 * connection, or null for one that isn't asking for a WebSocket, which it refuses.
 */
export function accept(request, socket, head) {
  const { upgrade, "sec-websocket-key": key, "sec-websocket-version": version } = request.headers;
  if (request.method !== "GET" || upgrade?.toLowerCase() !== "websocket" || version !== "13" ||
      !/^[A-Za-z0-9+/]{22}==$/.test(key ?? "")) {
    socket.end("HTTP/1.1 400 Bad Request\r\nConnection: close\r\nContent-Length: 0\r\n\r\n");
    return null;
  }
  const proof = createHash("sha1").update(`${key}258EAFA5-E914-47DA-95CA-C5AB0DC85B11`).digest("base64");
  socket.write("HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\n" +
    `Sec-WebSocket-Accept: ${proof}\r\n\r\n`);
  return new Connection(socket, head);
}

/**
 * One browser's connection. Emits "message" with each message, a string or a Buffer as it
 * was sent, and "close" once, however it ends. Nothing is lost before someone listens:
 * what comes in is read from the next turn of the event loop on.
 */
export class Connection extends EventEmitter {
  #socket;
  #waiting;
  /** The kind of a message that's come in part, and its parts. */
  #kind = null;
  #parts = [];
  #pings = [];
  #closed = false;

  constructor(socket, head) {
    super();
    this.#socket = socket;
    this.#waiting = head;
    socket.setTimeout(0);
    // Each message goes at once, rather than wait for more to go with it.
    socket.setNoDelay(true);
    socket.on("data", (data) => this.#read(data));
    socket.on("error", () => socket.destroy());
    socket.on("end", () => socket.end());
    socket.on("close", () => this.#gone());
    if (head.length) setImmediate(() => this.#read(Buffer.alloc(0)));
  }

  get closed() {
    return this.#closed;
  }

  /** How many bytes are still to go: more than a few means the browser has fallen behind. */
  get waiting() {
    return this.#socket.writableLength;
  }

  /** Sends a message: text for a string, or else bytes. */
  send(data) {
    if (typeof data === "string") this.#write(TEXT, Buffer.from(data));
    else this.#write(BINARY, data);
  }

  /** Says goodbye, and hangs up. */
  close(code = 1000) {
    if (this.#closed) return;
    const reason = Buffer.alloc(2);
    reason.writeUInt16BE(code);
    this.#write(CLOSE, reason);
    this.#gone();
    this.#socket.end();
    // For one that doesn't hang up in turn.
    setTimeout(() => this.#socket.destroy(), 2_000).unref();
  }

  /** How long a message takes there and back, in milliseconds: the browser answers by itself. */
  ping() {
    return new Promise((resolve) => {
      this.#pings.push({ sent: performance.now(), resolve });
      this.#write(PING, Buffer.from([this.#pings.length & 0xff]));
    });
  }

  #gone() {
    if (this.#closed) return;
    this.#closed = true;
    this.emit("close");
  }

  #write(kind, data) {
    if (this.#closed || !this.#socket.writable) return;
    if (this.waiting > MOST_WAITING) {
      this.#socket.destroy();
      return;
    }
    const header = Buffer.alloc(data.length < 126 ? 2 : data.length < 65536 ? 4 : 10);
    header[0] = 0x80 | kind;
    if (header.length === 2) {
      header[1] = data.length;
    } else if (header.length === 4) {
      header[1] = 126;
      header.writeUInt16BE(data.length, 2);
    } else {
      header[1] = 127;
      header.writeBigUInt64BE(BigInt(data.length), 2);
    }
    this.#socket.cork();
    this.#socket.write(header);
    this.#socket.write(data);
    this.#socket.uncork();
  }

  #read(data) {
    this.#waiting = this.#waiting.length ? Buffer.concat([this.#waiting, data]) : data;
    while (!this.#closed) {
      const frame = this.#next();
      if (!frame) return;
      if (frame.wrong) {
        this.close(frame.wrong);
        return;
      }
      this.#take(frame);
    }
  }

  /** The next whole frame there is, null when there isn't one yet, or what's wrong with it. */
  #next() {
    const from = this.#waiting;
    if (from.length < 2) return null;
    const last = Boolean(from[0] & 0x80);
    const kind = from[0] & 0x0f;
    let size = from[1] & 0x7f;
    let at = 2;
    // Extensions we didn't agree to, or a browser that doesn't mask what it sends as it must.
    if (from[0] & 0x70 || !(from[1] & 0x80)) return { wrong: 1002 };
    if (size === 126) {
      if (from.length < 4) return null;
      size = from.readUInt16BE(2);
      at = 4;
    } else if (size === 127) {
      return { wrong: 1009 };
    }
    if (size > LARGEST) return { wrong: 1009 };
    if (from.length < at + 4 + size) return null;
    const mask = from.subarray(at, at + 4);
    // A copy, since what's read is passed on.
    const data = Buffer.from(from.subarray(at + 4, at + 4 + size));
    for (let i = 0; i < size; i += 1) data[i] ^= mask[i & 3];
    this.#waiting = from.subarray(at + 4 + size);
    return { last, kind, data };
  }

  #take({ last, kind, data }) {
    if (kind >= CLOSE) {
      if (!last || data.length > 125) this.close(1002);
      else if (kind === CLOSE) this.close();
      else if (kind === PING) this.#write(PONG, data);
      else if (kind === PONG) {
        const ping = this.#pings.shift();
        ping?.resolve(performance.now() - ping.sent);
      } else this.close(1002);
      return;
    }
    // A new message while one is on its way in parts, or a part of none.
    if ((kind === MORE) !== (this.#kind !== null) || kind > BINARY) {
      this.close(1002);
      return;
    }
    this.#kind ??= kind;
    this.#parts.push(data);
    if (this.#parts.length > MOST_PARTS || this.#parts.reduce((sum, part) => sum + part.length, 0) > LARGEST) {
      this.close(1009);
      return;
    }
    if (!last) return;
    const whole = this.#parts.length === 1 ? data : Buffer.concat(this.#parts);
    const text = this.#kind === TEXT;
    this.#kind = null;
    this.#parts = [];
    this.emit("message", text ? whole.toString("utf8") : whole);
  }
}
