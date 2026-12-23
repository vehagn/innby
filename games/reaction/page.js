// Reaction's page: paints the box as the server says, and tells it of the click.
import { connect, guest, scores, showScores, wayBack } from "../lib/client.js";

const [box, result, note, table] = ["box", "result", "note", "scores"].map((id) => document.getElementById(id));
const who = guest();
wayBack(document.getElementById("back"));

/** The round being played, and whether the box has turned green in it. */
let round = null;
let green = false;

function paint(kind, message) {
  box.className = kind;
  box.textContent = message;
}

/** What the server says: that it's time, or how the round went. */
function hear(said) {
  if (said.go) {
    green = true;
    paint("go", "Click!");
    return;
  }
  round = null;
  if (said.score === undefined) {
    paint("", said.error === "lost" ? "The connection was lost. Click to try again" : "That didn't count. Click to try again");
    return;
  }
  paint("", "Click to play again");
  result.textContent = `${said.score} ms`;
  if (said.scores) showScores(table, note, said, who);
  else if (who.token) note.textContent = "Your score couldn't be saved.";
}

box.addEventListener("click", () => {
  if (!round) {
    green = false;
    result.textContent = "";
    paint("wait", "Wait for green…");
    const mine = connect(who, (said) => { if (round === mine) hear(said); });
    round = mine;
  } else if (green) {
    round.send("click");
  } else {
    round.close();
    round = null;
    paint("", "Too soon! Click to try again");
  }
});

scores(who).then((answer) => showScores(table, note, answer, who));
