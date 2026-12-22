// Spot the guest's page: draws the wanted guest and the crowd, turns a pointer on the
// board into the guest under it, and plays games with ../lib/client.js. The guests are
// drawn here, with the canvas's own shapes, so nothing is loaded from anywhere; the music
// and sounds are made in ./sound.js, from the same states that are drawn.
import { guest, play, scores, showScores, wayBack } from "../lib/client.js";
import * as logic from "./logic.js";
import { sound } from "./sound.js";

// Party guests of our own, as many as logic.FACES: the same head, smile and bow tie, told
// apart by hat, its colour, glasses and moustache. Any two share one of those, so no
// single feature gives the wanted one away.
const ORANGE = "#f08a3c";
const VIOLET = "#9a7be0";
const GUESTS = [
  { hat: "cone", colour: ORANGE, glasses: true, moustache: false },
  { hat: "cone", colour: VIOLET, glasses: false, moustache: true },
  { hat: "bowler", colour: VIOLET, glasses: true, moustache: true },
  { hat: "bowler", colour: ORANGE, glasses: false, moustache: false },
];
const HEAD = "#ffd98a";
const INK = "#3a2a1c";
const TIE = "#e4572e";
const TEXT = "#ece8df";
const STRIP = "#2c3a40";
const MISS = "#b3402a";
const FOUND = "#2a7d6f";
/** How long a wrong click shows, in ticks: long enough to see, and gone before the next. */
const FLASH_TICKS = 6;

const who = guest();
wayBack(document.getElementById("back"));
const board = document.getElementById("board");
const paint = board.getContext("2d");
// The crowd is a square as wide as the board; the strip left above it says who's wanted.
const side = board.width;
const strip = board.height - side;
const button = document.getElementById("start");
const sounds = sound(document.getElementById("sound"));
const [score, round, reward, result, note, table] = [
  "score", "round", "reward", "result", "note", "scores",
].map((id) => document.getElementById(id));

/** One guest, in the square of this size with its corner at x, y. */
function face(kind, x, y, size) {
  const { hat, colour, glasses, moustache } = GUESTS[kind];
  const at = (u, v) => [x + u * size, y + v * size];
  const disc = (fill, u, v, radius, from = 0, to = 2 * Math.PI) => {
    paint.fillStyle = fill;
    paint.beginPath();
    paint.arc(...at(u, v), radius * size, from, to);
    paint.fill();
  };
  const shape = (fill, ...corners) => {
    paint.fillStyle = fill;
    paint.beginPath();
    corners.forEach(([u, v], i) => (i ? paint.lineTo(...at(u, v)) : paint.moveTo(...at(u, v))));
    paint.fill();
  };
  const line = (width, trace) => {
    paint.strokeStyle = INK;
    paint.lineWidth = width * size;
    paint.beginPath();
    trace();
    paint.stroke();
  };

  disc(HEAD, 0.5, 0.58, 0.27);
  if (hat === "cone") {
    shape(colour, [0.3, 0.37], [0.5, 0.07], [0.7, 0.37]);
    disc(TEXT, 0.5, 0.07, 0.045);
  } else {
    disc(colour, 0.5, 0.37, 0.2, Math.PI, 2 * Math.PI);
    paint.fillRect(...at(0.22, 0.34), 0.56 * size, 0.055 * size);
  }
  disc(INK, 0.41, 0.56, 0.03);
  disc(INK, 0.59, 0.56, 0.03);
  line(0.03, () => paint.arc(...at(0.5, 0.65), 0.1 * size, 0.15 * Math.PI, 0.85 * Math.PI));
  if (glasses) {
    for (const u of [0.41, 0.59]) line(0.025, () => paint.arc(...at(u, 0.56), 0.075 * size, 0, 2 * Math.PI));
    line(0.025, () => {
      paint.moveTo(...at(0.485, 0.56));
      paint.lineTo(...at(0.515, 0.56));
    });
  }
  if (moustache) {
    shape(INK, [0.5, 0.645], [0.36, 0.7], [0.44, 0.62]);
    shape(INK, [0.5, 0.645], [0.64, 0.7], [0.56, 0.62]);
  }
  shape(TIE, [0.5, 0.9], [0.37, 0.84], [0.37, 0.96]);
  shape(TIE, [0.5, 0.9], [0.63, 0.84], [0.63, 0.96]);
}

function text(words, x, y, align, size) {
  paint.fillStyle = TEXT;
  paint.font = `600 ${size}px system-ui, sans-serif`;
  paint.textAlign = align;
  paint.textBaseline = "middle";
  paint.fillText(words, x, y);
}

/** The place of a wrong click that's still showing, or -1. */
function flashing(state) {
  const { missed } = state;
  return state.phase === "search" && !state.over && missed && state.tick - missed.tick < FLASH_TICKS
    ? missed.cell
    : -1;
}

// The game last drawn, which a pointer is read against, and what its picture showed.
let shown = null;
let picture = "";

function draw(state) {
  sounds.hear(state);
  score.textContent = state.score;
  round.textContent = `Round ${state.round} of ${logic.ROUNDS}`;
  reward.textContent = state.reward;
  // The crowd stands still, so it's painted again only when what shows changes, not on
  // every tick; and from the state alone, so a wrong click shows as the rules saw it.
  const flash = flashing(state);
  const now = [state.round, state.phase, state.wanted, state.over, flash].join();
  if (state === shown && now === picture) return;
  [shown, picture] = [state, now];

  paint.clearRect(0, 0, board.width, board.height);
  paint.fillStyle = STRIP;
  paint.fillRect(0, 0, side, strip);
  face(state.wanted, 4, 4, strip - 8);
  text(state.over ? "Here they were" : "Find this guest", strip + 8, strip / 2, "left", 24);
  if (state.last !== null) text(state.last ? `+${state.last}` : "Too slow", side - 16, strip / 2, "right", 24);

  if (state.phase === "look") {
    // Only who's wanted, large, so the first look at the crowd is the same for everyone.
    text(`Round ${state.round}`, side / 2, strip + side * 0.12, "center", 32);
    face(state.wanted, side * 0.2, strip + side * 0.22, side * 0.6);
    return;
  }
  const size = side / state.columns;
  state.crowd.forEach((kind, cell) => {
    const [x, y] = [(cell % state.columns) * size, strip + Math.floor(cell / state.columns) * size];
    const behind = cell === flash ? MISS : state.over && kind === state.wanted ? FOUND : null;
    if (behind) {
      paint.fillStyle = behind;
      paint.fillRect(x + 1, y + 1, size - 2, size - 2);
    }
    face(kind, x, y, size);
  });
}

let game = null;
board.addEventListener("pointerdown", (event) => {
  // Only the main press is a click on a guest: not the button that opens a menu, nor a
  // second finger landing beside the first.
  if (event.button > 0 || event.isPrimary === false) return;
  if (!game || shown.over || shown.phase !== "search") return;
  // The stylesheet scales the canvas, so the pointer is placed by its share of the box
  // the canvas takes on the page, not by the canvas's own pixels.
  const box = board.getBoundingClientRect();
  const size = side / shown.columns;
  const column = Math.floor((((event.clientX - box.left) / box.width) * board.width) / size);
  const row = Math.floor((((event.clientY - box.top) / box.height) * board.height - strip) / size);
  // The strip and the edge aren't anyone.
  if (column >= 0 && column < shown.columns && row >= 0 && row < shown.columns) {
    game.move(String(row * shown.columns + column));
  }
});

// A page out of sight stops ticking, and the score is the ticks taken: so leaving a crowd
// that's showing gives the round up, as a move, which the server's replay sees too.
document.addEventListener("visibilitychange", () => {
  if (document.hidden && game && !shown.over && shown.phase === "search") game.move(logic.AWAY);
});

button.addEventListener("click", async () => {
  button.disabled = true;
  button.blur();
  result.textContent = "";
  // Here, in the click itself: a browser lets a page make sound only from one.
  sounds.start();
  try {
    game = await play(logic, who, draw);
    const answer = (await game.done).body;
    result.textContent = answer.error
      ? `That round didn't count: ${answer.error}.`
      : `${answer.score} points${answer.saved ? "" : ", not kept"}.`;
    if (answer.scores) showScores(table, note, answer, who);
  } catch (error) {
    result.textContent = error.message;
  } finally {
    game = null;
    button.disabled = false;
    button.textContent = "Play again";
  }
});

draw(logic.start(0));
scores(who).then((answer) => showScores(table, note, answer, who));
