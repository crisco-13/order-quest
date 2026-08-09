# poset-game

`poset-game` is the engine behind [Order Quest](../README.md): a UI-independent library for
defining and playing poset positional games. It has no rendering or windowing dependencies and
can be used on its own to build agents, run simulations, or embed the rules in another interface.

## Core concepts

### `Poset<T>`

The board is a [`Poset<T>`], stored as the [transitive reduction](https://en.wikipedia.org/wiki/Transitive_reduction)
of its cover graph: an edge from `a` to `b` means `b` covers `a` (`b` is immediately above `a`,
with nothing in between). `T` is the element type; within the engine this is always
[`Position`], a thin wrapper around `usize`.

A poset can be built incrementally (`add_element`, `add_cover_checked`/`add_cover_unchecked`,
`remove_element`), or constructed directly from a full set of cover relations
(`from_covers`/`from_covers_unchecked`) or from a flat set of elements with no relations
(`from_elements`). `add_cover_checked` validates that the result stays acyclic and transitively
reduced; the unchecked variants skip validation for performance and expect the caller to uphold
those invariants.

### `PatternEvaluator`

A [`PatternEvaluator`] determines how winning patterns are detected on the board. It is
generic over a `State` type (the mutable bookkeeping it needs as the game progresses) and a
`Config` type (how it's constructed). Two evaluators are implemented:

- **[`ExplicitSets`]**: winning sets are enumerated up front and stored as `HashSet<Position>`s for
  cheap lookups. A set is claimed once one player has claimed every position in it.
- **[`FixedConnection`]**: each player is assigned a set of terminal positions and the board is
  provided with a topology, via an undirected graph, so that paths connecting those terminal nodes
  can be tracked through a union find. A player claims a winning set by connecting all their terminal
  positions through positions they've claimed. This is how Hex is implemented: the two players'
  terminal nodes are the opposite pairs of board edges.

### `Game<P>`

[`Game<P>`] bundles the immutable [`GameRules<P>`] (the poset, evaluator, game convention, and
players) with the mutable [`GameState<P::State>`] (claimed positions, available positions, whose
turn it is, and the evaluator's own state). `GameRules` is stored behind an `Arc`, so cloning a
`Game` for a snapshot (`Game::snapshot`) is cheap on the rules and a full clone only of the state,
this is what makes tree search over `Game<P>` viable.

### Roles and conventions

Each [`Player`] has a [`PlayerRole`]:

- **Maker** wins by claiming a winning set.
- **Breaker** wins by preventing the opponent from claiming a winning set.
- **Avoider** wins by avoiding claiming a winning set themselves.
- **Enforcer** wins by forcing the opponent to claim a winning set.

Not every pairing of roles is meaningful; [`GameConvention`] enumerates the ones that are:
Strong Positional (Maker vs. Maker), Maker-Breaker, and Avoider-Enforcer.

## Example

```rust
use poset_game::{
    game::{Game, Move, board::poset::Poset, rules::PlayerRole},
    pattern::explicit_sets::WinningSet,
};
use std::collections::HashSet;

// A 3x3 flat poset (no ordering constraints), i.e. tic-tac-toe.
let poset = Poset::from_elements((0..9).map(Into::into));

let winning_sets = [
    [0, 1, 2], [3, 4, 5], [6, 7, 8], // rows
    [0, 3, 6], [1, 4, 7], [2, 5, 8], // columns
    [0, 4, 8], [2, 4, 6],           // diagonals
]
.into_iter()
.map(|line| {
    WinningSet::try_from(line.into_iter().map(Into::into).collect::<HashSet<_>>()).unwrap()
})
.collect();

let mut game = Game::new(winning_sets, poset, PlayerRole::Maker, PlayerRole::Maker)?;

let player = game.current_player().unwrap();
let result = game.apply_move(Move::new(player, 4.into()))?;
assert!(result.is_none()); // game continues
```

The [`examples`] module provides ready-made constructors for common games:

```rust
use poset_game::examples::{mnk, hex};

let connect_four = mnk::m_n_k_strong(7, 6, 4, true); // gravity encoded as covers
let tic_tac_toe = mnk::m_n_k_strong(3, 3, 3, false);
let hex_11 = hex::hex(11);
```

## Agents

The [`agents`] module provides a small `Agent<P>` trait for anything that can select a move
given a `&Game<P>`. Implementations so far:

- [`RandomAgent`]: selects uniformly among available positions.
- [`PlainMinimax<H>`]: a depth-limited naive minimax agent. It depends on an [`Heuristic<P>`] for leaf evaluation.
- [`MinimaxAgent<H>`]: a minimax agent equipped with a search algorithm (currently Alpha-Beta, PVS, and MTD(f) are available), can be created with an evaluation cache (transposition tables based on Zobrist hashing), and optionally performs iterative-deepening. It depends on an  [`Heuristic<P>`] for leaf valuation and move ordering.
   
A weighted-feature heuristic is provided for `ExplicitSets` (`ExplicitSetsWeightedFeatures`).

## Status

This crate is functional but not yet published; the public API may still change. See the
[root README](../README.md#roadmap) for planned work (additional search algorithms,
`undo_move`, a reachability cache on `Poset<T>`).

## License

MIT
