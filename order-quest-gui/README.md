# order-quest-gui

`order-quest-gui` is the desktop application for [Order Quest](../README.md), built on top of
the [`poset-game`](../poset-game) engine using [egui](https://github.com/emilk/egui)/
[eframe](https://github.com/emilk/egui). It adds board rendering, an editor for building custom
posets and rulesets, save/load, and basic player-vs-AI configuration on top of the engine's
game logic.

The crate itself is named `order-quest`; the binary it produces is `order-quest`.

## Running

From the repository root:

```sh
cargo run --release -p order-quest
```

## Screens

The app moves between four screens:

- **Main Menu** — three entry points: **Quick Game** (resumes the last-played ruleset, or
  starts a default Connect Four game if none was saved yet), **New Game** (goes to the
  Selector), and **Editor**.
- **Game Selector** — choose how to configure a ruleset to start a new game. You can load a
  previously saved ruleset or choose a board and player roles; if the latter, you can either
  generate a board from a built-in generator, or load a previously saved board, and then
  configure the player roles.
- **Editor** — build a poset, its pattern evaluator, and its rules from scratch, or continue
  editing a loaded one. See [Editor](#editor) below.
- **Game** — the board itself. Before the first move, each player's controller (human or AI) is
  configured; see [Player controllers](#player-controllers) below. The top panel lets you
  restart with the same rules or reconfigure controllers without leaving the screen.

## Editor

The editor works at three levels, corresponding to how much of the ruleset is defined:

- **Poset** — place positions on the canvas and connect them with cover edges. The layout type
  (freeform, square grid, hexagonal grid) and node shape/size are configured here as well.
- **Pattern Evaluator** — choose between the two evaluators and configure them: define winning
  sets position-by-position for explicit sets, or add neighbor edges and assign terminal
  positions per player for fixed connection.
- **Rules** — assign each player's role.

Within any level, general-purpose tools are always available: **Delete** a position, **Move**
a position to a new location, or **Select** a set of positions.

## Player controllers

Each player is independently set to **Human** or an AI controller before a game starts:

- **Random** — plays uniformly among available positions.
- **Minimax** — available for the explicit-sets evaluator only. Search depth is configurable,
  along with a heuristic style (Attacker, Defender, Balanced, or a fully custom set of feature
  weights).

Controllers can be reconfigured at any point from the Game screen without restarting the game
in progress. Doing so reopens the controller-selection dialog immediately; if an AI was in the
middle of computing a move, that move is discarded rather than applied.

## Save and load

Content can be saved and loaded at three levels of granularity, matching the editor levels:

- **Poset** — just the positions and cover relations.
- **Board** — a poset plus its pattern evaluator configuration.
- **Rules** — a board plus both players' roles. This is the level saved automatically as the
  "last played" ruleset used by Quick Game.

Each level can be saved either on its own or bundled **with layout** (canvas positions, node
shape, grid spacing). Loading a file saved without layout data triggers automatic layout
generation, so the poset is still displayed in a reasonable position immediately.

Saved files are stored under the OS-appropriate data directory (via the
[`directories`](https://docs.rs/directories) crate), split into `posets/`, `boards/`, and
`rules/` subfolders, and serialized as [RON](https://docs.rs/ron).

## License

MIT
