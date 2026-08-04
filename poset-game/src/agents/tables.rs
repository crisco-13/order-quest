use std::collections::HashMap;

use rand::{Rng, SeedableRng};

use crate::game::{
    board::Position,
    rules::{Player, PlayerId},
};

#[derive(Debug, Clone, Copy)]
pub enum Bound {
    Exact,
    Upper,
    Lower,
}

pub struct TTEntry {
    depth: usize,
    score: i32,
    bound: Bound,
    // As moves strictly alternate between players and there are no passes,
    // in any board state the current player is uniquely determined by looking
    // at the parity of claimed positions
    best_move: Option<Position>,
}

impl TTEntry {
    pub fn new(depth: usize, score: i32, bound: Bound, best_move: Option<Position>) -> Self {
        Self {
            depth,
            score,
            bound,
            best_move,
        }
    }

    pub fn depth(&self) -> usize {
        self.depth
    }

    pub fn score(&self) -> i32 {
        self.score
    }

    pub fn bound(&self) -> Bound {
        self.bound
    }

    pub fn best_move(&self) -> Option<Position> {
        self.best_move
    }
}

struct TranspositionTable(HashMap<u64, TTEntry>);

impl TranspositionTable {
    fn new() -> Self {
        Self(HashMap::new())
    }

    fn get(&self, hash: &u64) -> Option<&TTEntry> {
        self.0.get(hash)
    }

    fn record(&mut self, hash: u64, entry: TTEntry) {
        self.0.insert(hash, entry);
    }
}

struct ZobristTable {
    map: HashMap<(PlayerId, Position), u64>,
    prng: rand::rngs::SmallRng,
}

impl ZobristTable {
    fn new() -> Self {
        Self {
            map: HashMap::new(),
            prng: rand::rngs::SmallRng::seed_from_u64(0),
        }
    }

    fn value_for(&mut self, player_id: PlayerId, position: Position) -> u64 {
        *self
            .map
            .entry((player_id, position))
            .or_insert_with(|| self.prng.next_u64())
    }
}

pub struct EvaluationCache {
    transposition_table: TranspositionTable,
    zobrist_table: ZobristTable,
    current_hash: u64,
}

impl EvaluationCache {
    pub fn new() -> Self {
        Self {
            transposition_table: TranspositionTable::new(),
            zobrist_table: ZobristTable::new(),
            current_hash: 0,
        }
    }

    pub fn set_board_state(&mut self, claimed_pos: &HashMap<Position, Player>) {
        let mut hash = 0;
        for (&pos, pl) in claimed_pos.iter() {
            hash ^= self.zobrist_table.value_for(pl.id(), pos);
        }
        self.current_hash = hash;
    }

    pub fn apply_move(&mut self, player_id: PlayerId, position: Position) {
        self.current_hash ^= self.zobrist_table.value_for(player_id, position);
    }

    pub fn undo_move(&mut self, player_id: PlayerId, position: Position) {
        self.apply_move(player_id, position);
    }

    pub fn get_entry(&self) -> Option<&TTEntry> {
        self.transposition_table.get(&self.current_hash)
    }

    pub fn record(&mut self, entry: TTEntry) {
        self.transposition_table.record(self.current_hash, entry)
    }
}
