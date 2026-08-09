use crate::{
    agents::Heuristic,
    game::{Game, rules::Player},
    pattern::PatternEvaluator,
};

/// An heuristic that always returns zero. Used for testing purposes.
///
/// Always returns 0. This isolates tree-traversal correctness from
/// heuristic correctness: with this heuristic, the only way a search
/// can produce a non-zero score is by actually reaching a terminal
/// state (`evaluate_terminal`). If two algorithms disagree while
/// using it, the bug is in the traversal, not in a heuristic.
#[derive(Clone, Copy)]
pub struct ZeroHeuristic;

impl<P> Heuristic<P> for ZeroHeuristic
where
    P: PatternEvaluator + Clone,
    P::State: Clone,
{
    fn evaluate(&self, _game: &Game<P>, _maximizing_player: Player) -> i32 {
        0
    }
}

pub mod explicit_sets {
    use crate::agents::heuristics::explicit_sets::features::{
        closeness_to_sets_eval, discarded_sets_eval, empty_intersections_eval,
        owned_intersections_eval,
    };
    use crate::{
        agents::Heuristic,
        game::{
            Game,
            board::Position,
            rules::{Player, PlayerRole},
        },
        pattern::explicit_sets::ExplicitSets,
    };

    pub struct ExplicitSetsWeightedFeatures {
        pub closeness_to_sets_weight: i32,
        pub opp_closeness_to_sets_weight: i32,
        pub owned_intersections_weight: i32,
        pub opp_owned_intersections_weight: i32,
        pub empty_intersections_weight: i32,
        pub opp_empty_intersections_weight: i32,
        pub discarded_sets_weight: i32,
    }

    impl Heuristic<ExplicitSets> for ExplicitSetsWeightedFeatures {
        fn evaluate(&self, game: &Game<ExplicitSets>, maximizing_player: Player) -> i32 {
            let mut score = 0;

            let opponent = game.opponent(&maximizing_player);

            match maximizing_player.role() {
                PlayerRole::Maker => {
                    let player_closeness_to_sets = closeness_to_sets_eval(game, maximizing_player);
                    score += player_closeness_to_sets * self.closeness_to_sets_weight;
                    let owned_intersections = owned_intersections_eval(game, maximizing_player);
                    score += owned_intersections * self.owned_intersections_weight;
                    let empty_intersections = empty_intersections_eval(game, maximizing_player);
                    score += empty_intersections * self.empty_intersections_weight;
                    let discarded_sets = discarded_sets_eval(game);
                    score -= discarded_sets * self.discarded_sets_weight;
                }
                PlayerRole::Breaker => {}
                PlayerRole::Avoider => {
                    let player_closeness_to_sets = closeness_to_sets_eval(game, maximizing_player);
                    score -= player_closeness_to_sets * self.closeness_to_sets_weight;
                    let owned_intersections = owned_intersections_eval(game, maximizing_player);
                    score -= owned_intersections * self.owned_intersections_weight;
                    let empty_intersections = empty_intersections_eval(game, maximizing_player);
                    score -= empty_intersections * self.empty_intersections_weight;
                    let discarded_sets = discarded_sets_eval(game);
                    score += discarded_sets * self.discarded_sets_weight;
                }
                PlayerRole::Enforcer => {
                    let opponent_closeness_to_sets = closeness_to_sets_eval(game, *opponent);
                    score += opponent_closeness_to_sets * self.opp_closeness_to_sets_weight;
                    let opponent_owned_intersections = owned_intersections_eval(game, *opponent);
                    score += opponent_owned_intersections * self.opp_owned_intersections_weight;
                    let opponent_empty_intersections = empty_intersections_eval(game, *opponent);
                    score += opponent_empty_intersections * self.opp_empty_intersections_weight;
                    let discarded_sets = discarded_sets_eval(game);
                    score -= discarded_sets * self.discarded_sets_weight;
                }
            }

            match opponent.role() {
                PlayerRole::Maker => {
                    let opponent_closeness_to_sets = closeness_to_sets_eval(game, *opponent);
                    score -= opponent_closeness_to_sets * self.opp_closeness_to_sets_weight;
                    let opponent_owned_intersections = owned_intersections_eval(game, *opponent);
                    score -= opponent_owned_intersections * self.opp_owned_intersections_weight;
                    let opponent_empty_intersections = empty_intersections_eval(game, *opponent);
                    score -= opponent_empty_intersections * self.opp_empty_intersections_weight;
                    let discarded_sets = discarded_sets_eval(game);
                    score += discarded_sets * self.discarded_sets_weight;
                }
                PlayerRole::Breaker => {}
                PlayerRole::Avoider => {}
                PlayerRole::Enforcer => {}
            }

            score
        }

        fn score_move_for_ordering(
            &self,
            game: &Game<ExplicitSets>,
            pos: &Position,
            current_player: &Player,
        ) -> i32 {
            let intersections = game.evaluator().sets_containing_count(pos) as i32;

            match current_player.role() {
                PlayerRole::Maker | PlayerRole::Breaker => intersections,
                PlayerRole::Avoider | PlayerRole::Enforcer => -intersections,
            }
        }
    }

    pub mod features {

        use crate::{
            game::{Game, rules::Player},
            pattern::explicit_sets::ExplicitSets,
        };

        pub fn discarded_sets_eval(game: &Game<ExplicitSets>) -> i32 {
            game.evaluator_state().discarded_sets_count() as i32
        }

        pub fn closeness_to_sets_eval(game: &Game<ExplicitSets>, maximizing_player: Player) -> i32 {
            let max_set_length = game.evaluator().max_set_length();
            let max_score = 1 << (max_set_length - 1);
            let set_statuses = game.evaluator_state();

            let mut score = 0;
            let player_sets = game.achievable_set_ids_for(maximizing_player.id());

            for set_id in player_sets {
                score += max_score
                    >> set_statuses
                        .get_set_status(&set_id)
                        .unwrap()
                        .positions_owned_count()
                        .unwrap_or(0);
            }

            score
        }

        pub fn owned_intersections_eval(
            game: &Game<ExplicitSets>,
            maximizing_player: Player,
        ) -> i32 {
            let claimed_pos = game.claimed_positions().keys();
            let winning_sets = game.evaluator();
            let set_statuses = game.evaluator_state();

            let max_set_length = winning_sets.max_set_length();
            let max_intersection_weight = 1 << max_set_length;
            let maximizing_player_achievable_sets: Vec<_> = game
                .achievable_set_ids_for(maximizing_player.id())
                .collect();

            let mut score = 0;

            for pos in claimed_pos {
                let mut intersection_score: i32 = 0;

                for set_id in &maximizing_player_achievable_sets {
                    let set = winning_sets.get_set(&set_id).unwrap();
                    if set.contains_pos(pos) {
                        intersection_score += max_intersection_weight
                            >> set_statuses
                                .get_set_status(set_id)
                                .unwrap()
                                .positions_owned_count()
                                .unwrap_or(0);
                    }
                }
                score += intersection_score.pow(2);
            }

            score
        }

        pub fn empty_intersections_eval(
            game: &Game<ExplicitSets>,
            maximizing_player: Player,
        ) -> i32 {
            let empty_positions = game.empty_positions();
            let winning_sets = game.evaluator();
            let set_statuses = game.evaluator_state();

            let max_set_length = winning_sets.max_set_length();
            let max_intersection_weight = 1 << max_set_length;
            let maximizing_player_achievable_sets: Vec<_> = game
                .achievable_set_ids_for(maximizing_player.id())
                .collect();

            let mut score = 0;

            for pos in empty_positions {
                let mut intersection_score: i32 = 0;

                for set_id in &maximizing_player_achievable_sets {
                    let set = winning_sets.get_set(&set_id).unwrap();
                    if set.contains_pos(pos) {
                        intersection_score += max_intersection_weight
                            >> set_statuses
                                .get_set_status(set_id)
                                .unwrap()
                                .positions_owned_count()
                                .unwrap_or(0);
                    }
                }
                score += intersection_score.pow(2);
            }

            score
        }
    }
}
