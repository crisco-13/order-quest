use crate::{
    agents::{
        Agent, Heuristic,
        tables::{Bound, EvaluationCache, TTEntry},
    },
    game::{Game, GameResult, Move, board::Position, rules::Player},
    pattern::PatternEvaluator,
};

pub struct Minimax<H> {
    max_depth: usize,
    heuristic: H,
}

impl<P, H> Agent<P> for Minimax<H>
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

impl<H> Minimax<H> {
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

                let eval = self.minimax(&mut simulated_game, depth - 1, false, maximizing_player);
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

                let eval = self.minimax(&mut simulated_game, depth - 1, true, maximizing_player);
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

pub struct AlphaBeta<H> {
    max_depth: usize,
    heuristic: H,
    eval_cache: Option<EvaluationCache>,
}

impl<P, H> Agent<P> for AlphaBeta<H>
where
    P: PatternEvaluator + Clone,
    P::State: Clone,
    H: Heuristic<P>,
{
    fn select_move(&mut self, game: &Game<P>) -> Position {
        if let Some(cache) = &mut self.eval_cache {
            cache.set_board_state(game.claimed_positions());
        }

        let current_player = game.current_player().unwrap();
        let mut best_score = i32::MIN;
        let mut best_move = None;
        let mut alpha = i32::MIN;
        let beta = i32::MAX;

        let mut positions: Vec<_> = game.available_positions().iter().collect();
        positions.sort_unstable_by_key(|pos| {
            -self
                .heuristic
                .score_move_for_ordering(game, pos, &current_player)
        });

        if let Some(cache) = &self.eval_cache
            && let Some(entry) = cache.get_entry()
            && let Some(pos) = entry.best_move()
        {
            let pos_index = positions
                .iter()
                .position(|p| **p == pos)
                .expect("best move should be an available position");
            positions.swap(0, pos_index);
        }

        for &pos in positions {
            let mut simulated_game = game.clone();
            simulated_game
                .apply_move(Move::new(current_player, pos))
                .expect("game should have available moves");

            if let Some(cache) = &mut self.eval_cache {
                cache.apply_move(current_player.id(), pos);
            }

            let score = self.alphabeta(
                &simulated_game,
                self.max_depth.saturating_sub(1),
                alpha,
                beta,
                false,
                current_player,
            );

            if let Some(cache) = &mut self.eval_cache {
                cache.undo_move(current_player.id(), pos);
            }

            if score > best_score {
                best_score = score;
                best_move = Some(pos);
            }
            alpha = best_score.max(alpha);
        }

        best_move.expect("Game should have available moves")
    }
}

impl<H> AlphaBeta<H> {
    pub fn new(max_depth: usize, heuristic: H) -> Self {
        Self {
            max_depth,
            heuristic,
            eval_cache: None,
        }
    }

    pub fn new_with_cache(max_depth: usize, heuristic: H) -> Self {
        Self {
            max_depth,
            heuristic,
            eval_cache: Some(EvaluationCache::new()),
        }
    }

    fn alphabeta<P>(
        &mut self,
        game: &Game<P>,
        depth: usize,
        mut alpha: i32,
        mut beta: i32,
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
            if let Some(cache) = &self.eval_cache
                && let Some(entry) = cache.get_entry()
                && (matches!(entry.bound(), Bound::Exact)
                    || matches!(entry.bound(), Bound::Lower) && entry.score() >= beta
                    || matches!(entry.bound(), Bound::Upper) && entry.score() <= alpha)
            {
                return entry.score();
            }

            let eval = self.heuristic.evaluate(game, maximizing_player);
            if let Some(cache) = &mut self.eval_cache {
                cache.record(TTEntry::new(0, eval, Bound::Exact, None));
            }
            return eval;
        }

        let current_player = game.current_player().unwrap();

        let alpha_orig = alpha;
        let beta_orig = beta;
        let mut cached_best_move = None;

        let eval = if is_maximizing {
            let mut max_eval = i32::MIN;

            let mut positions: Vec<_> = game.available_positions().into_iter().collect();
            positions.sort_unstable_by_key(|pos| {
                -self
                    .heuristic
                    .score_move_for_ordering(game, pos, &current_player)
            });

            if let Some(cache) = &self.eval_cache
                && let Some(entry) = cache.get_entry()
                && let Some(pos) = entry.best_move()
            {
                let pos_index = positions
                    .iter()
                    .position(|p| **p == pos)
                    .expect("best move should be an available position");
                positions.swap(0, pos_index);
            }

            for &pos in positions {
                let mut simulated_game = game.clone();
                simulated_game
                    .apply_move(Move::new(current_player, pos))
                    .expect("game should have available moves");

                let mut child_alpha = alpha;
                let mut cached_score = None;

                if let Some(cache) = &mut self.eval_cache {
                    cache.apply_move(current_player.id(), pos);

                    if let Some(entry) = cache.get_entry()
                        && entry.depth() >= depth - 1
                    {
                        match entry.bound() {
                            Bound::Exact => cached_score = Some(entry.score()),
                            Bound::Lower if entry.score() >= beta => {
                                cached_score = Some(entry.score())
                            }
                            Bound::Lower => child_alpha = child_alpha.max(entry.score()),
                            Bound::Upper => (),
                        }
                    }
                }

                let eval = match cached_score {
                    Some(score) => score,
                    None => self.alphabeta(
                        &mut simulated_game,
                        depth - 1,
                        child_alpha,
                        beta,
                        false,
                        maximizing_player,
                    ),
                };

                if let Some(cache) = &mut self.eval_cache {
                    cache.undo_move(current_player.id(), pos);
                }

                if eval > max_eval {
                    max_eval = eval;
                    cached_best_move = Some(pos);
                }
                if max_eval >= beta {
                    break;
                }
                alpha = max_eval.max(alpha);
            }
            max_eval
        } else {
            let mut min_eval = i32::MAX;

            let mut positions: Vec<_> = game.available_positions().into_iter().collect();
            positions.sort_unstable_by_key(|pos| {
                -self
                    .heuristic
                    .score_move_for_ordering(game, pos, &current_player)
            });

            if let Some(cache) = &self.eval_cache
                && let Some(entry) = cache.get_entry()
                && let Some(pos) = entry.best_move()
            {
                let pos_index = positions
                    .iter()
                    .position(|p| **p == pos)
                    .expect("best move should be an available position");
                positions.swap(0, pos_index);
            }

            for &pos in positions {
                let mut simulated_game = game.clone();
                simulated_game
                    .apply_move(Move::new(current_player, pos))
                    .expect("game should have available moves");

                let mut child_beta = beta;
                let mut cached_score = None;

                if let Some(cache) = &mut self.eval_cache {
                    cache.apply_move(current_player.id(), pos);

                    if let Some(entry) = cache.get_entry()
                        && entry.depth() >= depth - 1
                    {
                        match entry.bound() {
                            Bound::Exact => cached_score = Some(entry.score()),
                            Bound::Upper if entry.score() <= alpha => {
                                cached_score = Some(entry.score())
                            }
                            Bound::Upper => child_beta = child_beta.min(entry.score()),
                            Bound::Lower => (),
                        }
                    }
                }

                let eval = match cached_score {
                    Some(score) => score,
                    None => self.alphabeta(
                        &mut simulated_game,
                        depth - 1,
                        alpha,
                        child_beta,
                        true,
                        maximizing_player,
                    ),
                };

                if let Some(cache) = &mut self.eval_cache {
                    cache.undo_move(current_player.id(), pos);
                }

                if eval < min_eval {
                    min_eval = eval;
                    cached_best_move = Some(pos);
                }
                if min_eval <= alpha {
                    break;
                }
                beta = min_eval.min(beta);
            }
            min_eval
        };

        if let Some(cache) = &mut self.eval_cache {
            let existing = cache.get_entry();
            if existing.map_or(true, |e| depth >= e.depth()) {
                let bound = if eval <= alpha_orig {
                    Bound::Upper
                } else if eval >= beta_orig {
                    Bound::Lower
                } else {
                    Bound::Exact
                };
                cache.record(TTEntry::new(depth, eval, bound, cached_best_move));
            }
        };

        eval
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
