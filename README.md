# Order Quest

Order Quest is a desktop application for playing and designing **poset positional games**:
combinatorial games played on partially ordered sets.

## What is a poset positional game?

In a classical [positional game](https://en.wikipedia.org/wiki/Positional_game), players alternate
claiming positions on a board until a winning set has been completely claimed or there are no
positions left to claim; the board itself imposes no constraints on which positions are available:
any unclaimed position can be played at any time. Tic-tac-toe is the canonical example of a positional
game, it is played in a flat 3x3 grid and a player wins by claiming three positions in a line,
but if neither player achieves this, the game ends in a draw.  

A **poset positional game** is the generalization of a positional game where the set of positions
may be constrained by a partial order relationship, so it turns into a [partially ordered set](https://en.wikipedia.org/wiki/Partially_ordered_set)
(poset). In a poset positional game, a position becomes available to claim only once every lesser
position in the poset has already been claimed. Probably the most familiar example of a poset
positional game is Connect Four, its board is a 7x6 grid, and contrasting tic-tac-toe, it has the
'gravity' constraint: a cell can not be claimed if another cell below it is empty.

Beyond ordering constraints, in both positional and poset positional games players have to play
around claiming winning sets. The winning condition for a player depends on the role they take:

- **Maker**: wins when they claim a winning set.
- **Breaker**: wins when they block their opponent in claiming a winning set.
- **Avoider**: wins when they successfully avoid claiming a winning set.
- **Enforcer**: wins when their opponent claims a winning set.

Combinations of player roles define game conventions (Strong Positional/Maker-Maker, Maker-Breaker,
Avoider-Enforcer).

For the formal treatment this project is based on, see
[Poset Positional Games](https://arxiv.org/pdf/2404.07700).

## Screenshots

![game screen](assets/connect_four.gif)

![editor screen](assets/editor-screenshot.png)

## Repository layout

This is a Cargo workspace with two crates:

- [`poset-game/`](./poset-game): the game engine. A UI-independent library implementing
  posets, pattern evaluators, game rules and state, and basic AI agents. See its
  [README](./poset-game/README.md) for details.
- [`order-quest-gui/`](./order-quest-gui): the desktop application, built with
  [egui](https://github.com/emilk/egui)/[eframe](https://github.com/emilk/egui). Provides
  board rendering, an editor for building custom posets and rulesets, and save/load. See
  its [README](./order-quest-gui/README.md) for details.

## Getting started

You will need Rust and Cargo installed.

Clone the repository and build the project:

```sh
git clone https://github.com/crisco-13/order-quest.git
cd order-quest
cargo run --release
```

## Features

- Two pattern evaluators, which are the way the engine detects when a winning set has been claimed:
  - **Explicit sets**: all the winning sets are defined explicitly.
  - **Fixed connection**: a set of designated terminal positions for each player is defined.
    A winning set is claimed when a player creates a path connecting all terminal positions
    (as in Hex).
- Four player roles (Maker, Breaker, Avoider, Enforcer) and their supported conventions.
- An in-app editor for building posets, defining winning conditions, and configuring
  rules from scratch.
- AI agents, including a Random agent and a Minimax agent with the following customizations:
	- search algorithm: Alpha-Beta, PVS, or MTD(f).
	- optional evaluation cache (transposition tables).
	- optional iterative deepening.
	- configurable weighted-feature heuristic (only for the explicit-sets evaluator).
- Save/load at three levels of granularity (poset, board, ruleset), with or without
  layout data.
- Automatic layout generation for posets loaded without saved layout data.

## Roadmap

- Agents:
  - ~~Add iterative deepening and transposition tables for minimax.~~
  - Implement other tree search algorithms:
    - MCTS
    - ~~PVS~~
    - ~~MTD(f)~~
  - Train agents with reinforcement learning techniques (tabular Q-learning, neural networks, etc).

- Core Engine:
  - Implement an "undo move" functionality.
  - Add reachability cache field to `Poset<T>` for O(1) queries.

- GUI:
  - Allow selecting a board from a poset and a compatible configuration of pattern evaluator in
    the game selector.
  - Add metadata editing within the editor.

## Contributing

Order Quest is a personal project, but contributions, bug reports, and suggestions are
welcome. Feel free to open an issue or pull request if you're interested.

## License

MIT
