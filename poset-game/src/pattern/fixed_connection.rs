use std::collections::{HashMap, HashSet};

use petgraph::{
    graph::{NodeIndex, UnGraph},
    unionfind::UnionFind,
};
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::{
    game::{
        board::{BoardEvaluation, Position},
        rules::{Player, PlayerId},
    },
    pattern::PatternEvaluator,
};

#[derive(Debug, Error)]
pub enum FixedConnectionError {
    #[error("neither player has terminal nodes")]
    NoTerminalNodes,
    #[error("Player {0} has fewer than 2 terminal nodes")]
    NotEnoughTerminalNodes(PlayerId),
    #[error("terminal position {0} appears multiple times for Player {1}")]
    DuplicateTerminalInPlayer(Position, PlayerId),
    #[error("terminal position {0} is assigned to more than one player")]
    DuplicateTerminalAcrossPlayers(Position),
    #[error("terminal position {0} already exists as a board position")]
    TerminalOverlapsBoard(Position),
    #[error("edge ({0}, {1}) references a position not in the graph")]
    InvalidEdge(Position, Position),
    #[error("the connection graph is not connected")]
    DisconnectedGraph,
}

/// A struct that evaluates the ownership of a winning set via a connection of fixed virtual
/// positions.
#[derive(Debug, Clone)]
pub struct FixedConnection {
    graph: UnGraph<Position, ()>,
    node_indices: HashMap<Position, NodeIndex>,
    terminal_nodes: HashMap<PlayerId, HashSet<Position>>,
}

impl FixedConnection {
    pub fn terminal_nodes(&self) -> &'_ HashMap<PlayerId, HashSet<Position>> {
        &self.terminal_nodes
    }

    pub fn neighbor_edges(&self) -> Vec<[Position; 2]> {
        self.graph
            .edge_indices()
            .map(|e| {
                let (a, b) = self.graph.edge_endpoints(e).unwrap();
                [self.graph[a], self.graph[b]]
            })
            .collect()
    }
    /// Returns the number of positions including those in the `GameBoard` and the virtual
    /// positions associated to the terminal nodes.
    fn total_node_count(&self) -> usize {
        self.graph.node_count()
    }

    /// Returns the number of terminal nodes between all players.
    fn terminal_node_count(&self) -> usize {
        self.terminal_nodes.values().fold(0, |acc, v| acc + v.len())
    }

    /// Returns the number of positions of the associated `GameBoard`.
    fn board_position_count(&self) -> usize {
        self.total_node_count()
            .saturating_sub(self.terminal_node_count())
    }

    fn get_node_index(&self, pos: &Position) -> &NodeIndex {
        self.node_indices.get(pos).unwrap()
    }

    fn get_pos(&self, idx: NodeIndex) -> &Position {
        self.graph.node_weight(idx).unwrap()
    }

    fn pos_neighbors(&self, pos: &Position) -> impl Iterator<Item = NodeIndex> {
        let node = self.get_node_index(pos);
        self.graph.neighbors(*node)
    }

    /// Returns an iterator over the terminal sets associated to a player.
    ///
    /// **Panics** if the player has no associated terminal sets.
    fn terminal_nodes_of(&self, player_id: &PlayerId) -> &HashSet<Position> {
        self.terminal_nodes.get(player_id).unwrap()
    }
}

#[derive(Debug, Clone)]
pub struct FixedConnectionState {
    union_finds: HashMap<PlayerId, UnionFind<NodeIndex>>,
}

impl FixedConnectionState {
    /// Returns the union find associated to a player.
    fn player_union_find(&self, player_id: &PlayerId) -> Option<&UnionFind<NodeIndex>> {
        self.union_finds.get(player_id)
    }

    /// Returns the mutable union find associated to a player if any.
    fn player_union_find_mut(&mut self, player_id: &PlayerId) -> Option<&mut UnionFind<NodeIndex>> {
        self.union_finds.get_mut(player_id)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FixedConnectionConfig {
    terminal_nodes: HashMap<PlayerId, HashSet<Position>>,
    edges: Vec<[Position; 2]>,
}

impl FixedConnectionConfig {
    pub fn new(
        terminal_nodes: HashMap<PlayerId, HashSet<Position>>,
        edges: Vec<[Position; 2]>,
    ) -> Self {
        Self {
            terminal_nodes,
            edges,
        }
    }

    pub fn new_empty() -> Self {
        Self {
            terminal_nodes: HashMap::new(),
            edges: vec![],
        }
    }

    pub fn terminal_nodes(&self) -> &HashMap<PlayerId, HashSet<Position>> {
        &self.terminal_nodes
    }

    pub fn terminal_nodes_mut(&mut self) -> &mut HashMap<PlayerId, HashSet<Position>> {
        &mut self.terminal_nodes
    }

    pub fn edges(&self) -> &Vec<[Position; 2]> {
        &self.edges
    }

    pub fn push_edge(&mut self, a: Position, b: Position) {
        if a == b {
            return;
        }
        self.edges.push([a, b])
    }

    pub fn assign_terminal_node(&mut self, pos: Position, player_id: PlayerId) {
        if let Some(set) = self.terminal_nodes.get_mut(&player_id) {
            set.insert(pos);
        } else {
            self.terminal_nodes.insert(player_id, HashSet::new());
            self.terminal_nodes.get_mut(&player_id).unwrap().insert(pos);
        }
    }
}

impl Default for FixedConnectionConfig {
    fn default() -> Self {
        Self::new_empty()
    }
}

impl PatternEvaluator for FixedConnection {
    type State = FixedConnectionState;
    type Config = FixedConnectionConfig;
    type Error = FixedConnectionError;

    fn evaluate(
        &self,
        pos: Position,
        player: Player,
        claimed_pos: &HashMap<Position, Player>,
        state: &Self::State,
    ) -> BoardEvaluation {
        if claimed_pos.len() == self.board_position_count() {
            return BoardEvaluation::NoSetsRemain;
        }

        if !self.terminal_nodes.contains_key(&player.id()) {
            return BoardEvaluation::Ongoing;
        }

        let Some(union_find) = state.player_union_find(&player.id()) else {
            return BoardEvaluation::Ongoing;
        };

        let n_idx = *self.get_node_index(&pos);
        let pos_rep = union_find.find(n_idx);

        if self
            .terminal_nodes_of(&player.id())
            .iter()
            .map(|pos| *self.get_node_index(pos))
            .all(|n| union_find.equiv(pos_rep, n))
        {
            BoardEvaluation::SetCompleted { owner: player }
        } else {
            BoardEvaluation::Ongoing
        }
    }

    fn update_state(
        &self,
        pos: Position,
        player: Player,
        claimed_pos: &HashMap<Position, Player>,
        state: &mut Self::State,
    ) {
        let Some(union_find) = state.player_union_find_mut(&player.id()) else {
            return;
        };

        for n_idx in self.pos_neighbors(&pos) {
            let n_pos = self.get_pos(n_idx);
            if claimed_pos.get(n_pos) == Some(&player)
                || self.terminal_nodes_of(&player.id()).contains(n_pos)
            {
                union_find.union(*self.get_node_index(&pos), n_idx);
            }
        }
    }

    fn init_state(&self) -> Self::State {
        let mut union_finds = HashMap::new();

        for pl in self.terminal_nodes.keys() {
            let n_positions = self.total_node_count();
            let union_find = UnionFind::new(n_positions);

            union_finds.insert(*pl, union_find);
        }

        Self::State { union_finds }
    }

    fn build(
        config: Self::Config,
        poset: &crate::game::board::poset::Poset<Position>,
    ) -> Result<Self, Self::Error>
    where
        Self: Sized,
    {
        let (terminal_nodes, edges) = (config.terminal_nodes, config.edges);

        if terminal_nodes.is_empty() {
            return Err(FixedConnectionError::NoTerminalNodes);
        }

        for (player, nodes) in &terminal_nodes {
            if nodes.len() < 2 {
                return Err(FixedConnectionError::NotEnoughTerminalNodes(*player));
            }
        }

        for (player, nodes) in &terminal_nodes {
            let mut seen = HashSet::new();
            for pos in nodes {
                if !seen.insert(*pos) {
                    return Err(FixedConnectionError::DuplicateTerminalInPlayer(
                        *pos, *player,
                    ));
                }
            }
        }

        for pos in terminal_nodes.values().flat_map(|v| v.iter()) {
            if poset.contains_element(pos) {
                return Err(FixedConnectionError::TerminalOverlapsBoard(*pos));
            }
        }

        let mut all_terminals = HashSet::new();
        for pos in terminal_nodes.values().flat_map(|v| v.iter()) {
            if !all_terminals.insert(*pos) {
                return Err(FixedConnectionError::DuplicateTerminalAcrossPlayers(*pos));
            }
        }

        let mut graph = UnGraph::<Position, ()>::new_undirected();
        let mut node_indices = HashMap::new();

        for pos in poset.elements() {
            let idx = graph.add_node(*pos);
            node_indices.insert(*pos, idx);
        }

        for pos in &all_terminals {
            let idx = graph.add_node(*pos);
            node_indices.insert(*pos, idx);
        }

        for [a, b] in edges {
            let idx_a = node_indices
                .get(&a)
                .ok_or(FixedConnectionError::InvalidEdge(a, b))?;
            let idx_b = node_indices
                .get(&b)
                .ok_or(FixedConnectionError::InvalidEdge(a, b))?;
            graph.update_edge(*idx_a, *idx_b, ());
        }

        if petgraph::algo::connected_components(&graph) != 1 {
            return Err(FixedConnectionError::DisconnectedGraph);
        }

        Ok(FixedConnection {
            graph,
            node_indices,
            terminal_nodes,
        })
    }
}
