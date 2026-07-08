use rand::seq::IteratorRandom;

use crate::{
    agents::Agent,
    game::{Game, board::Position},
    pattern::PatternEvaluator,
};

pub struct RandomAgent;

impl<P> Agent<P> for RandomAgent
where
    P: PatternEvaluator + Clone,
    P::State: Clone,
{
    fn select_move(&mut self, game: &Game<P>) -> Position {
        let mut rng = rand::rng();
        *game
            .available_positions()
            .iter()
            .choose(&mut rng)
            .expect("There should be an available position if the game has not finished")
    }
}
