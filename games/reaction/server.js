// Reaction's rounds, on the server: it says when the box turns green, and times the click
// itself, so there's no time for the page to make up. See docs/games.md.

/** How long the box stays red, in milliseconds. */
const WAIT = [1500, 4000];
/** How long a click may take before the round is given up on. */
const LONGEST_MS = 10_000;
/** Nobody reacts to what they see faster than this: whoever does was guessing, or isn't one. */
const SHORTEST_MS = 100;
/** The most of the time that's put down to the connection. */
const LONGEST_TRIP_MS = 250;

/** Plays a round, and resolves to the milliseconds the click took, or to nothing. */
export async function play(connection, wait = WAIT[0] + Math.random() * (WAIT[1] - WAIT[0])) {
  // The way there and back isn't the player's doing, so it's taken off: the shortest of a
  // few, since whatever else held one up isn't the connection.
  let trip = LONGEST_TRIP_MS;
  const measure = async () => { trip = Math.min(trip, await connection.ping()); };
  measure().then(measure).then(measure);

  let green = null;
  const clicked = new Promise((resolve) => {
    connection.once("message", () => resolve(performance.now()));
    connection.once("close", () => resolve(null));
    setTimeout(resolve, wait + LONGEST_MS, null).unref();
  });
  const timer = setTimeout(() => {
    green = performance.now();
    connection.send('{"go":true}');
  }, wait);
  const at = await clicked;
  clearTimeout(timer);
  // Too soon, too late, or gone.
  if (at === null || green === null) return undefined;
  const took = Math.round(at - green - trip);
  return took < SHORTEST_MS ? undefined : took;
}
