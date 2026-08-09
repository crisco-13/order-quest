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
