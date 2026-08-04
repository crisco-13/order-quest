use crate::{
    game::{Game, GameError, GameResult, Move, MoveSequence, board::Position, rules::Player},
    pattern::PatternEvaluator,
};

pub mod heuristics;
pub mod minimax;
pub mod random;
pub mod tables;

/// An AI agent that can choose a move in a given game state.
///
/// # Type parameters
///
/// * `P` – The pattern evaluator used by the game.  Must be `Clone` and its
///   `State` must be `Clone` to comply with [`Game`] constraints.
pub trait Agent<P>
where
    P: PatternEvaluator + Clone,
    P::State: Clone,
{
    /// Selects a position to play from the available legal moves.
    ///
    /// This method may mutate the agent’s internal state (e.g., update
    /// search statistics).  It must not modify `game`.
    fn select_move(&mut self, game: &Game<P>) -> Position;
}

/// A heuristic that evaluates a game state from the perspective of the
/// *maximizing* player.
///
/// Implementations should return a score where:
/// - A large positive value indicates the state is favourable for the
///   maximizing player.
/// - A large negative value indicates the state is favourable for the
///   opponent.
/// - Zero indicates a neutral or drawn position.
pub trait Heuristic<P>
where
    P: PatternEvaluator + Clone,
    P::State: Clone,
{
    // Evaluates the board state from the perspective of the maximizing player.
    //
    // Returns a positive score if the state is good for them, negative if bad.
    fn evaluate(&self, game: &Game<P>, maximizing_player: Player) -> i32;

    // Fast, cheap proxy score for move ordering. Higher is evaluated first.
    fn score_move_for_ordering(
        &self,
        _game: &Game<P>,
        _pos: &Position,
        _current_player: &Player,
    ) -> i32 {
        0
    }
}

/// Runs a complete game between two agents and returns the result together
/// with the full move history.
///
/// The function alternates turns: agent `a` plays as `players[0]`, agent `b`
/// plays as `players[1]`.  The game is mutated in-place.
///
/// # Errors
///
/// Returns [`GameError`] if any move application fails (e.g., if an agent
/// selects an illegal position, though well-behaved agents should not).
///
/// # Panics
///
/// Panics if the game ends but no result is set (should never happen in a
/// correctly implemented [`Game`]).
pub fn agents_match<P, A, B>(
    a: &mut A,
    b: &mut B,
    game: &mut Game<P>,
) -> Result<(GameResult, MoveSequence), GameError>
where
    A: Agent<P>,
    B: Agent<P>,
    P: PatternEvaluator + Clone,
    P::State: Clone,
{
    let mut move_history = MoveSequence::new();
    let players = *game.players();

    while game.result().is_none() {
        let current_player = game
            .current_player()
            .expect("There should be a current player if game is not over");

        let chosen_pos = if current_player == players[0] {
            a.select_move(game)
        } else {
            b.select_move(game)
        };

        let m = Move::new(current_player, chosen_pos);
        game.apply_move(m)?;
        move_history.push_move(m);
    }

    Ok((
        game.result()
            .expect("game should be finished when the loop is done"),
        move_history,
    ))
}

#[cfg(test)]
mod tests {
    use crate::{
        agents::{agents_match, random::RandomAgent},
        examples::mnk::m_n_k_strong,
    };

    #[test]
    fn random_agents_match_should_finish() {
        let mut a = RandomAgent;
        let mut b = RandomAgent;
        let mut game = m_n_k_strong(7, 6, 4, true);

        let match_end = agents_match(&mut a, &mut b, &mut game);

        assert!(match_end.is_ok());
    }
}
