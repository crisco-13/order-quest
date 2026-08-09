use crate::{
    agents::{
        Agent, Heuristic,
        tables::{Bound, EvaluationCache, TTEntry},
    },
    game::{Game, GameResult, Move, board::Position, rules::Player},
    pattern::PatternEvaluator,
};

pub struct PlainMinimax<H> {
    max_depth: usize,
    heuristic: H,
}

impl<P, H> Agent<P> for PlainMinimax<H>
where
    P: PatternEvaluator + Clone,
    P::State: Clone,
    H: Heuristic<P>,
{
    fn select_move(&mut self, game: &Game<P>) -> Position {
        let current_player = game.current_player().unwrap();
        let mut best_score = i32::MIN;
        let mut best_move = None;

        for &pos in game.available_positions() {
            let mut simulated_game = game.clone();
            simulated_game
                .apply_move(Move::new(current_player, pos))
                .expect("game should have available moves");

            let score = self.minimax(
                &simulated_game,
                self.max_depth.saturating_sub(1),
                false,
                current_player,
            );

            if score > best_score {
                best_score = score;
                best_move = Some(pos);
            }
        }

        best_move.expect("Game should have available moves")
    }
}

impl<H> PlainMinimax<H> {
    pub fn new(max_depth: usize, heuristic: H) -> Self {
        Self {
            max_depth,
            heuristic,
        }
    }

    fn minimax<P>(
        &self,
        game: &Game<P>,
        depth: usize,
        is_maximizing: bool,
        maximizing_player: Player,
    ) -> i32
    where
        P: PatternEvaluator + Clone,
        P::State: Clone,
        H: Heuristic<P>,
    {
        if let Some(result) = game.result() {
            return self.evaluate_terminal(result, maximizing_player, depth);
        }

        if depth == 0 {
            return self.heuristic.evaluate(game, maximizing_player);
        }

        if is_maximizing {
            let mut max_eval = i32::MIN;
            for &pos in game.available_positions() {
                let current_player = game.current_player().unwrap();
                let mut simulated_game = game.clone();
                simulated_game
                    .apply_move(Move::new(current_player, pos))
                    .expect("game should have available moves");

                let eval = self.minimax(&simulated_game, depth - 1, false, maximizing_player);
                max_eval = max_eval.max(eval);
            }
            max_eval
        } else {
            let mut min_eval = i32::MAX;
            for &pos in game.available_positions() {
                let current_player = game.current_player().unwrap();
                let mut simulated_game = game.clone();
                simulated_game
                    .apply_move(Move::new(current_player, pos))
                    .expect("game should have available moves");

                let eval = self.minimax(&simulated_game, depth - 1, true, maximizing_player);
                min_eval = min_eval.min(eval);
            }
            min_eval
        }
    }

    fn evaluate_terminal(
        &self,
        result: GameResult,
        maximizing_player: Player,
        remaining_depth: usize,
    ) -> i32 {
        match result {
            GameResult::Victory(player) => {
                if player == maximizing_player {
                    (i32::MAX - 1000).saturating_add(remaining_depth as i32)
                } else {
                    (i32::MIN + 1000).saturating_sub(remaining_depth as i32)
                }
            }
            GameResult::Draw => 0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SearchAlgorithm {
    AlphaBeta,
    Pvs,
    Mtdf,
}

pub struct MinimaxAgent<H> {
    ctx: SearchContext<H>,
    max_depth: usize,
    eval_cache: Option<EvaluationCache>,
    iterative_deepening: bool,
    algorithm: SearchAlgorithm,
}

impl<H> MinimaxAgent<H> {
    pub fn new(
        max_depth: usize,
        heuristic: H,
        cache: bool,
        iterative_deepening: bool,
        algorithm: SearchAlgorithm,
    ) -> Self {
        Self {
            ctx: SearchContext { heuristic },
            max_depth,
            eval_cache: if cache {
                Some(EvaluationCache::new())
            } else {
                None
            },
            iterative_deepening,
            algorithm,
        }
    }
}

impl<P, H> Agent<P> for MinimaxAgent<H>
where
    P: PatternEvaluator + Clone,
    P::State: Clone,
    H: Heuristic<P>,
{
    fn select_move(&mut self, game: &Game<P>) -> Position {
        self.ctx.select_move(
            game,
            self.max_depth,
            self.iterative_deepening,
            self.eval_cache.as_mut(),
            self.algorithm,
        )
    }
}

struct SearchContext<H> {
    heuristic: H,
}

impl<H> SearchContext<H> {
    fn select_move<P>(
        &self,
        game: &Game<P>,
        max_depth: usize,
        iterative_deepening: bool,
        mut eval_cache: Option<&mut EvaluationCache>,
        algorithm: SearchAlgorithm,
    ) -> Position
    where
        P: PatternEvaluator + Clone,
        P::State: Clone,
        H: Heuristic<P>,
    {
        if let Some(cache) = eval_cache.as_deref_mut() {
            cache.set_board_state(game.claimed_positions());
        }

        let current_player = game.current_player().unwrap();
        let mut best_move = None;

        let starting_depth = if iterative_deepening {
            1
        } else {
            max_depth.max(1)
        };

        for depth in starting_depth..=max_depth {
            let mut frame = SearchFrame {
                depth,
                alpha: i32::MIN,
                beta: i32::MAX,
                is_maximizing: true,
            };

            let mut depth_best_move = None;

            if algorithm == SearchAlgorithm::Mtdf {
                let mut depth_best_score = if let Some(cache) = &eval_cache
                    && let Some(entry) = cache.get_entry()
                {
                    entry.score()
                } else {
                    0
                };

                while frame.alpha < frame.beta {
                    let beta = depth_best_score.max(frame.alpha + 1);
                    let null_frame = SearchFrame {
                        depth,
                        alpha: beta - 1,
                        beta: beta,
                        is_maximizing: true,
                    };
                    let (score, returned_move) = self.search(
                        game,
                        null_frame,
                        current_player,
                        eval_cache.as_deref_mut(),
                        algorithm,
                    );

                    depth_best_score = score;

                    if depth_best_score < beta {
                        frame.beta = depth_best_score;
                    } else {
                        frame.alpha = depth_best_score;
                        depth_best_move = returned_move;
                    }

                    if depth_best_move.is_none() {
                        depth_best_move = returned_move;
                    }
                }
            } else {
                depth_best_move = self
                    .search(
                        game,
                        frame,
                        current_player,
                        eval_cache.as_deref_mut(),
                        algorithm,
                    )
                    .1;
            }

            if let Some(m) = depth_best_move {
                best_move = Some(m);
            }
        }

        best_move.expect("Game should have available moves")
    }

    fn search<P>(
        &self,
        game: &Game<P>,
        mut frame: SearchFrame,
        maximizing_player: Player,
        mut eval_cache: Option<&mut EvaluationCache>,
        algorithm: SearchAlgorithm,
    ) -> (i32, Option<Position>)
    where
        P: PatternEvaluator + Clone,
        P::State: Clone,
        H: Heuristic<P>,
    {
        if let Some(result) = game.result() {
            return (
                self.evaluate_terminal(result, maximizing_player, frame.depth),
                None,
            );
        }

        if frame.depth == 0 {
            return (
                self.heuristic_evaluation(
                    game,
                    frame,
                    maximizing_player,
                    eval_cache.as_deref_mut(),
                ),
                None,
            );
        }

        let current_player = game.current_player().unwrap();

        let original_frame = frame;
        let mut best_score = if frame.is_maximizing {
            i32::MIN
        } else {
            i32::MAX
        };
        let mut best_move = None;

        let positions = self.ordered_available_positions(game, eval_cache.as_deref());

        for (i, &pos) in positions.iter().enumerate() {
            let simulated_game =
                Self::prepare_child(game, pos, current_player, eval_cache.as_deref_mut());

            let score = if algorithm == SearchAlgorithm::Pvs && i > 0 {
                let null_frame = SearchFrame {
                    depth: frame.depth,
                    alpha: if frame.is_maximizing {
                        frame.alpha
                    } else {
                        frame.beta - 1
                    },
                    beta: if frame.is_maximizing {
                        frame.alpha + 1
                    } else {
                        frame.beta
                    },
                    is_maximizing: frame.is_maximizing,
                };

                let mut s = self.probe_or_recurse(
                    &simulated_game,
                    null_frame,
                    maximizing_player,
                    eval_cache.as_deref_mut(),
                    algorithm,
                );

                if frame.alpha < s && s < frame.beta {
                    s = self.probe_or_recurse(
                        &simulated_game,
                        frame,
                        maximizing_player,
                        eval_cache.as_deref_mut(),
                        algorithm,
                    );
                }
                s
            } else {
                self.probe_or_recurse(
                    &simulated_game,
                    frame,
                    maximizing_player,
                    eval_cache.as_deref_mut(),
                    algorithm,
                )
            };

            Self::unprepare_child(pos, current_player, eval_cache.as_deref_mut());

            if frame.is_maximizing {
                if score > best_score || best_move.is_none() {
                    best_score = score;
                    best_move = Some(pos);
                }
                frame.alpha = frame.alpha.max(best_score);
                if best_score >= frame.beta {
                    break;
                }
            } else {
                if score < best_score || best_move.is_none() {
                    best_score = score;
                    best_move = Some(pos);
                }
                frame.beta = frame.beta.min(best_score);
                if best_score <= frame.alpha {
                    break;
                }
            }
        }

        Self::store_cache(best_score, best_move, original_frame, eval_cache);

        (best_score, best_move)
    }

    fn probe_or_recurse<P>(
        &self,
        simulated: &Game<P>,
        frame: SearchFrame,
        maximizing_player: Player,
        mut eval_cache: Option<&mut EvaluationCache>,
        algorithm: SearchAlgorithm,
    ) -> i32
    where
        P: PatternEvaluator + Clone,
        P::State: Clone,
        H: Heuristic<P>,
    {
        let mut child_frame = frame;
        child_frame.depth -= 1;
        child_frame.is_maximizing = !child_frame.is_maximizing;

        let mut cached_score = None;

        if let Some(cache) = eval_cache.as_deref_mut()
            && let Some(entry) = cache.get_entry()
            && entry.depth() >= child_frame.depth
        {
            match entry.bound() {
                Bound::Exact => cached_score = Some(entry.score()),
                Bound::Lower => {
                    if entry.score() >= child_frame.beta {
                        cached_score = Some(entry.score())
                    } else {
                        child_frame.alpha = child_frame.alpha.max(entry.score())
                    }
                }
                Bound::Upper => {
                    if entry.score() <= child_frame.alpha {
                        cached_score = Some(entry.score())
                    } else {
                        child_frame.beta = child_frame.beta.min(entry.score())
                    }
                }
            }
        }

        match cached_score {
            Some(score) => score,
            None => {
                self.search(
                    simulated,
                    child_frame,
                    maximizing_player,
                    eval_cache.as_deref_mut(),
                    algorithm,
                )
                .0
            }
        }
    }

    fn store_cache(
        eval: i32,
        best_move: Option<Position>,
        original_frame: SearchFrame,
        mut eval_cache: Option<&mut EvaluationCache>,
    ) {
        if let Some(cache) = eval_cache.as_deref_mut() {
            let existing = cache.get_entry();
            if existing.map_or(true, |e| original_frame.depth >= e.depth()) {
                let bound = if eval <= original_frame.alpha {
                    Bound::Upper
                } else if eval >= original_frame.beta {
                    Bound::Lower
                } else {
                    Bound::Exact
                };
                cache.record(TTEntry::new(original_frame.depth, eval, bound, best_move));
            }
        };
    }

    fn evaluate_terminal(
        &self,
        result: GameResult,
        maximizing_player: Player,
        remaining_depth: usize,
    ) -> i32 {
        match result {
            GameResult::Victory(player) => {
                if player == maximizing_player {
                    (i32::MAX - 1000).saturating_add(remaining_depth as i32)
                } else {
                    (i32::MIN + 1000).saturating_sub(remaining_depth as i32)
                }
            }
            GameResult::Draw => 0,
        }
    }

    fn heuristic_evaluation<P>(
        &self,
        game: &Game<P>,
        frame: SearchFrame,
        maximizing_player: Player,
        mut eval_cache: Option<&mut EvaluationCache>,
    ) -> i32
    where
        P: PatternEvaluator + Clone,
        P::State: Clone,
        H: Heuristic<P>,
    {
        if let Some(cache) = eval_cache.as_deref()
            && let Some(entry) = cache.get_entry()
            && (matches!(entry.bound(), Bound::Exact)
                || matches!(entry.bound(), Bound::Lower) && entry.score() >= frame.beta
                || matches!(entry.bound(), Bound::Upper) && entry.score() <= frame.alpha)
        {
            return entry.score();
        }

        let eval = self.heuristic.evaluate(game, maximizing_player);
        if let Some(cache) = eval_cache.as_deref_mut() {
            cache.record(TTEntry::new(0, eval, Bound::Exact, None));
        }

        eval
    }

    fn ordered_available_positions<P>(
        &self,
        game: &Game<P>,
        eval_cache: Option<&EvaluationCache>,
    ) -> Vec<Position>
    where
        P: PatternEvaluator + Clone,
        P::State: Clone,
        H: Heuristic<P>,
    {
        let mut positions: Vec<_> = game.available_positions().iter().copied().collect();
        if positions.is_empty() {
            return positions;
        }
        positions.sort_unstable_by_key(|pos| {
            -self.heuristic.score_move_for_ordering(
                game,
                pos,
                &game
                    .current_player()
                    .expect("there should be a current player if there are available positions"),
            )
        });

        if let Some(cache) = eval_cache.as_deref()
            && let Some(entry) = cache.get_entry()
            && let Some(pos) = entry.best_move()
        {
            let pos_index = positions
                .iter()
                .position(|p| *p == pos)
                .expect("best move should be an available position");
            positions.swap(0, pos_index);
        }
        positions
    }

    fn prepare_child<P>(
        game: &Game<P>,
        pos: Position,
        current_player: Player,
        mut eval_cache: Option<&mut EvaluationCache>,
    ) -> Game<P>
    where
        P: PatternEvaluator + Clone,
        P::State: Clone,
    {
        let mut simulated_game = game.snapshot();
        simulated_game
            .apply_move(Move::new(current_player, pos))
            .expect("game should have available moves");

        if let Some(cache) = eval_cache.as_deref_mut() {
            cache.apply_move(current_player.id(), pos);
        }

        simulated_game
    }

    fn unprepare_child(
        pos: Position,
        current_player: Player,
        mut eval_cache: Option<&mut EvaluationCache>,
    ) {
        if let Some(cache) = eval_cache.as_deref_mut() {
            cache.undo_move(current_player.id(), pos);
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct SearchFrame {
    depth: usize,
    alpha: i32,
    beta: i32,
    is_maximizing: bool,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        agents::{agents_match, heuristics::ZeroHeuristic},
        examples::mnk,
        game::{board::poset::Poset, rules::PlayerRole},
        pattern::explicit_sets::{ExplicitSets, WinningSet},
    };
    use std::collections::HashSet;

    // ---- direct access to the recursive search fns ----
    // These bypass `select_move`'s iterative-deepening / move-selection
    // wrapper and call the recursive search directly, so we get the raw
    // backed-up i32 score instead of just the chosen Position.

    fn run_minimax<P, H>(
        game: &Game<P>,
        depth: usize,
        is_maximizing: bool,
        maximizing_player: Player,
        heuristic: H,
    ) -> i32
    where
        P: PatternEvaluator + Clone,
        P::State: Clone,
        H: Heuristic<P>,
    {
        // max_depth is unused by `.minimax()` directly, only by
        // `select_move()`, so the 0 here is a throwaway.
        PlainMinimax::new(0, heuristic).minimax(game, depth, is_maximizing, maximizing_player)
    }

    fn run_alphabeta<P, H>(
        game: &Game<P>,
        depth: usize,
        is_maximizing: bool,
        maximizing_player: Player,
        heuristic: H,
    ) -> i32
    where
        P: PatternEvaluator + Clone,
        P::State: Clone,
        H: Heuristic<P>,
    {
        let ctx = SearchContext { heuristic };
        let frame = SearchFrame {
            depth,
            alpha: i32::MIN,
            beta: i32::MAX,
            is_maximizing,
        };
        ctx.search(
            game,
            frame,
            maximizing_player,
            None,
            SearchAlgorithm::AlphaBeta,
        )
        .0
    }

    fn run_pvs<P, H>(
        game: &Game<P>,
        depth: usize,
        is_maximizing: bool,
        maximizing_player: Player,
        heuristic: H,
    ) -> i32
    where
        P: PatternEvaluator + Clone,
        P::State: Clone,
        H: Heuristic<P>,
    {
        let ctx = SearchContext { heuristic };
        let frame = SearchFrame {
            depth,
            alpha: i32::MIN,
            beta: i32::MAX,
            is_maximizing,
        };
        ctx.search(game, frame, maximizing_player, None, SearchAlgorithm::Pvs)
            .0
    }

    fn run_mtdf<P, H>(
        game: &Game<P>,
        depth: usize,
        is_maximizing: bool,
        maximizing_player: Player,
        heuristic: H,
    ) -> i32
    where
        P: PatternEvaluator + Clone,
        P::State: Clone,
        H: Heuristic<P>,
    {
        let ctx = SearchContext { heuristic };
        let mut frame = SearchFrame {
            depth,
            alpha: i32::MIN,
            beta: i32::MAX,
            is_maximizing,
        };
        let mut depth_best_score = 0;

        while frame.alpha < frame.beta {
            let beta = depth_best_score.max(frame.alpha + 1);
            let null_frame = SearchFrame {
                depth,
                alpha: beta - 1,
                beta,
                is_maximizing,
            };
            let (score, _) = ctx.search(
                game,
                null_frame,
                maximizing_player,
                None,
                SearchAlgorithm::Mtdf,
            );

            depth_best_score = score;

            if depth_best_score < beta {
                frame.beta = depth_best_score;
            } else {
                frame.alpha = depth_best_score;
            }
        }

        depth_best_score
    }

    fn run_alphabeta_cached<P, H>(
        game: &Game<P>,
        depth: usize,
        is_maximizing: bool,
        maximizing_player: Player,
        heuristic: H,
        cache: &mut EvaluationCache,
    ) -> i32
    where
        P: PatternEvaluator + Clone,
        P::State: Clone,
        H: Heuristic<P>,
    {
        cache.set_board_state(game.claimed_positions());
        let ctx = SearchContext { heuristic };
        let frame = SearchFrame {
            depth,
            alpha: i32::MIN,
            beta: i32::MAX,
            is_maximizing,
        };
        ctx.search(
            game,
            frame,
            maximizing_player,
            Some(cache),
            SearchAlgorithm::AlphaBeta,
        )
        .0
    }

    fn run_pvs_cached<P, H>(
        game: &Game<P>,
        depth: usize,
        is_maximizing: bool,
        maximizing_player: Player,
        heuristic: H,
        cache: &mut EvaluationCache,
    ) -> i32
    where
        P: PatternEvaluator + Clone,
        P::State: Clone,
        H: Heuristic<P>,
    {
        cache.set_board_state(game.claimed_positions());
        let ctx = SearchContext { heuristic };
        let frame = SearchFrame {
            depth,
            alpha: i32::MIN,
            beta: i32::MAX,
            is_maximizing,
        };
        ctx.search(
            game,
            frame,
            maximizing_player,
            Some(cache),
            SearchAlgorithm::Pvs,
        )
        .0
    }

    fn run_mtdf_cached<P, H>(
        game: &Game<P>,
        depth: usize,
        is_maximizing: bool,
        maximizing_player: Player,
        heuristic: H,
        cache: &mut EvaluationCache,
    ) -> i32
    where
        P: PatternEvaluator + Clone,
        P::State: Clone,
        H: Heuristic<P>,
    {
        cache.set_board_state(game.claimed_positions());
        let ctx = SearchContext { heuristic };
        let mut frame = SearchFrame {
            depth,
            alpha: i32::MIN,
            beta: i32::MAX,
            is_maximizing,
        };

        let mut depth_best_score = if let Some(entry) = cache.get_entry() {
            entry.score()
        } else {
            0
        };

        while frame.alpha < frame.beta {
            let beta = depth_best_score.max(frame.alpha + 1);
            let null_frame = SearchFrame {
                depth,
                alpha: beta - 1,
                beta,
                is_maximizing,
            };
            let (score, _) = ctx.search(
                game,
                null_frame,
                maximizing_player,
                Some(&mut *cache),
                SearchAlgorithm::Mtdf,
            );

            depth_best_score = score;

            if depth_best_score < beta {
                frame.beta = depth_best_score;
            } else {
                frame.alpha = depth_best_score;
            }
        }

        depth_best_score
    }

    // ---- fixtures ----

    /// Three positions in a row, winning sets {0,1} and {1,2}.
    ///
    /// Built by hand rather than with `mnk::m_n_k_strong`: that generator
    /// produces out-of-bounds vertical winning sets whenever `k > n`
    /// (e.g. a single row with k=2), because `n.saturating_sub(k)` floors
    /// at 0 instead of producing an empty range. Separate, pre-existing
    /// issue in `m_n_k_board_config`, unrelated to search — flagging it
    /// here since it's why this fixture isn't generated the usual way.
    ///
    /// Taking the middle position first is a forced win for the first
    /// player: whichever end the opponent blocks, the other end
    /// completes the remaining set. This makes it fully hand-verifiable
    /// without trusting any of the code under test.
    fn line3_game() -> Game<ExplicitSets> {
        let poset = Poset::from_elements((0..3).map(Position::from));
        let sets = vec![
            WinningSet::try_from(HashSet::from([Position::from(0), Position::from(1)])).unwrap(),
            WinningSet::try_from(HashSet::from([Position::from(1), Position::from(2)])).unwrap(),
        ];
        Game::new(sets, poset, PlayerRole::Maker, PlayerRole::Maker).unwrap()
    }

    fn after_moves(mut game: Game<ExplicitSets>, moves: &[usize]) -> Game<ExplicitSets> {
        for &pos in moves {
            let player = game
                .current_player()
                .expect("game should not be finished yet");
            game.apply_move(Move::new(player, pos.into()))
                .expect("move should be legal");
        }
        game
    }

    // ================================================================
    // Hand-verified: the expected result was worked out independently,
    // not by trusting one algorithm to check another.
    // ================================================================
    mod hand_verified {
        use super::*;

        #[test]
        fn minimax_wins_line3_by_taking_the_middle() {
            let game = line3_game();
            let player = game.current_player().unwrap();

            let mut agent = PlainMinimax::new(3, ZeroHeuristic);
            assert_eq!(agent.select_move(&game), Position::from(1));

            let score = run_minimax(&game, 3, true, player, ZeroHeuristic);
            assert!(score > 0, "expected a winning score, got {score}");
        }

        #[test]
        fn alphabeta_wins_line3_by_taking_the_middle() {
            let game = line3_game();
            let mut agent =
                MinimaxAgent::new(3, ZeroHeuristic, false, false, SearchAlgorithm::AlphaBeta);
            assert_eq!(agent.select_move(&game), Position::from(1));
        }

        #[test]
        fn pvs_wins_line3_by_taking_the_middle() {
            let game = line3_game();
            let mut agent = MinimaxAgent::new(3, ZeroHeuristic, false, false, SearchAlgorithm::Pvs);
            assert_eq!(agent.select_move(&game), Position::from(1));
        }

        #[test]
        fn mtdf_wins_line3_by_taking_the_middle() {
            let game = line3_game();
            let mut agent = MinimaxAgent::new(3, ZeroHeuristic, true, false, SearchAlgorithm::Mtdf);
            assert_eq!(agent.select_move(&game), Position::from(1));
        }
    }

    // ================================================================
    // Oracle comparisons: with a full [-inf, +inf] window, alpha-beta
    // (and PVS, which is alpha-beta plus a move-ordering strategy) must
    // return exactly the same score as brute-force minimax. That's not
    // a heuristic property, it's a theorem — any mismatch is a bug.
    // ================================================================
    mod oracle {
        use super::*;

        #[test]
        fn alphabeta_matches_minimax_line3() {
            let game = line3_game();
            let player = game.current_player().unwrap();
            for depth in 0..=3 {
                let expected = run_minimax(&game, depth, true, player, ZeroHeuristic);
                let actual = run_alphabeta(&game, depth, true, player, ZeroHeuristic);
                assert_eq!(expected, actual, "alphabeta diverged at depth {depth}");
            }
        }

        #[test]
        fn pvs_matches_minimax_line3() {
            let game = line3_game();
            let player = game.current_player().unwrap();
            for depth in 0..=3 {
                let expected = run_minimax(&game, depth, true, player, ZeroHeuristic);
                let actual = run_pvs(&game, depth, true, player, ZeroHeuristic);
                assert_eq!(expected, actual, "pvs diverged at depth {depth}");
            }
        }

        #[test]
        fn mtdf_matches_minimax_line3() {
            let game = line3_game();
            let player = game.current_player().unwrap();
            for depth in 0..=3 {
                let expected = run_minimax(&game, depth, true, player, ZeroHeuristic);
                let actual = run_mtdf(&game, depth, true, player, ZeroHeuristic);
                assert_eq!(expected, actual, "mtdf diverged at depth {depth}");
            }
        }

        #[test]
        fn pvs_matches_minimax_mid_game() {
            let game = after_moves(line3_game(), &[0]);
            let player = game.current_player().unwrap();
            for depth in 0..=2 {
                let expected = run_minimax(&game, depth, true, player, ZeroHeuristic);
                let actual = run_pvs(&game, depth, true, player, ZeroHeuristic);
                assert_eq!(expected, actual, "pvs diverged mid-game at depth {depth}");
            }
        }

        #[test]
        fn mtdf_matches_minimax_mid_game() {
            let game = after_moves(line3_game(), &[0]);
            let player = game.current_player().unwrap();
            for depth in 0..=2 {
                let expected = run_minimax(&game, depth, true, player, ZeroHeuristic);
                let actual = run_mtdf(&game, depth, true, player, ZeroHeuristic);
                assert_eq!(expected, actual, "mtdf diverged mid-game at depth {depth}");
            }
        }

        #[test]
        fn alphabeta_with_cache_matches_minimax_line3() {
            let game = line3_game();
            let player = game.current_player().unwrap();
            let mut cache = EvaluationCache::new();
            // Same cache reused across increasing depths, on purpose —
            // this is the iterative-deepening access pattern, and it's
            // exactly where stale/shallower cached entries would corrupt
            // a deeper search if the TT integration were wrong.
            for depth in 0..=3 {
                let expected = run_minimax(&game, depth, true, player, ZeroHeuristic);
                let actual =
                    run_alphabeta_cached(&game, depth, true, player, ZeroHeuristic, &mut cache);
                assert_eq!(
                    expected, actual,
                    "cached alphabeta diverged at depth {depth}"
                );
            }
        }

        #[test]
        fn pvs_with_cache_matches_minimax_line3() {
            let game = line3_game();
            let player = game.current_player().unwrap();
            let mut cache = EvaluationCache::new();
            for depth in 0..=3 {
                let expected = run_minimax(&game, depth, true, player, ZeroHeuristic);
                let actual = run_pvs_cached(&game, depth, true, player, ZeroHeuristic, &mut cache);
                assert_eq!(expected, actual, "cached pvs diverged at depth {depth}");
            }
        }

        #[test]
        fn mtdf_with_cache_matches_minimax_line3() {
            let game = line3_game();
            let player = game.current_player().unwrap();
            let mut cache = EvaluationCache::new();
            for depth in 0..=3 {
                let expected = run_minimax(&game, depth, true, player, ZeroHeuristic);
                let actual = run_mtdf_cached(&game, depth, true, player, ZeroHeuristic, &mut cache);
                assert_eq!(expected, actual, "cached mtdf diverged at depth {depth}");
            }
        }

        #[test]
        fn pvs_matches_minimax_with_gravity() {
            // gravity=true means available_positions() is poset-constrained,
            // not just "any unclaimed cell" — worth checking search doesn't
            // implicitly assume otherwise.
            let game = mnk::m_n_k_strong(3, 2, 2, true);
            let player = game.current_player().unwrap();
            for depth in 0..=2 {
                let expected = run_minimax(&game, depth, true, player, ZeroHeuristic);
                let actual = run_pvs(&game, depth, true, player, ZeroHeuristic);
                assert_eq!(
                    expected, actual,
                    "pvs diverged with gravity at depth {depth}"
                );
            }
        }

        #[test]
        fn alphabeta_matches_minimax_across_small_boards() {
            for m in 2..=4 {
                for n in 2..=4 {
                    for k in 2..=m.min(n) {
                        for depth in 0..=3 {
                            let game = mnk::m_n_k_strong(m, n, k, false);
                            let player = game.current_player().unwrap();

                            let expected = run_minimax(&game, depth, true, player, ZeroHeuristic);
                            let actual = run_alphabeta(&game, depth, true, player, ZeroHeuristic);

                            assert_eq!(
                                expected, actual,
                                "alphabeta diverged for m={m} n={n} k={k} depth={depth}"
                            );
                        }
                    }
                }
            }
        }

        #[test]
        fn pvs_matches_minimax_across_small_boards() {
            for m in 2..=4 {
                for n in 2..=4 {
                    for k in 2..=m.min(n) {
                        for depth in 0..=3 {
                            let game = mnk::m_n_k_strong(m, n, k, false);
                            let player = game.current_player().unwrap();

                            let expected = run_minimax(&game, depth, true, player, ZeroHeuristic);
                            let actual = run_pvs(&game, depth, true, player, ZeroHeuristic);

                            assert_eq!(
                                expected, actual,
                                "pvs diverged for m={m} n={n} k={k} depth={depth}"
                            );
                        }
                    }
                }
            }
        }

        #[test]
        fn mtdf_matches_minimax_across_small_boards() {
            for m in 2..=4 {
                for n in 2..=4 {
                    for k in 2..=m.min(n) {
                        for depth in 0..=3 {
                            let game = mnk::m_n_k_strong(m, n, k, false);
                            let player = game.current_player().unwrap();
                            let mut cache = EvaluationCache::new();

                            let expected = run_minimax(&game, depth, true, player, ZeroHeuristic);
                            let actual = run_mtdf_cached(
                                &game,
                                depth,
                                true,
                                player,
                                ZeroHeuristic,
                                &mut cache,
                            );

                            assert_eq!(
                                expected, actual,
                                "mtdf diverged for m={m} n={n} k={k} depth={depth}"
                            );
                        }
                    }
                }
            }
        }
    }

    // ================================================================
    // Integration: whole games via `agents_match`, checked against
    // known game-theoretic facts about tic-tac-toe rather than
    // hand-computed numbers.
    // ================================================================
    mod integration {
        use super::*;

        #[test]
        fn minimax_self_play_tic_tac_toe_draws() {
            let mut a = PlainMinimax::new(9, ZeroHeuristic);
            let mut b = PlainMinimax::new(9, ZeroHeuristic);
            let mut game = mnk::m_n_k_strong(3, 3, 3, false);

            let (result, history) = agents_match(&mut a, &mut b, &mut game).unwrap();
            println!("{history}");
            assert_eq!(result, GameResult::Draw);
        }

        #[test]
        fn alphabeta_self_play_tic_tac_toe_draws() {
            let mut a =
                MinimaxAgent::new(9, ZeroHeuristic, false, false, SearchAlgorithm::AlphaBeta);
            let mut b =
                MinimaxAgent::new(9, ZeroHeuristic, false, false, SearchAlgorithm::AlphaBeta);
            let mut game = mnk::m_n_k_strong(3, 3, 3, false);

            let (result, history) = agents_match(&mut a, &mut b, &mut game).unwrap();
            println!("{history}");
            assert_eq!(result, GameResult::Draw);
        }

        #[test]
        fn pvs_self_play_tic_tac_toe_draws() {
            let mut a = MinimaxAgent::new(9, ZeroHeuristic, false, false, SearchAlgorithm::Pvs);
            let mut b = MinimaxAgent::new(9, ZeroHeuristic, false, false, SearchAlgorithm::Pvs);
            let mut game = mnk::m_n_k_strong(3, 3, 3, false);

            let (result, history) = agents_match(&mut a, &mut b, &mut game).unwrap();
            println!("{history}");
            assert_eq!(result, GameResult::Draw);
        }

        #[test]
        fn mtdf_self_play_tic_tac_toe_draws() {
            let mut a = MinimaxAgent::new(9, ZeroHeuristic, true, false, SearchAlgorithm::Mtdf);
            let mut b = MinimaxAgent::new(9, ZeroHeuristic, true, false, SearchAlgorithm::Mtdf);
            let mut game = mnk::m_n_k_strong(3, 3, 3, false);

            let (result, history) = agents_match(&mut a, &mut b, &mut game).unwrap();
            println!("{history}");
            assert_eq!(result, GameResult::Draw);
        }

        #[test]
        fn alphabeta_iterative_deepening_self_play_draws() {
            let mut a = MinimaxAgent::new(9, ZeroHeuristic, true, true, SearchAlgorithm::AlphaBeta);
            let mut b = MinimaxAgent::new(9, ZeroHeuristic, true, true, SearchAlgorithm::AlphaBeta);
            let mut game = mnk::m_n_k_strong(3, 3, 3, false);

            let (result, history) = agents_match(&mut a, &mut b, &mut game).unwrap();
            println!("{history}");
            assert_eq!(result, GameResult::Draw);
        }

        #[test]
        fn pvs_iterative_deepening_self_play_draws() {
            let mut a = MinimaxAgent::new(9, ZeroHeuristic, true, true, SearchAlgorithm::Pvs);
            let mut b = MinimaxAgent::new(9, ZeroHeuristic, true, true, SearchAlgorithm::Pvs);
            let mut game = mnk::m_n_k_strong(3, 3, 3, false);

            let (result, history) = agents_match(&mut a, &mut b, &mut game).unwrap();
            println!("{history}");
            assert_eq!(result, GameResult::Draw);
        }

        #[test]
        fn mtdf_iterative_deepening_self_play_draws() {
            let mut a = MinimaxAgent::new(9, ZeroHeuristic, true, true, SearchAlgorithm::Mtdf);
            let mut b = MinimaxAgent::new(9, ZeroHeuristic, true, true, SearchAlgorithm::Mtdf);
            let mut game = mnk::m_n_k_strong(3, 3, 3, false);

            let (result, history) = agents_match(&mut a, &mut b, &mut game).unwrap();
            println!("{history}");
            assert_eq!(result, GameResult::Draw);
        }

        #[test]
        fn perfect_minimax_never_loses_to_pvs_going_first() {
            let mut minimax_agent = PlainMinimax::new(9, ZeroHeuristic);
            let mut pvs_agent =
                MinimaxAgent::new(9, ZeroHeuristic, false, false, SearchAlgorithm::Pvs);
            let mut game = mnk::m_n_k_strong(3, 3, 3, false);
            let pvs_player = game.players()[1];

            let (result, history) =
                agents_match(&mut minimax_agent, &mut pvs_agent, &mut game).unwrap();
            println!("{history}");

            assert_ne!(
                result,
                GameResult::Victory(pvs_player),
                "a fully-searched perfect player can never lose tic-tac-toe"
            );
        }

        #[test]
        fn perfect_minimax_never_loses_to_pvs_going_second() {
            let mut pvs_agent =
                MinimaxAgent::new(9, ZeroHeuristic, false, false, SearchAlgorithm::Pvs);
            let mut minimax_agent = PlainMinimax::new(9, ZeroHeuristic);
            let mut game = mnk::m_n_k_strong(3, 3, 3, false);
            let pvs_player = game.players()[0];

            let (result, history) =
                agents_match(&mut pvs_agent, &mut minimax_agent, &mut game).unwrap();
            println!("{history}");

            assert_ne!(
                result,
                GameResult::Victory(pvs_player),
                "a fully-searched perfect player can never lose tic-tac-toe"
            );
        }

        #[test]
        fn perfect_minimax_never_loses_to_mtdf_going_first() {
            let mut minimax_agent = PlainMinimax::new(9, ZeroHeuristic);
            let mut mtdf_agent =
                MinimaxAgent::new(9, ZeroHeuristic, true, false, SearchAlgorithm::Mtdf);
            let mut game = mnk::m_n_k_strong(3, 3, 3, false);
            let mtdf_player = game.players()[1];

            let (result, history) =
                agents_match(&mut minimax_agent, &mut mtdf_agent, &mut game).unwrap();
            println!("{history}");

            assert_ne!(
                result,
                GameResult::Victory(mtdf_player),
                "a fully-searched perfect player can never lose tic-tac-toe"
            );
        }

        #[test]
        fn perfect_minimax_never_loses_to_mtdf_going_second() {
            let mut mtdf_agent =
                MinimaxAgent::new(9, ZeroHeuristic, true, false, SearchAlgorithm::Mtdf);
            let mut minimax_agent = PlainMinimax::new(9, ZeroHeuristic);
            let mut game = mnk::m_n_k_strong(3, 3, 3, false);
            let mtdf_player = game.players()[0];

            let (result, history) =
                agents_match(&mut mtdf_agent, &mut minimax_agent, &mut game).unwrap();
            println!("{history}");

            assert_ne!(
                result,
                GameResult::Victory(mtdf_player),
                "a fully-searched perfect player can never lose tic-tac-toe"
            );
        }
    }

    // ================================================================
    // Properties: Tests checking isolated internal details like node
    // counts, caching benefits, or monotonicity of scores.
    // ================================================================
    mod properties {
        use super::*;
        use std::cell::RefCell;

        struct CountingHeuristic(RefCell<usize>);

        impl<P> Heuristic<P> for CountingHeuristic
        where
            P: PatternEvaluator + Clone,
            P::State: Clone,
        {
            fn evaluate(&self, _game: &Game<P>, _maximizing_player: Player) -> i32 {
                *self.0.borrow_mut() += 1;
                0
            }
        }

        #[test]
        fn transposition_table_reduces_evaluations() {
            let game = mnk::m_n_k_strong(3, 3, 3, false); // tic-tac-toe

            let mut agent_no_cache = MinimaxAgent::new(
                5,
                CountingHeuristic(RefCell::new(0)),
                false,
                false,
                SearchAlgorithm::AlphaBeta,
            );

            let mut agent_with_cache = MinimaxAgent::new(
                5,
                CountingHeuristic(RefCell::new(0)),
                true,
                false,
                SearchAlgorithm::AlphaBeta,
            );

            agent_no_cache.select_move(&game);
            agent_with_cache.select_move(&game);

            let evals_no_cache = *agent_no_cache.ctx.heuristic.0.borrow();
            let evals_with_cache = *agent_with_cache.ctx.heuristic.0.borrow();

            assert!(
                evals_with_cache < evals_no_cache,
                "Cache did not reduce node evaluations: with_cache {} vs no_cache {}",
                evals_with_cache,
                evals_no_cache
            );
        }

        #[test]
        fn evaluate_terminal_favors_faster_wins() {
            let agent = PlainMinimax::new(10, ZeroHeuristic);
            let game = mnk::m_n_k_strong(3, 3, 3, false);
            let player = game.players()[0];

            let score_depth_1 = agent.evaluate_terminal(GameResult::Victory(player), player, 1);
            let score_depth_5 = agent.evaluate_terminal(GameResult::Victory(player), player, 5);

            assert!(
                score_depth_5 > score_depth_1,
                "Expected win with more remaining depth (5) to score higher than win with less remaining depth (1)"
            );
        }
    }
}
