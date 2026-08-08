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
    ctx: SearchContext<H>,
    max_depth: usize,
    eval_cache: Option<EvaluationCache>,
    iterative_deepening: bool,
}

impl<P, H> Agent<P> for AlphaBeta<H>
where
    P: PatternEvaluator + Clone,
    P::State: Clone,
    H: Heuristic<P>,
{
    fn select_move(&mut self, game: &Game<P>) -> Position {
        let mut eval_cache = self.eval_cache.as_mut();
        if let Some(cache) = eval_cache.as_deref_mut() {
            cache.set_board_state(game.claimed_positions());
        }

        let current_player = game.current_player().unwrap();

        let mut best_move = None;

        let starting_depth = if self.iterative_deepening {
            0
        } else {
            self.max_depth.saturating_sub(1)
        };

        for depth in starting_depth..self.max_depth {
            let mut depth_best_move = None;
            let mut best_score = i32::MIN;
            let mut frame = SearchFrame {
                depth,
                alpha: i32::MIN,
                beta: i32::MAX,
                is_maximizing: false,
            };

            let positions = self
                .ctx
                .ordered_available_positions(game, eval_cache.as_deref());

            for &pos in &positions {
                let simulated_game = SearchContext::<H>::prepare_child(
                    game,
                    pos,
                    current_player,
                    eval_cache.as_deref_mut(),
                );

                let score = self.ctx.alphabeta(
                    &simulated_game,
                    frame,
                    current_player,
                    eval_cache.as_deref_mut(),
                );

                SearchContext::<H>::unprepare_child(pos, current_player, eval_cache.as_deref_mut());

                if score > best_score {
                    best_score = score;
                    depth_best_move = Some(pos);
                }
                frame.alpha = best_score.max(frame.alpha);
            }

            if let Some(cache) = eval_cache.as_deref_mut() {
                cache.record(TTEntry::new(
                    depth,
                    best_score,
                    Bound::Exact,
                    depth_best_move,
                ));
            }

            best_move = depth_best_move;
        }

        best_move.expect("Game should have available moves")
    }
}

impl<H> AlphaBeta<H> {
    pub fn new(max_depth: usize, heuristic: H, cache: bool, iterative_deepening: bool) -> Self {
        Self {
            ctx: SearchContext { heuristic },
            max_depth,
            eval_cache: if cache {
                Some(EvaluationCache::new())
            } else {
                None
            },
            iterative_deepening,
        }
    }
}

pub struct Pvs<H> {
    ctx: SearchContext<H>,
    max_depth: usize,
    eval_cache: Option<EvaluationCache>,
    iterative_deepening: bool,
}

impl<P, H> Agent<P> for Pvs<H>
where
    P: PatternEvaluator + Clone,
    P::State: Clone,
    H: Heuristic<P>,
{
    fn select_move(&mut self, game: &Game<P>) -> Position {
        let mut eval_cache = self.eval_cache.as_mut();
        if let Some(cache) = eval_cache.as_deref_mut() {
            cache.set_board_state(game.claimed_positions());
        }

        let current_player = game.current_player().unwrap();

        let mut best_move = None;

        let starting_depth = if self.iterative_deepening {
            0
        } else {
            self.max_depth.saturating_sub(1)
        };

        for depth in starting_depth..self.max_depth {
            let mut depth_best_move = None;
            let mut best_score = i32::MIN;
            let mut frame = SearchFrame {
                depth,
                alpha: i32::MIN,
                beta: i32::MAX,
                is_maximizing: false,
            };

            let mut positions = self
                .ctx
                .ordered_available_positions(game, eval_cache.as_deref())
                .into_iter();

            {
                let first_child = positions.next().expect("there should be available moves");
                let simulated_game = SearchContext::<H>::prepare_child(
                    game,
                    first_child,
                    current_player,
                    eval_cache.as_deref_mut(),
                );

                let score = self.ctx.pvs(
                    &simulated_game,
                    frame,
                    current_player,
                    eval_cache.as_deref_mut(),
                );

                SearchContext::<H>::unprepare_child(
                    first_child,
                    current_player,
                    eval_cache.as_deref_mut(),
                );

                if score > best_score {
                    best_score = score;
                    depth_best_move = Some(first_child);
                }
                frame.alpha = best_score.max(frame.alpha);
            }

            for pos in positions {
                let simulated_game = SearchContext::<H>::prepare_child(
                    game,
                    pos,
                    current_player,
                    eval_cache.as_deref_mut(),
                );

                let null_frame = SearchFrame {
                    depth,
                    alpha: frame.alpha,
                    beta: frame.alpha + 1,
                    is_maximizing: false,
                };

                let mut score = self.ctx.pvs(
                    &simulated_game,
                    null_frame,
                    current_player,
                    eval_cache.as_deref_mut(),
                );

                if frame.alpha < score {
                    score = self.ctx.pvs(
                        &simulated_game,
                        frame,
                        current_player,
                        eval_cache.as_deref_mut(),
                    );
                }

                SearchContext::<H>::unprepare_child(pos, current_player, eval_cache.as_deref_mut());

                if score > best_score {
                    best_score = score;
                    depth_best_move = Some(pos);
                }
                frame.alpha = best_score.max(frame.alpha);
            }

            if let Some(cache) = eval_cache.as_deref_mut() {
                cache.record(TTEntry::new(
                    depth,
                    best_score,
                    Bound::Exact,
                    depth_best_move,
                ));
            }

            best_move = depth_best_move;
        }

        best_move.expect("game should have available moves")
    }
}

impl<H> Pvs<H> {
    pub fn new(max_depth: usize, heuristic: H, cache: bool, iterative_deepening: bool) -> Self {
        Self {
            ctx: SearchContext { heuristic },
            max_depth,
            eval_cache: if cache {
                Some(EvaluationCache::new())
            } else {
                None
            },
            iterative_deepening,
        }
    }
}

struct SearchContext<H> {
    heuristic: H,
}

impl<H> SearchContext<H> {
    fn alphabeta<P>(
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
        if let Some(result) = game.result() {
            return self.evaluate_terminal(result, maximizing_player, frame.depth);
        }

        if frame.depth == 0 {
            return self.heuristic_evaluation(
                game,
                frame,
                maximizing_player,
                eval_cache.as_deref_mut(),
            );
        }

        let current_player = game.current_player().unwrap();

        let mut new_frame = frame;
        let mut cached_best_move = None;

        let eval = if frame.is_maximizing {
            let mut max_eval = i32::MIN;

            let positions = self.ordered_available_positions(game, eval_cache.as_deref());

            for pos in positions {
                let simulated_game =
                    Self::prepare_child(game, pos, current_player, eval_cache.as_deref_mut());

                let eval = self.probe_or_recurse(
                    &simulated_game,
                    new_frame,
                    maximizing_player,
                    eval_cache.as_deref_mut(),
                );

                Self::unprepare_child(pos, current_player, eval_cache.as_deref_mut());

                if eval > max_eval {
                    max_eval = eval;
                    cached_best_move = Some(pos);
                }
                if max_eval >= new_frame.beta {
                    break;
                }
                new_frame.alpha = max_eval.max(new_frame.alpha);
            }
            max_eval
        } else {
            let mut min_eval = i32::MAX;

            let positions = self.ordered_available_positions(game, eval_cache.as_deref());

            for pos in positions {
                let simulated_game =
                    Self::prepare_child(game, pos, current_player, eval_cache.as_deref_mut());

                let eval = self.probe_or_recurse(
                    &simulated_game,
                    new_frame,
                    maximizing_player,
                    eval_cache.as_deref_mut(),
                );

                Self::unprepare_child(pos, current_player, eval_cache.as_deref_mut());

                if eval < min_eval {
                    min_eval = eval;
                    cached_best_move = Some(pos);
                }
                if min_eval <= new_frame.alpha {
                    break;
                }
                new_frame.beta = min_eval.min(new_frame.beta);
            }
            min_eval
        };

        Self::store_cache(eval, cached_best_move, frame, eval_cache);

        eval
    }

    fn pvs<P>(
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
        if let Some(result) = game.result() {
            return self.evaluate_terminal(result, maximizing_player, frame.depth);
        }

        if frame.depth == 0 {
            return self.heuristic_evaluation(
                game,
                frame,
                maximizing_player,
                eval_cache.as_deref_mut(),
            );
        }

        let current_player = game.current_player().unwrap();

        let mut new_frame = frame;
        let mut cached_best_move = None;

        let eval = if frame.is_maximizing {
            let mut max_eval = i32::MIN;

            let mut positions = self
                .ordered_available_positions(game, eval_cache.as_deref())
                .into_iter();

            {
                let first_child = positions.next().expect("there should be available moves");
                let simulated_game = SearchContext::<H>::prepare_child(
                    game,
                    first_child,
                    current_player,
                    eval_cache.as_deref_mut(),
                );

                let eval = self.pvs_probe_or_recurse(
                    &simulated_game,
                    new_frame,
                    maximizing_player,
                    eval_cache.as_deref_mut(),
                );

                SearchContext::<H>::unprepare_child(
                    first_child,
                    current_player,
                    eval_cache.as_deref_mut(),
                );

                if eval > max_eval {
                    max_eval = eval;
                    cached_best_move = Some(first_child);
                }
                new_frame.alpha = max_eval.max(new_frame.alpha);
            }

            for pos in positions {
                let simulated_game =
                    Self::prepare_child(game, pos, current_player, eval_cache.as_deref_mut());

                let null_frame = SearchFrame {
                    depth: new_frame.depth,
                    alpha: new_frame.alpha,
                    beta: new_frame.alpha + 1,
                    is_maximizing: new_frame.is_maximizing,
                };

                let mut eval = self.pvs_probe_or_recurse(
                    &simulated_game,
                    null_frame,
                    maximizing_player,
                    eval_cache.as_deref_mut(),
                );

                if new_frame.alpha < eval {
                    eval = self.pvs_probe_or_recurse(
                        &simulated_game,
                        new_frame,
                        maximizing_player,
                        eval_cache.as_deref_mut(),
                    );
                }

                Self::unprepare_child(pos, current_player, eval_cache.as_deref_mut());

                if eval > max_eval {
                    max_eval = eval;
                    cached_best_move = Some(pos);
                }
                if max_eval >= new_frame.beta {
                    break;
                }
                new_frame.alpha = max_eval.max(new_frame.alpha);
            }
            max_eval
        } else {
            let mut min_eval = i32::MAX;

            let mut positions = self
                .ordered_available_positions(game, eval_cache.as_deref())
                .into_iter();

            {
                let first_child = positions.next().expect("there should be available moves");
                let simulated_game = SearchContext::<H>::prepare_child(
                    game,
                    first_child,
                    current_player,
                    eval_cache.as_deref_mut(),
                );

                let eval = self.pvs_probe_or_recurse(
                    &simulated_game,
                    frame,
                    maximizing_player,
                    eval_cache.as_deref_mut(),
                );

                SearchContext::<H>::unprepare_child(
                    first_child,
                    current_player,
                    eval_cache.as_deref_mut(),
                );

                if eval < min_eval {
                    min_eval = eval;
                    cached_best_move = Some(first_child);
                }
                new_frame.beta = min_eval.min(new_frame.beta);
            }

            for pos in positions {
                let simulated_game =
                    Self::prepare_child(game, pos, current_player, eval_cache.as_deref_mut());

                let null_frame = SearchFrame {
                    depth: new_frame.depth,
                    alpha: new_frame.beta - 1,
                    beta: new_frame.beta,
                    is_maximizing: new_frame.is_maximizing,
                };

                let mut eval = self.pvs_probe_or_recurse(
                    &simulated_game,
                    null_frame,
                    maximizing_player,
                    eval_cache.as_deref_mut(),
                );

                if eval < new_frame.beta {
                    eval = self.pvs_probe_or_recurse(
                        &simulated_game,
                        new_frame,
                        maximizing_player,
                        eval_cache.as_deref_mut(),
                    );
                }

                Self::unprepare_child(pos, current_player, eval_cache.as_deref_mut());

                if eval < min_eval {
                    min_eval = eval;
                    cached_best_move = Some(pos);
                }
                if min_eval <= new_frame.alpha {
                    break;
                }
                new_frame.beta = min_eval.min(new_frame.beta);
            }
            min_eval
        };

        Self::store_cache(eval, cached_best_move, frame, eval_cache);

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

    fn probe_or_recurse<P>(
        &self,
        simulated: &Game<P>,
        frame: SearchFrame,
        maximizing_player: Player,
        mut eval_cache: Option<&mut EvaluationCache>,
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
                    if entry.score() >= frame.beta {
                        cached_score = Some(entry.score())
                    } else {
                        child_frame.alpha = child_frame.alpha.max(entry.score())
                    }
                }
                Bound::Upper => {
                    if entry.score() <= frame.alpha {
                        cached_score = Some(entry.score())
                    } else {
                        child_frame.beta = child_frame.beta.min(entry.score())
                    }
                }
            }
        }

        match cached_score {
            Some(score) => score,
            None => self.alphabeta(
                simulated,
                child_frame,
                maximizing_player,
                eval_cache.as_deref_mut(),
            ),
        }
    }

    fn pvs_probe_or_recurse<P>(
        &self,
        simulated: &Game<P>,
        frame: SearchFrame,
        maximizing_player: Player,
        mut eval_cache: Option<&mut EvaluationCache>,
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
                    if entry.score() >= frame.beta {
                        cached_score = Some(entry.score())
                    } else {
                        child_frame.alpha = child_frame.alpha.max(entry.score())
                    }
                }
                Bound::Upper => {
                    if entry.score() <= frame.alpha {
                        cached_score = Some(entry.score())
                    } else {
                        child_frame.beta = child_frame.beta.min(entry.score())
                    }
                }
            }
        }

        match cached_score {
            Some(score) => score,
            None => self.pvs(
                simulated,
                child_frame,
                maximizing_player,
                eval_cache.as_deref_mut(),
            ),
        }
    }

    fn store_cache(
        eval: i32,
        best_move: Option<Position>,
        frame: SearchFrame,
        mut eval_cache: Option<&mut EvaluationCache>,
    ) {
        if let Some(cache) = eval_cache.as_deref_mut() {
            let existing = cache.get_entry();
            if existing.map_or(true, |e| frame.depth >= e.depth()) {
                let bound = if eval <= frame.alpha {
                    Bound::Upper
                } else if eval >= frame.beta {
                    Bound::Lower
                } else {
                    Bound::Exact
                };
                cache.record(TTEntry::new(frame.depth, eval, bound, best_move));
            }
        };
    }
}

#[derive(Debug, Clone, Copy)]
struct SearchFrame {
    depth: usize,
    alpha: i32,
    beta: i32,
    is_maximizing: bool,
}
