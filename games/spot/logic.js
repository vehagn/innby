// Spot the guest's rules: one guest is wanted, and stands once in a crowd of the others;
// click them, and the sooner the better. A game is five rounds, each crowd bigger than
// the last, and its score is what the five were worth. Pure and seeded, so the browser
// plays with it and the server replays the same game to score it; see ../lib/replay.js,
// whose "round" is one whole game here.
import { random } from "../lib/random.js";

/** A tick is short, since the score is the time taken: a slower one would round it off. */
export const TICK_MS = 50;
/** Five rounds a game: enough for the crowd to grow from a handful to a hundred, and over within a few minutes. */
export const ROUNDS = 5;
/** Each round's crowd is a square this many guests a side, so there's more to search each time. */
export const SIZES = [4, 6, 8, 9, 10];
/** How many guests there are to tell apart; the page draws each. Few, so the crowd is all near misses. */
export const FACES = 4;
/** The pause before each crowd, 1.5 s: time to see who's wanted before the clock starts. */
export const LOOK_TICKS = 30;
/** A round nobody solves ends after 30 s, so a game ends whatever the player does. */
export const SEARCH_TICKS = 600;
/** What a find is worth the moment the crowd appears. */
export const REWARD = 1000;
/** It falls by this a tick, 40 points a second: the faster, the higher. */
export const TICK_COST = 2;
/** A wrong guest costs this, so clicking them all in turn doesn't beat looking. */
export const WRONG_COST = 100;
/** A find is never worth less than this, so a late one still beats giving up. */
export const LEAST_REWARD = 50;
/** A click on a guest in the crowd is named by their place: row * columns + column. */
const PLACES = Array.from({ length: Math.max(...SIZES) ** 2 }, (_, cell) => String(cell));
/**
 * The page was put out of sight with a crowd showing. It's a move, and forfeits the round,
 * since the clock is ticks and ticks stop with the page: without it a crowd could be
 * searched at leisure in a screenshot, and the find sent as if it took no time.
 */
export const AWAY = "away";
/** A move is a click on a place, or going away; the places first, so a place's move is its number. */
export const MOVES = [...PLACES, AWAY];

export function start(seed) {
  const state = {
    rand: random(seed),
    tick: 0,
    score: 0,
    over: false,
    round: 0,
    // "look", with only the wanted guest to see, then "search", with the crowd.
    phase: "look",
    wanted: 0,
    columns: SIZES[0],
    // Each place's guest, a row after another; empty until the search starts.
    crowd: [],
    // Ticks in this phase.
    since: 0,
    wrong: 0,
    // The last wrong click of this round, `{ cell, tick }`, for the page to show.
    missed: null,
    // What a find is worth right now, and what the round before was worth.
    reward: REWARD,
    last: null,
  };
  look(state);
  return state;
}

export function step(state, moves) {
  if (state.over) return;
  state.tick += 1;
  if (state.phase === "look") {
    // Nothing to click yet: a click here would be a guess at where the guest will be.
    // Nor is there anything to gain by looking away, so that costs nothing here.
    state.since += 1;
    if (state.since >= LOOK_TICKS) search(state);
    return;
  }
  for (const move of moves) {
    if (move === AWAY) return end(state, 0);
    const cell = PLACES.indexOf(move);
    if (cell < 0 || cell >= state.crowd.length) continue;
    // The find ends the round, so whatever was clicked after it this tick isn't a miss.
    if (state.crowd[cell] === state.wanted) return end(state, worth(state));
    state.wrong += 1;
    state.missed = { cell, tick: state.tick };
  }
  state.since += 1;
  if (state.since >= SEARCH_TICKS) return end(state, 0);
  state.reward = worth(state);
}

function worth(state) {
  return Math.max(LEAST_REWARD, REWARD - TICK_COST * state.since - WRONG_COST * state.wrong);
}

/** The next round's pause: who's wanted, and nothing else yet. */
function look(state) {
  state.round += 1;
  state.phase = "look";
  state.since = 0;
  state.wanted = state.rand.below(FACES);
  state.columns = SIZES[state.round - 1];
  state.crowd = [];
  state.wrong = 0;
  state.missed = null;
  state.reward = REWARD;
}

/** The crowd: anyone but the wanted guest in every place, then the wanted guest in one. */
function search(state) {
  const other = () => (state.wanted + 1 + state.rand.below(FACES - 1)) % FACES;
  state.crowd = Array.from({ length: state.columns ** 2 }, other);
  state.crowd[state.rand.below(state.crowd.length)] = state.wanted;
  state.phase = "search";
  state.since = 0;
}

/** The round is worth this; the last one ends the game, its crowd left for the page to show. */
function end(state, reward) {
  state.last = reward;
  state.score += reward;
  if (state.round < ROUNDS) return look(state);
  state.over = true;
  state.reward = 0;
}
