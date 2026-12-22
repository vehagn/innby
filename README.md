# Innby

An RSVP site for a host's events that keeps as little about its guests as it can.

- **Guests need nothing but a link.** No account, no password, no e-mail address. They
  answer through a personal invitation link, or sign up by name through a link the host
  makes for a group, such as a club's chat. Once they're coming, they can add the event
  to their calendar, and hear by e-mail, if they gave an address, when its time or place
  changes.
- **Everyone sees who's coming**, each name shown as its guest chose: in full, as first
  name and initial, or not at all.
- **E-mail is optional**, for reminders and a guest's own link, with double opt-in.
- **Everything goes 30 days after each event.** No tracking, no third parties, and on the
  public site no cookies but those a guest asks for.
- **Languages as modules:** English, Bokmål, Nynorsk, and Simplified and Traditional
  Chinese, each a file that falls back to another for what it lacks, with the admin
  choosing which the site offers and each host which their event does. No JavaScript.
- **For the host:** an admin UI for events, invitations and group links in batches, QR
  codes, the headcount and reminders, a question of their own for guests, with a built-in login or single sign-on. An event
  and its group links go into a versioned TOML file, to keep, or to import as next
  year's.
- **Each event looks its own:** [a ready-made look](#the-looks), from *Elegant* to
  *Twilight Imperium*, with pictures in ASCII art, the title in one of 19 kinds of ASCII
  letters if you like, and [the host's own CSS](docs/styling.md) on top.
- **Minigames, if the host wants them:** any web page on an origin of its own can be one,
  with a high score table on each guest's page.

It's one Rust binary on Postgres, run as a few small workloads, with a Helm chart for
Kubernetes.

## The looks

A guest's page in each of them, dark or light as GitHub is for you. The pictures are made
of characters, and [move a little](docs/styling.md#the-pictures). A host can leave them out.

<table>
  <tr>
    <td width="33%" align="center">
      <picture>
        <source media="(prefers-color-scheme: dark)" srcset="docs/pictures/innby-dark.webp">
        <img src="docs/pictures/innby-light.webp" alt="An event in the Innby look, with ASCII art beside it: a door ajar with a party behind it, a paper plane, and a letterbox full of invitations">
      </picture>
      <br><em>Innby</em>
    </td>
    <td width="33%" align="center">
      <picture>
        <source media="(prefers-color-scheme: dark)" srcset="docs/pictures/party-dark.webp">
        <img src="docs/pictures/party-light.webp" alt="An event in the Party look, with ASCII art beside it: a jellyfish, a galaxy and balloons">
      </picture>
      <br><em>Party</em>
    </td>
    <td width="33%" align="center">
      <picture>
        <source media="(prefers-color-scheme: dark)" srcset="docs/pictures/housewarming-dark.webp">
        <img src="docs/pictures/housewarming-light.webp" alt="An event in the Housewarming look, with ASCII art beside it: a block of flats, and a lamp over moving boxes with a cat in one">
      </picture>
      <br><em>Housewarming</em>
    </td>
  </tr>
  <tr>
    <td width="33%" align="center">
      <picture>
        <source media="(prefers-color-scheme: dark)" srcset="docs/pictures/elegant-dark.webp">
        <img src="docs/pictures/elegant-light.webp" alt="An event in the Elegant look, with ASCII art beside it: a tower of champagne glasses, a chandelier and a candelabra">
      </picture>
      <br><em>Elegant</em>
    </td>
    <td width="33%" align="center">
      <picture>
        <source media="(prefers-color-scheme: dark)" srcset="docs/pictures/summer-dark.webp">
        <img src="docs/pictures/summer-light.webp" alt="An event in the Summer look, with ASCII art beside it: palms, the sun and a beach">
      </picture>
      <br><em>Summer</em>
    </td>
    <td width="33%" align="center">
      <picture>
        <source media="(prefers-color-scheme: dark)" srcset="docs/pictures/garden-dark.webp">
        <img src="docs/pictures/garden-light.webp" alt="An event in the Garden party look, with ASCII art beside it: sunflowers, paper lanterns, and cake and tea">
      </picture>
      <br><em>Garden party</em>
    </td>
  </tr>
  <tr>
    <td width="33%" align="center">
      <picture>
        <source media="(prefers-color-scheme: dark)" srcset="docs/pictures/christmas-dark.webp">
        <img src="docs/pictures/christmas-light.webp" alt="An event in the Christmas look, with ASCII art beside it: a tree with presents, baubles, and a fire with stockings">
      </picture>
      <br><em>Christmas</em>
    </td>
    <td width="33%" align="center">
      <picture>
        <source media="(prefers-color-scheme: dark)" srcset="docs/pictures/halloween-dark.webp">
        <img src="docs/pictures/halloween-light.webp" alt="An event in the Halloween look, with ASCII art beside it: a haunted house, the moon with a bat, and pumpkins">
      </picture>
      <br><em>Halloween</em>
    </td>
    <td width="33%" align="center">
      <picture>
        <source media="(prefers-color-scheme: dark)" srcset="docs/pictures/neon-dark.webp">
        <img src="docs/pictures/neon-light.webp" alt="An event in the Neon look, with ASCII art beside it: a stack of speakers, a mirror ball and a boombox">
      </picture>
      <br><em>Neon</em>
    </td>
  </tr>
  <tr>
    <td width="33%" align="center">
      <picture>
        <source media="(prefers-color-scheme: dark)" srcset="docs/pictures/board-games-dark.webp">
        <img src="docs/pictures/board-games-light.webp" alt="An event in the Board games look, with ASCII art beside it: a tower of games, dice in the air, and a game on the table">
      </picture>
      <br><em>Board games</em>
    </td>
    <td width="33%" align="center">
      <picture>
        <source media="(prefers-color-scheme: dark)" srcset="docs/pictures/dnd-dark.webp">
        <img src="docs/pictures/dnd-light.webp" alt="An event in the D&amp;D look, with ASCII art beside it: a dragon on a tower, a die of twenty sides rolled to 20, and a chest of treasure">
      </picture>
      <br><em>D&amp;D</em>
    </td>
    <td width="33%" align="center">
      <picture>
        <source media="(prefers-color-scheme: dark)" srcset="docs/pictures/twilight-imperium-dark.webp">
        <img src="docs/pictures/twilight-imperium-light.webp" alt="An event in the Twilight Imperium look, with ASCII art beside it: a galaxy of hexagons with Mecatol Rex at its heart, a fleet, and Mecatol Rex at dawn, under a sky of stars">
      </picture>
      <br><em>Twilight Imperium</em>
    </td>
  </tr>
</table>

On a phone, two of the pictures stand below the page, in all but *Party*:

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/pictures/phones-dark.webp">
  <img src="docs/pictures/phones-light.webp" alt="Events in the Housewarming, Garden party, Christmas and Halloween looks on a phone, each with its ASCII art below">
</picture>

## Try it

You need Docker (or Podman, with `ENGINE=podman`) and
[`just`](https://github.com/casey/just).

```bash
just up
```

That runs the published image with Postgres and a mail catcher. Then open:

- http://localhost:8081, the admin UI (user `admin`, password `innby`): create an event
  on the *New event* tab, then invitations on its *Invitation links* tab;
- an invitation's link, to answer as a guest;
- http://localhost:8025, to read the mail Innby sends.

`just down` stops it.

## Documentation

| Read | To |
|---|---|
| [How Innby works](docs/architecture.md) | understand it: guests, hosts, links, e-mail, data and privacy |
| [Working on Innby](docs/development.md) | develop: the dev container, commands, tests and releases |
| [Translating](docs/translating.md) | change texts or add a language |
| [The Helm chart](charts/innby/README.md) | run it on Kubernetes |
| [Single sign-on](docs/single-sign-on.md) | log hosts in through Authelia or another OpenID Connect provider |
| [Minigames](docs/games.md) | offer games with high scores, or write one |
| [Styling](docs/styling.md) | give an event a look, or CSS of your own |
| [Decisions](docs/decisions.md) | see why it's built this way, and how it got here |
| [Record of processing](docs/ropa.md) | the GDPR record, to fill in before going live |
| [AGENTS.md](AGENTS.md) | find your way in the code (written for coding agents, useful to people) |

[`deploy/`](deploy/README.md) is one homelab's installation, with Argo CD.

## Licence

MIT; see [LICENCE](LICENCE).
