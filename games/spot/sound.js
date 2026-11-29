// Spot the guest's music and sounds: a tune of our own while a crowd is searched, and a
// sound for a wrong guest, a find, a round lost and the game's end. All of it is made
// here with the browser's Web Audio, so there are no sound files, nothing is loaded from
// anywhere, and the rules know nothing of it: the page tells it each state it draws, and
// it plays what changed.

/** Where the choice to mute is kept, on this device alone. */
const KEPT = "spot-muted";
/** How far ahead of the clock the tune is written, in seconds: past a late tick, and
    short enough that it stops with the round. */
const AHEAD = 0.2;
/** The tune's notes, in semitones from A4, an eighth each; null is a rest. */
const TUNE = [0, null, 7, 4, 9, 7, 4, null, 2, null, 9, 5, 7, 4, 2, -3];
/** Its bass, one to every four of the tune's notes. */
const BASS = [-24, -17, -22, -20];
/** An eighth in each round, in seconds: the tune hurries as the crowds grow. */
const EIGHTHS = [0.19, 0.175, 0.16, 0.147, 0.135];

function muted() {
  try {
    return localStorage.getItem(KEPT) === "1";
  } catch {
    // A browser that keeps nothing: the choice lasts as long as the page.
    return false;
  }
}

function keep(off) {
  try {
    localStorage.setItem(KEPT, off ? "1" : "0");
  } catch {
    // As above.
  }
}

/**
 * The game's sound, with `button` to turn it off and on. Returns `{ start, hear }`:
 * `start()` goes in the click that starts a game, since a browser lets a page make
 * sound only once it's been clicked; `hear(state)` goes wherever a state is drawn.
 */
export function sound(button) {
  let off = muted();
  let audio = null;
  let out = null;
  // What was last heard of the game being played: which game, how many of its rounds
  // were over, its last wrong click, and where the tune had got to.
  let heard = null;

  const label = () => {
    button.textContent = off ? "Sound: off" : "Sound: on";
    button.ariaPressed = String(!off);
  };
  label();
  button.addEventListener("click", () => {
    off = !off;
    keep(off);
    label();
    if (out) out.gain.value = off ? 0 : 1;
  });

  /** One note: a pitch in semitones from A4, fading out so notes don't click. */
  function note(at, pitch, length, { wave = "square", loud = 0.08 } = {}) {
    const voice = audio.createOscillator();
    const fade = audio.createGain();
    voice.type = wave;
    voice.frequency.setValueAtTime(440 * 2 ** (pitch / 12), at);
    fade.gain.setValueAtTime(loud, at);
    fade.gain.exponentialRampToValueAtTime(0.001, at + length);
    voice.connect(fade).connect(out);
    voice.start(at);
    voice.stop(at + length);
  }

  /** Several notes, one after another. */
  function run(pitches, each, options) {
    pitches.forEach((pitch, i) => note(audio.currentTime + i * each, pitch, each * 1.5, options));
  }

  /** Writes the tune as far as AHEAD, from where it had got to. */
  function tune(round) {
    const eighth = EIGHTHS[round - 1] ?? EIGHTHS.at(-1);
    // A page that was out of sight doesn't play what it missed in a rush.
    if (heard.next < audio.currentTime) heard.next = audio.currentTime;
    while (heard.next < audio.currentTime + AHEAD) {
      const pitch = TUNE[heard.beat % TUNE.length];
      if (pitch !== null) note(heard.next, pitch, eighth * 0.9);
      if (heard.beat % 4 === 0) {
        note(heard.next, BASS[(heard.beat / 4) % BASS.length], eighth * 3.5, { wave: "triangle", loud: 0.16 });
      }
      heard.beat += 1;
      heard.next += eighth;
    }
  }

  return {
    start() {
      const Audio = globalThis.AudioContext ?? globalThis.webkitAudioContext;
      // No sound to be had, as in a test: the game plays in silence.
      if (!Audio) return;
      if (!audio) {
        audio = new Audio();
        out = audio.createGain();
        out.gain.value = off ? 0 : 1;
        out.connect(audio.destination);
      }
      audio.resume?.();
    },

    hear(state) {
      if (!audio) return;
      if (heard?.state !== state) heard = { state, done: 0, missed: null, beat: 0, next: 0 };
      // A wrong guest: a low buzz.
      if (state.missed && state.missed !== heard.missed) {
        note(audio.currentTime, -19, 0.18, { wave: "sawtooth", loud: 0.12 });
      }
      heard.missed = state.missed;
      const done = state.over ? state.round : state.round - 1;
      if (done > heard.done) {
        heard.done = done;
        // The tune starts again with the next crowd.
        heard.beat = 0;
        if (state.over) {
          // The game's end: a flourish for a last find, a slower way down without one.
          if (state.last) run([3, 7, 10, 15, 10, 15, 19], 0.11);
          else run([3, 0, -4, -9], 0.22, { wave: "triangle", loud: 0.16 });
        } else if (state.last) {
          run([7, 12, 16], 0.07);
        } else {
          run([-2, -9], 0.2, { wave: "triangle", loud: 0.16 });
        }
      }
      if (!state.over && state.phase === "search") tune(state.round);
    },
  };
}
