// Serves the example games, in plain Node with no packages: each game's files at
// /{game}/, the shared ones at /lib/, and the game's API at /{game}/api/, which works its
// scores out and sends them to Innby. A game with rules (a logic.js) is played in the
// browser and replayed here; one with a server of its own (a server.js) is played here, over
// a WebSocket. See docs/games.md.
//
//   PORT                 where to listen (8082)
//   INNBY_URL            the site's origin, for a game in the browser alone, which calls it
//   INNBY_INTERNAL_URL   Innby's internal API, which takes the scores
//                        (http://localhost:8083; in a cluster, its internal Service)
//   INNBY_GAME_KEY_{ID}  each game's key, from `innby game-key {id}`, e.g.
//                        INNBY_GAME_KEY_SNAKE; without it, the game plays but keeps
//                        no scores
//   INNBY_GAME_KEYS_DIR  or a folder with a file for each key, named by the game's id, as
//                        `innby game-key --dir` writes them
//
// It's a small server for small games: put a proxy in front for HTTPS.
import { createReadStream } from "node:fs";
import { readdir, stat } from "node:fs/promises";
import { createServer } from "node:http";
import { extname, join, normalize, sep } from "node:path";
import { fileURLToPath } from "node:url";

import { Innby, gameApi, gameKey, liveApi } from "./lib/server.js";

const root = fileURLToPath(new URL(".", import.meta.url));
const port = Number(process.env.PORT || 8082);
const internal = process.env.INNBY_INTERNAL_URL || "http://localhost:8083";

const TYPES = {
  ".html": "text/html; charset=utf-8",
  ".js": "text/javascript; charset=utf-8",
  ".css": "text/css; charset=utf-8",
  ".svg": "image/svg+xml",
  ".png": "image/png",
  ".wasm": "application/wasm",
};

// Scripts and styles from this origin only; Innby's site too, for the browser-only
// games, which call it from the page; and WebAssembly, for games written in Rust.
const policy = [
  "default-src 'self'",
  `connect-src 'self' ${process.env.INNBY_URL || ""}`.trim(),
  "script-src 'self' 'unsafe-inline' 'wasm-unsafe-eval'",
  "style-src 'self' 'unsafe-inline'",
  "frame-ancestors 'none'",
  "base-uri 'none'",
].join("; ");

/** Each game that scores here, by id: its API, as `{ request, upgrade }`. */
async function games() {
  const apis = new Map();
  for (const { name } of (await readdir(root, { withFileTypes: true })).filter((entry) => entry.isDirectory())) {
    if (name === "lib" || name === "test") continue;
    const files = await readdir(join(root, name));
    const file = ["logic.js", "server.js"].find((file) => files.includes(file));
    if (!file) continue;
    // Some of a game may have to be built first: `just games`.
    const game = await import(join(root, name, file)).catch((error) => {
      console.warn(`${name}: its ${file} didn't load, so it's left out: ${error.message}`);
    });
    if (!game) continue;
    const key = await gameKey(name);
    if (!key) console.warn(`${name}: no key, so its scores aren't kept`);
    const innby = key ? new Innby(internal, name, key) : null;
    apis.set(name, file === "logic.js" ? { request: gameApi(game, innby) } : liveApi(game.play, innby));
  }
  return apis;
}

const apis = await games();

const server = createServer(async (request, response) => {
  response.setHeader("Content-Security-Policy", policy);
  response.setHeader("Referrer-Policy", "no-referrer");
  response.setHeader("X-Content-Type-Options", "nosniff");
  try {
    const path = new URL(request.url, "http://game").pathname;
    // For the kubelet's probes.
    if (path === "/healthz") {
      response.writeHead(200, { "Content-Type": "text/plain" }).end("ok");
      return;
    }
    const [, game, rest] = path.match(/^\/([a-z0-9-]+)\/(.*)$/) ?? [];
    if (game && rest.startsWith("api/")) {
      const api = apis.get(game);
      if (api && (await api.request(request, response, rest.slice(4)))) return;
      response.writeHead(404).end();
      return;
    }
    if (request.method !== "GET" && request.method !== "HEAD") {
      response.writeHead(405).end();
      return;
    }
    // A file under the games' folder, never outside it, and never this server's own.
    let file = normalize(join(root, decodeURIComponent(path)));
    if (!file.startsWith(root) || file === join(root, "serve.js") || file.includes(`${sep}test${sep}`)) {
      response.writeHead(404).end();
      return;
    }
    if ((await stat(file).catch(() => null))?.isDirectory()) {
      // Its page's links are relative to the folder.
      if (!path.endsWith("/")) {
        response.writeHead(301, { Location: `${path}/` }).end();
        return;
      }
      file = join(file, "index.html");
    }
    const type = TYPES[extname(file)];
    if (!type || !(await stat(file).catch(() => null))?.isFile()) {
      response.writeHead(404).end();
      return;
    }
    response.writeHead(200, { "Content-Type": type, "Cache-Control": "no-cache" });
    createReadStream(file).pipe(response);
  } catch (error) {
    console.error(error);
    if (!response.headersSent) response.writeHead(500);
    response.end();
  }
});
server.on("upgrade", (request, socket, head) => {
  // Node leaves the socket to us from here, its errors too.
  socket.on("error", () => socket.destroy());
  const [, game, rest] = request.url.match(/^\/([a-z0-9-]+)\/api\/([a-z]+)$/) ?? [];
  if (!apis.get(game)?.upgrade?.(request, socket, head, rest)) {
    socket.end("HTTP/1.1 404 Not Found\r\nConnection: close\r\nContent-Length: 0\r\n\r\n");
  }
});
server.listen(port, () => {
  console.log(`games on :${port}: ${[...apis.keys()].join(", ") || "none"} keep the scores`);
});
