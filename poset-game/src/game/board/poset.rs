use std::{
    borrow::Cow,
    collections::{HashMap, VecDeque},
    hash::Hash,
};

use fixedbitset::FixedBitSet;
use petgraph::{
    graph::NodeIndex, prelude::StableDiGraph, unionfind::UnionFind, visit::NodeIndexable,
};
use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Errors returned when constructing a Poset from cover relations.
#[derive(Debug, Error)]
pub enum PosetError {
    #[error("cycle detected in provided covers")]
    CycleDetected,
    #[error("redundant path(s) detected (graph is not transitively reduced)")]
    RedundantPathDetected,
}

/// A [partially ordered set](https://en.wikipedia.org/wiki/Partially_ordered_set) (poset)
/// represented as the [transitive reduction](https://en.wikipedia.org/wiki/Transitive_reduction)
/// of its associated [directed acyclic graph](https://en.wikipedia.org/wiki/Directed_acyclic_graph) (DAG).
///
/// This struct maintains a poset via its cover relation. The covering graph is directed
/// such that an edge from `a` to `b` indicates that `a` is covered by `b` (i.e., `b > a` and
/// there is no element `c` such that `b > c > a`).
///
/// # Implementation Details
///
/// The poset utilizes multiple internal representations for efficiency:
/// - `cover_graph`: A directed graph storing the core topology of the cover relation.
/// - `node_indices`: A hash map for O(1) lookups of an element's graph index.
/// - `transitive_closure_cache`: An optional cache of the graph's transitive closure.
///
/// # Caching Strategy
///
/// To optimize relational queries, the poset can precompute its transitive closure via
/// [`Self::build_cache()`]. When the cache is active, methods like [`Self::compare`] and
/// [`Self::interval_size`] operate in O(1) time.
///
/// To guarantee correctness, any mutation to the poset (e.g., adding or removing elements
/// or covers) automatically clears the cache. Subsequent queries will safely fall back to
/// O(|V| + |E|) graph traversals until the cache is explicitly rebuilt.
///
/// # Generic Parameters
///
/// - `T`: The type of elements in the poset. Must be `Eq`, `Hash`, and `Clone` to support
///   hashing and duplicate detection.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(into = "PosetData<T>", try_from = "PosetData<T>")]
pub struct Poset<T: Eq + Hash + Clone> {
    cover_graph: StableDiGraph<T, ()>,
    node_indices: HashMap<T, NodeIndex>,
    transitive_closure_cache: Option<TransitiveClosure>,
}

impl<T: Eq + Hash + Clone> Poset<T> {
    /// Creates an empty `Poset` with no elements or cover relations.
    pub fn new() -> Self {
        Self {
            cover_graph: StableDiGraph::new(),
            node_indices: HashMap::new(),
            transitive_closure_cache: None,
        }
    }

    /// Returns the graph index of an element, if it exists in the poset.
    fn get_index(&self, element: &T) -> Option<NodeIndex> {
        self.node_indices.get(element).copied()
    }

    /// Returns a reference to the element at a given graph index, if it exists.
    fn get_element(&self, element_idx: &NodeIndex) -> Option<&T> {
        self.cover_graph.node_weight(*element_idx)
    }

    /// Adds an element to the poset.
    ///
    /// Returns `true` if the element was newly inserted, `false` if it already existed.
    ///
    /// *Note*: if a new element is inserted then the transitive closure cache will be cleared.
    pub fn add_element(&mut self, a: T) -> bool {
        self.get_or_add_element(a).1
    }

    /// Internal helper: returns the `NodeIndex` and `true` if it was newly added.
    fn get_or_add_element(&mut self, element: T) -> (NodeIndex, bool) {
        if let Some(idx) = self.get_index(&element) {
            (idx, false)
        } else {
            self.clear_cache();

            let idx = self.cover_graph.add_node(element.clone());
            self.node_indices.insert(element, idx);
            (idx, true)
        }
    }
    /// Adds a cover relation without validation.
    ///
    /// Adds an edge from `a` to `b` in the cover graph, indicating that `b` covers `a`.
    /// Both elements are added to the poset if not already present.
    ///
    /// *Note*: Calling this method will clear the transitive closure cache.  
    ///
    /// # Safety
    ///
    /// This method does not validate:
    /// - That the resulting graph remains acyclic (no circular dependencies).
    /// - That the resulting graph remains transitively reduced.
    ///
    /// Although breaking this invariants won't lead to memory unsafety, callers must
    /// ensure these invariants hold, or the poset may become malformed and other methods
    /// may produce incorrect results.
    pub fn add_cover_unchecked(&mut self, a: T, b: T) {
        self.clear_cache();

        let a_idx = self.get_or_add_element(a).0;
        let b_idx = self.get_or_add_element(b).0;
        self.cover_graph.update_edge(a_idx, b_idx, ());
    }

    /// Adds a cover relation with validation.
    ///
    /// Adds an edge from `a` to `b` in the cover graph, indicating that `b` covers `a`.
    /// Both elements are added to the poset if not already present. If the edge would
    /// cause an invalid poset, then removes it and returns an error.
    ///
    /// *Note*: if a cover relation is succesfully added, this method will clear the
    /// transitive closure cache.
    ///
    /// # Performance
    ///
    /// This method should be used when you need to assert that the poset resulting after
    /// adding an edge is still valid. The validation may be expensive, so if you are
    /// constructing a large poset or adding many covers at once you may rather use
    /// [`Poset::from_covers`], or [`Poset::add_cover_unchecked`] and validate after adding
    /// all the desired edges with [`Poset::is_valid`].
    ///
    /// # Errors
    ///
    /// This method returns an error if the added cover would cause a cycle in the underlying
    /// graph, or if it would cause that graph to no longer be transitively reduced.
    ///
    /// *Note*: if the cover would introduce a new element, the only way to fail validation
    /// is if `a == b`, in this case the element is not added and an error is returned.
    pub fn add_cover_checked(&mut self, a: T, b: T) -> Result<(), PosetError> {
        if a == b {
            return Err(PosetError::CycleDetected);
        }
        let a_idx = self.get_or_add_element(a).0;
        let b_idx = self.get_or_add_element(b).0;
        let e = self.cover_graph.update_edge(a_idx, b_idx, ());
        if !self.is_acyclic() {
            self.cover_graph.remove_edge(e);
            return Err(PosetError::CycleDetected);
        }
        if !self.is_transitively_reduced() {
            self.cover_graph.remove_edge(e);
            return Err(PosetError::RedundantPathDetected);
        }

        self.clear_cache();

        Ok(())
    }

    /// Removes an element and all its adjacent cover relations from the poset.
    ///
    /// Returns `true` if the element was found and removed, `false` if it did not exist.
    ///
    /// *Note*: if an element is removed then the transitive closure cache will be cleared.
    pub fn remove_element(&mut self, a: &T) -> bool {
        if let Some(idx) = self.get_index(a) {
            self.clear_cache();

            self.cover_graph.remove_node(idx);
            self.node_indices.remove(a);
            true
        } else {
            false
        }
    }

    /// Creates an empty `Poset` with pre-allocated capacity for elements and cover relations.
    ///
    /// This is useful for performance when the final size of the poset is known in advance,
    /// as it reduces reallocations during construction.
    pub fn with_capacity(n_elements: usize, n_covers: usize) -> Self {
        let cover_graph = StableDiGraph::with_capacity(n_elements, n_covers);
        let node_indices = HashMap::with_capacity(n_elements);

        Self {
            cover_graph,
            node_indices,
            transitive_closure_cache: None,
        }
    }

    /// Creates a poset from an iterator of cover relation pairs.
    ///
    /// Each pair `(a, b)` represents a cover relation where `b` covers `a`.
    ///
    /// # Panics
    ///
    /// In debug builds, panics if the resulting poset is invalid. In release builds,
    /// no validation is performed.
    ///
    /// # Safety
    ///
    /// Callers in release builds must ensure that the cover relations form a valid poset:
    ///
    /// - The cover graph must be acyclic.
    /// - The cover graph must be transitively reduced.
    ///
    /// If these invariants are violated in release builds, the poset may be malformed
    /// and methods may produce unexpected results.
    ///
    /// Use [`Poset::is_valid`] for explicit validation in release builds.
    pub fn from_covers_unchecked(iterator: impl IntoIterator<Item = (T, T)>) -> Self {
        let poset = iterator.into_iter().fold(Self::new(), |mut poset, (a, b)| {
            poset.add_cover_unchecked(a, b);
            poset
        });
        debug_assert!(
            poset.is_valid(),
            "Invalid poset structure created from covers"
        );
        poset
    }

    /// Creates a poset from an iterator of cover relation pairs.
    ///
    /// Each pair `(a, b)` represents a cover relation where `b` covers `a`.
    pub fn from_covers(iterator: impl IntoIterator<Item = (T, T)>) -> Result<Self, PosetError> {
        let poset = iterator.into_iter().fold(Self::new(), |mut poset, (a, b)| {
            poset.add_cover_unchecked(a, b);
            poset
        });
        if !poset.is_acyclic() {
            return Err(PosetError::CycleDetected);
        }
        if !poset.is_transitively_reduced() {
            return Err(PosetError::RedundantPathDetected);
        }
        Ok(poset)
    }

    /// Creates a poset from an iterator of isolated elements.
    ///
    /// The resulting poset contains all elements with no cover relations.
    pub fn from_elements(iterator: impl IntoIterator<Item = T>) -> Self {
        iterator.into_iter().fold(Self::new(), |mut poset, e| {
            poset.add_element(e);
            poset
        })
    }

    /// Computes and caches the transitive closure of the poset.
    ///
    /// This method precalculates the complete lower and upper sets for all elements using a
    /// topological sort. Once called, subsequent relational queries (`compare`, `lower_set`,
    /// `upper_set`, `interval_size`) will operate in O(1) time.
    ///
    /// # Performance
    ///
    /// The computation runs in O((|V| + |E|)·|V|) time and uses O(|V|²) memory space, where |V|
    /// is the active node count and |E| is the number of cover relations.
    ///
    /// Note that any structural mutation to the poset will automatically clear this cache.
    pub fn build_cache(&mut self) {
        let max_node_index = self.cover_graph.node_bound();
        let nodes: Vec<_> = self.cover_graph.node_indices().collect();

        let mut lower_sets = vec![FixedBitSet::with_capacity(max_node_index); max_node_index];
        let mut upper_sets = vec![FixedBitSet::with_capacity(max_node_index); max_node_index];

        let mut in_degrees = vec![0; max_node_index];
        for node in &nodes {
            in_degrees[node.index()] = self
                .cover_graph
                .neighbors_directed(*node, petgraph::Incoming)
                .count();
        }

        let mut queue: Vec<_> = nodes
            .iter()
            .filter(|n| in_degrees[n.index()] == 0)
            .copied()
            .collect();

        while let Some(node) = queue.pop() {
            lower_sets[node.index()].insert(node.index());

            let node_lower_set = lower_sets[node.index()].clone();

            for neighbor in self
                .cover_graph
                .neighbors_directed(node, petgraph::Outgoing)
            {
                lower_sets[neighbor.index()] |= &node_lower_set;

                in_degrees[neighbor.index()] -= 1;
                if in_degrees[neighbor.index()] == 0 {
                    queue.push(neighbor);
                }
            }
        }

        let mut out_degrees = vec![0; max_node_index];
        for node in nodes.iter() {
            out_degrees[node.index()] = self
                .cover_graph
                .neighbors_directed(*node, petgraph::Outgoing)
                .count();
        }

        let mut queue: Vec<_> = nodes
            .iter()
            .filter(|n| out_degrees[n.index()] == 0)
            .copied()
            .collect();

        while let Some(node) = queue.pop() {
            upper_sets[node.index()].insert(node.index());

            let node_upper_set = upper_sets[node.index()].clone();

            for neighbor in self
                .cover_graph
                .neighbors_directed(node, petgraph::Incoming)
            {
                upper_sets[neighbor.index()] |= &node_upper_set;

                out_degrees[neighbor.index()] -= 1;
                if out_degrees[neighbor.index()] == 0 {
                    queue.push(neighbor);
                }
            }
        }

        self.transitive_closure_cache = Some(TransitiveClosure {
            lower_sets,
            upper_sets,
        });
    }

    pub fn clear_cache(&mut self) {
        self.transitive_closure_cache = None;
    }

    /// Checks where the poset is the empty poset.
    pub fn is_empty(&self) -> bool {
        self.node_indices.is_empty()
    }

    /// Checks whether the poset is valid.
    ///
    /// A valid poset must satisfy:
    /// - The cover graph is acyclic (no circular dependencies).
    /// - The cover graph is transitively reduced (no redundant paths).
    ///
    /// Returns `true` if the poset is valid, `false` otherwise.
    pub fn is_valid(&self) -> bool {
        if !self.is_acyclic() {
            return false;
        }
        self.is_transitively_reduced()
    }

    /// Checks whether the cover graph is acyclic.
    fn is_acyclic(&self) -> bool {
        use petgraph::algo::is_cyclic_directed;
        !is_cyclic_directed(&self.cover_graph)
    }

    /// Checks whether the cover graph is transitively reduced.
    ///
    /// A DAG is transitively reduced if an edge from `a` to `b` is the only path from
    /// `a` to `b`.
    fn is_transitively_reduced(&self) -> bool {
        use petgraph::algo::has_path_connecting;

        let mut space = petgraph::algo::DfsSpace::new(&self.cover_graph);
        for a_idx in self.cover_graph.node_indices() {
            for b_idx in self.cover_graph.neighbors(a_idx) {
                for c_idx in self.cover_graph.neighbors(a_idx) {
                    if c_idx == b_idx {
                        continue;
                    }
                    if has_path_connecting(&self.cover_graph, c_idx, b_idx, Some(&mut space)) {
                        return false;
                    }
                }
            }
        }
        true
    }

    /// Checks whether an element is in the poset.
    ///
    /// Returns `true` if the element is in the poset, `false` otherwise.
    pub fn contains_element(&self, element: &T) -> bool {
        self.node_indices.contains_key(element)
    }

    /// Checks whether all elements in the given iterator are in the poset.
    ///
    /// Returns `true` if all elements are in the poset, `false` if any are missing.
    ///
    /// This method short-circuits: it returns `false` as soon as it encounters
    /// an element not in the poset, without checking the remaining elements.
    pub fn contains_all_elements<'a>(&'a self, elements: impl IntoIterator<Item = &'a T>) -> bool {
        elements.into_iter().all(|e| self.contains_element(e))
    }

    /// Returns an iterator over the minimal elements of the poset.
    ///
    /// A minimal element has no incoming edges in the cover graph (no predecessors).
    pub fn minimal_elements(&self) -> impl Iterator<Item = &T> {
        self.cover_graph.node_indices().filter_map(move |idx| {
            if self
                .cover_graph
                .neighbors_directed(idx, petgraph::Direction::Incoming)
                .next()
                .is_none()
            {
                self.get_element(&idx)
            } else {
                None
            }
        })
    }

    /// Returns the comparison between two elements `a` and `b` according to the partial order relation.
    ///
    /// Returns `Some(Ordering::Equal)` if `a = b`, `Some(Ordering::Greater)` if `a > b`, `Some(Ordering::Less)`
    /// if `a < b`, and `None` if `a` and `b` are in comparable. The latter includes the case when
    /// `a` or `b` are not in the poset.
    ///
    /// # Performance
    ///
    /// This operation is O(1) if the poset's cache has already been initialized, otherwise it is
    /// O(|V| + |E|) where |V| is the number of nodes and |E| the number of edges of the underlying
    /// poset's graph (poset elements and covers respectively). When using this method many times
    /// it is highly recommended first initializing  the cache with [`Self::build_cache()`].
    pub fn compare(&self, a: &T, b: &T) -> Option<std::cmp::Ordering> {
        if !self.contains_element(a) || !self.contains_element(b) {
            return None;
        }

        if a == b {
            return Some(std::cmp::Ordering::Equal);
        }

        let (a_index, b_index) = (self.node_indices[a], self.node_indices[b]);

        match &self.transitive_closure_cache {
            Some(cache) => {
                if cache.lower_sets[a_index.index()].contains(b_index.index()) {
                    Some(std::cmp::Ordering::Greater)
                } else if cache.lower_sets[b_index.index()].contains(a_index.index()) {
                    Some(std::cmp::Ordering::Less)
                } else {
                    None
                }
            }
            None => {
                let mut space = petgraph::algo::DfsSpace::new(&self.cover_graph);
                if petgraph::algo::has_path_connecting(
                    &self.cover_graph,
                    a_index,
                    b_index,
                    Some(&mut space),
                ) {
                    Some(std::cmp::Ordering::Less)
                } else if petgraph::algo::has_path_connecting(
                    &self.cover_graph,
                    b_index,
                    a_index,
                    Some(&mut space),
                ) {
                    Some(std::cmp::Ordering::Greater)
                } else {
                    None
                }
            }
        }
    }

    /// Returns an iterator over the set of elements covered by a given element.
    ///
    /// Specifically, returns all elements `b` such that `element` covers `b`.
    /// This represents the immediate predecesors of the element in the cover graph.
    ///
    /// Returns `Some(iterator)` yielding the elements immediately below `element` in the
    /// cover order, `None` if the element is not in the poset.
    pub fn covered_set(&self, element: &T) -> Option<impl Iterator<Item = &T>> {
        self.get_index(element).map(|element_idx| {
            self.cover_graph
                .neighbors_directed(element_idx, petgraph::Direction::Incoming)
                .filter_map(|idx| self.get_element(&idx))
        })
    }

    /// Returns an iterator over the set of elements that cover a given element.
    ///
    /// Specifically, returns all elements `b` such that `b` covers `element`.
    /// This represents the immediate succesors of the element in the cover graph.
    ///
    /// Returns `Some(iterator)` yielding the elements immediately above `element` in the
    /// cover order, or `None` if the element is not in the poset.
    pub fn cover_set(&self, element: &T) -> Option<impl Iterator<Item = &T>> {
        self.get_index(element).map(|element_idx| {
            self.cover_graph
                .neighbors_directed(element_idx, petgraph::Direction::Outgoing)
                .filter_map(|idx| self.get_element(&idx))
        })
    }

    /// Returns an iterator over the elements in the lower set of the given element.
    ///
    /// The lower set of `x` is the set of all elements `y` in the poset such that `y <= x`.
    /// Returns `None` if the element does not exist in the poset.
    ///
    /// # Performance
    ///
    /// Producing the underlying set is O(1), else O(|V| + |E|); iterating the result to
    /// completion costs O(k) additional, where k is the size of the lower set.
    pub fn lower_set(&self, element: &T) -> Option<impl Iterator<Item = &T> + '_> {
        let idx = self.get_index(element)?;
        let indices: Vec<usize> = self.lower_set_by_index(idx).ones().collect();
        Some(
            indices
                .into_iter()
                .filter_map(move |i| self.get_element(&NodeIndex::new(i))),
        )
    }

    /// Returns an iterator over the elements in the upper set of the given element.
    ///
    /// The upper set of `x` is the set of all elements `y` in the poset such that `y >= x`.
    /// Returns `None` if the element does not exist in the poset.
    ///
    /// # Performance
    ///
    /// Producing the underlying set is O(1), else O(|V| + |E|); iterating the result to
    /// completion costs O(k) additional, where k is the size of the upper set.
    pub fn upper_set(&self, element: &T) -> Option<impl Iterator<Item = &T>> {
        let idx = self.get_index(element)?;
        let indices: Vec<usize> = self.upper_set_by_index(idx).ones().collect();
        Some(
            indices
                .into_iter()
                .filter_map(move |i| self.get_element(&NodeIndex::new(i))),
        )
    }

    fn lower_set_bitset_ref(&self, element: &T) -> Option<Cow<'_, FixedBitSet>> {
        self.get_index(element)
            .map(|idx| self.lower_set_by_index(idx))
    }

    fn upper_set_bitset_ref(&self, element: &T) -> Option<Cow<'_, FixedBitSet>> {
        self.get_index(element)
            .map(|idx| self.upper_set_by_index(idx))
    }

    fn lower_set_by_index(&self, element_idx: NodeIndex) -> Cow<'_, FixedBitSet> {
        match &self.transitive_closure_cache {
            Some(cache) => Cow::Borrowed(&cache.lower_sets[element_idx.index()]),
            None => {
                let mut reachable = FixedBitSet::with_capacity(self.cover_graph.node_bound());
                let mut stack = vec![element_idx];
                while let Some(node) = stack.pop() {
                    if !reachable.contains(node.index()) {
                        reachable.insert(node.index());
                        for neighbor in self
                            .cover_graph
                            .neighbors_directed(node, petgraph::Incoming)
                        {
                            stack.push(neighbor);
                        }
                    }
                }
                Cow::Owned(reachable)
            }
        }
    }

    fn upper_set_by_index(&self, element_idx: NodeIndex) -> Cow<'_, FixedBitSet> {
        match &self.transitive_closure_cache {
            Some(cache) => Cow::Borrowed(&cache.upper_sets[element_idx.index()]),
            None => {
                let mut reachable = FixedBitSet::with_capacity(self.cover_graph.node_bound());
                let mut stack = vec![element_idx];
                while let Some(node) = stack.pop() {
                    if !reachable.contains(node.index()) {
                        reachable.insert(node.index());
                        for neighbor in self
                            .cover_graph
                            .neighbors_directed(node, petgraph::Outgoing)
                        {
                            stack.push(neighbor);
                        }
                    }
                }
                Cow::Owned(reachable)
            }
        }
    }

    /// Returns an iterator over all elements in the poset.
    ///
    /// The order of elements is arbitrary and may change between invocations.
    pub fn elements(&self) -> impl Iterator<Item = &T> {
        self.node_indices.keys()
    }

    /// Returns the number of elements in the poset.
    pub fn element_count(&self) -> usize {
        self.cover_graph.node_count()
    }

    /// Returns the size of the lower set of the given element.
    ///
    /// The lower set of `x` is the set of all elements `y` in the poset such that `y <= x`.
    /// Returns `None` if the element does not exist in the poset.
    ///
    /// # Performance
    ///
    /// O(1) if `build_cache` has been executed. Otherwise, falls back to a graph traversal
    /// taking O(|V| + |E|) time.
    pub fn lower_set_size(&self, element: &T) -> Option<usize> {
        self.lower_set_bitset_ref(element)
            .map(|fbs| fbs.count_ones(..))
    }

    /// Returns the size of the upper set of the given element.
    ///
    /// The upper set of `x` is the set of all elements `y` in the poset such that `y >= x`.
    /// Returns `None` if the element does not exist in the poset.
    ///
    /// # Performance
    ///
    /// O(1) if `build_cache` has been executed. Otherwise, falls back to a graph traversal
    /// taking O(|V| + |E|) time.
    pub fn upper_set_size(&self, element: &T) -> Option<usize> {
        self.upper_set_bitset_ref(element)
            .map(|fbs| fbs.count_ones(..))
    }

    /// Returns the number of elements in the interval `[a, b]`.
    ///
    /// The interval `[a, b]` is the set of elements `x` such that `a <= x <= b`. If `a = b`,
    /// the interval only contains `a` and the returned value is `Some(1)`; if `a` and `b` are
    /// not comparable, the interval is the empty set and the returned value is `Some(0)`; if
    /// either `a` or `b` are not in the poset the returned value is `None`.
    ///
    /// # Performance
    ///
    /// This operation is O(1) if the poset's cache has already been initialized, otherwise it is
    /// O(|V| + |E|) where |V| is the number of nodes and |E| the number of edges of the underlying
    /// poset's graph (poset elements and covers respectively). When using this method many times
    /// it is highly recommended first initializing the cache with [`Self::build_cache()`].
    pub fn interval_size(&self, a: &T, b: &T) -> Option<usize> {
        let a_idx = self.get_index(a)?;
        let b_idx = self.get_index(b)?;
        if a_idx == b_idx {
            return Some(1);
        }
        Some(
            self.upper_set_by_index(a_idx)
                .intersection(&self.lower_set_by_index(b_idx))
                .count(),
        )
    }

    /// Returns an iterator over all covers in the poset.
    ///
    /// The order of the covers is arbitrary and may change between invocations.
    pub fn covers(&self) -> impl Iterator<Item = (&T, &T)> {
        self.elements()
            .flat_map(|e| self.cover_set(e).unwrap().map(move |cover| (e, cover)))
    }

    fn connected_components_nodes(&self) -> Vec<Vec<NodeIndex>> {
        let mut components: Vec<Vec<NodeIndex>> = Vec::new();
        let mut node_sets = UnionFind::new(self.cover_graph.node_bound());

        for e in self.cover_graph.edge_indices() {
            let (a, b) = self.cover_graph.edge_endpoints(e).unwrap();
            node_sets.union(a, b);
        }

        let mut reps_seen: HashMap<NodeIndex, usize> = HashMap::new();

        for n in self.cover_graph.node_indices() {
            let nrep = node_sets.find(n);
            if let Some(rep_index) = reps_seen.get(&nrep) {
                components[*rep_index].push(n);
            } else {
                reps_seen.insert(nrep, components.len());
                components.push(vec![n]);
            }
        }

        components
    }

    fn component_layering(&self, component_nodes: &Vec<NodeIndex>) -> Layering<LayerNode<T>> {
        let mut in_degrees = HashMap::new();
        for &node in component_nodes {
            let d = self
                .cover_graph
                .neighbors_directed(node, petgraph::Direction::Incoming)
                .count();
            in_degrees.insert(node, d);
        }

        let mut layer_map = HashMap::new();
        let mut queue = VecDeque::new();
        for node in component_nodes {
            if in_degrees[node] == 0 {
                layer_map.insert(*node, 0);
                queue.push_back(*node);
            }
        }

        let mut layers = Vec::new();

        while let Some(node) = queue.pop_front() {
            let node_layer = layer_map[&node];

            if layers.len() <= node_layer {
                layers.resize_with(node_layer + 1, Vec::new);
            }
            let element = self
                .cover_graph
                .node_weight(node)
                .expect("node index should be valid")
                .to_owned();
            layers[node_layer].push(LayerNode::Real(element));

            for neighbor in self
                .cover_graph
                .neighbors_directed(node, petgraph::Direction::Outgoing)
            {
                let candidate = node_layer + 1;
                let entry = layer_map.entry(neighbor).or_insert(0);
                if *entry < candidate {
                    *entry = candidate;
                }

                let new_degree = in_degrees.get_mut(&neighbor).unwrap();
                *new_degree -= 1;
                if *new_degree == 0 {
                    queue.push_back(neighbor);
                }
            }
        }

        Layering { layers }
    }

    fn component_layering_graph(&self, component_nodes: &Vec<NodeIndex>) -> LayeringGraph<T> {
        let mut layering = self.component_layering(component_nodes);

        let mut layer_map: HashMap<T, usize> = HashMap::new();
        for (layer_idx, layer) in layering.layers.iter().enumerate() {
            for layer_node in layer.iter() {
                if let LayerNode::Real(node) = layer_node {
                    layer_map.insert(node.clone(), layer_idx);
                }
            }
        }

        let mut virtual_id_counter = 0;
        let mut successors: HashMap<LayerNode<T>, Vec<LayerNode<T>>> = HashMap::new();
        let mut predecessors: HashMap<LayerNode<T>, Vec<LayerNode<T>>> = HashMap::new();

        for &node_idx in component_nodes {
            let node = self.cover_graph[node_idx].clone();
            let node_layer = layer_map[&node];
            for succesor in self.cover_set(&node).unwrap() {
                let succesor_layer = layer_map[succesor];

                let from_node = LayerNode::Real(node.clone());
                let to_node = LayerNode::Real(succesor.clone());

                if succesor_layer > node_layer + 1 {
                    let mut current = from_node.clone();

                    for layer_idx in (node_layer + 1)..succesor_layer {
                        let virtual_node = LayerNode::<T>::Virtual(virtual_id_counter.into());
                        virtual_id_counter += 1;

                        layering.layers[layer_idx].push(virtual_node.clone());

                        successors
                            .entry(current.clone())
                            .or_default()
                            .push(virtual_node.clone());
                        predecessors
                            .entry(virtual_node.clone())
                            .or_default()
                            .push(current.clone());

                        current = virtual_node;
                    }

                    successors
                        .entry(current.clone())
                        .or_default()
                        .push(to_node.clone());
                    predecessors
                        .entry(to_node)
                        .or_default()
                        .push(current.clone());
                } else if succesor_layer == node_layer + 1 {
                    successors
                        .entry(from_node.clone())
                        .or_default()
                        .push(to_node.clone());
                    predecessors.entry(to_node).or_default().push(from_node);
                }
            }
        }

        LayeringGraph {
            layering,
            successors,
            predecessors,
        }
    }

    /// Computes a layered decomposition of the poset’s cover graph connected components.
    ///
    /// The cover graph is partitioned into connected components using undirected
    /// connectivity (i.e., edges are treated as undirected when forming components).
    ///
    /// For each component, nodes are assigned integer layer indices by repeatedly
    /// placing currently-zero-in-degree nodes into the next available layer
    /// (a longest-path layering from component sources).
    ///
    /// In addition to assigning integer layers, this constructs a `LayeringGraph`
    /// that represents the cover relations between consecutive layers:
    ///
    /// - For each cover edge `u -> v`, if `layer(v) == layer(u) + 1`, the edge
    ///   is represented directly.
    /// - If `layer(v) > layer(u) + 1`, the relation is “stretched” across the
    ///   intervening layers by inserting virtual nodes, so that edges only connect
    ///   adjacent layer indices.
    ///
    /// The resulting integer layering satisfies: for every cover edge `u -> v`,
    /// `layer(v) >= layer(u) + 1`, and among all valid assignments it yields the
    /// maximum possible layer indices.
    pub fn layering_graph(&self) -> Vec<LayeringGraph<T>> {
        let mut layering = Vec::new();

        let components = self.connected_components_nodes();

        for component in &components {
            layering.push(self.component_layering_graph(component));
        }

        layering
    }
}

impl<T: Eq + Hash + Clone> Default for Poset<T> {
    /// Creates an empty poset.
    ///
    /// Equivalent to [`Poset::new`].
    fn default() -> Self {
        Self::new()
    }
}

impl<T: Clone + Eq + Hash> TryFrom<PosetData<T>> for Poset<T> {
    type Error = PosetError;

    fn try_from(poset_data: PosetData<T>) -> Result<Self, Self::Error> {
        let mut poset = Poset::from_elements(poset_data.elements);
        for (a, b) in poset_data.cover_relations {
            poset.add_cover_unchecked(a, b);
        }
        if !poset.is_acyclic() {
            return Err(PosetError::CycleDetected);
        }
        if !poset.is_transitively_reduced() {
            return Err(PosetError::RedundantPathDetected);
        }
        Ok(poset)
    }
}

/// Stores the transitive closure of the poset as contiguous bitsets.
///
/// Providing O(1) indexed lookups, this struct prevents repeated graph traversals
/// when querying partial order relations.
#[derive(Debug, Clone)]
struct TransitiveClosure {
    /// Maps a `NodeIndex` to a bitset of all elements less than or equal to it.
    lower_sets: Vec<FixedBitSet>,
    /// Maps a `NodeIndex` to a bitset of all elements greater than or equal to it.
    upper_sets: Vec<FixedBitSet>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct VirtualId(usize);

impl From<usize> for VirtualId {
    fn from(value: usize) -> Self {
        Self(value)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum LayerNode<T> {
    Real(T),
    Virtual(VirtualId),
}

pub struct LayeringGraph<T: Eq + Hash + Clone> {
    layering: Layering<LayerNode<T>>,
    successors: HashMap<LayerNode<T>, Vec<LayerNode<T>>>,
    predecessors: HashMap<LayerNode<T>, Vec<LayerNode<T>>>,
}

impl<T: Eq + Hash + Clone> LayeringGraph<T> {
    pub fn layering(&self) -> &Layering<LayerNode<T>> {
        &self.layering
    }

    pub fn successors(&self) -> &HashMap<LayerNode<T>, Vec<LayerNode<T>>> {
        &self.successors
    }

    pub fn predecessors(&self) -> &HashMap<LayerNode<T>, Vec<LayerNode<T>>> {
        &self.predecessors
    }

    pub fn order_layering(&mut self, n_iterations: usize) {
        let mut best_order = self.layering.clone();
        let mut best_count = self.total_crossings_count();

        for i in 0..n_iterations {
            self.order_layer_sweep(i % 2 == 0);

            let count = self.total_crossings_count();
            if count < best_count {
                best_count = count;
                best_order = self.layering.clone();
            }
        }

        self.layering = best_order;
    }

    /// Order all layers sweeping from bottom to top or top to bottom.
    fn order_layer_sweep(&mut self, down_sweep: bool) {
        if down_sweep {
            for i in 0..self.layering.height() - 1 {
                let mut index_map = HashMap::with_capacity(self.layering.layers[i].len());
                for (i, e) in self.layering.layers[i].iter().enumerate() {
                    index_map.insert(e.clone(), i);
                }

                barycenter_sort(
                    &mut self.layering.layers[i + 1],
                    &self.successors,
                    &self.predecessors,
                    &index_map,
                    true,
                );
            }
        } else {
            for i in (1..self.layering.height()).rev() {
                let mut index_map = HashMap::with_capacity(self.layering.layers[i].len());
                for (i, e) in self.layering.layers[i].iter().enumerate() {
                    index_map.insert(e.clone(), i);
                }

                barycenter_sort(
                    &mut self.layering.layers[i - 1],
                    &self.successors,
                    &self.predecessors,
                    &index_map,
                    false,
                );
            }
        }
    }

    /// Count all edge crossings in the layering
    fn total_crossings_count(&self) -> u64 {
        let mut crossings = 0;
        for i in 0..self.layering.height() - 1 {
            crossings += layer_crossings_count(
                &self.layering.layers[i],
                &self.layering.layers[i + 1],
                self.predecessors(),
            )
        }
        crossings
    }
}

/// A layer decomposition of a poset’s cover graph connected component.
///
///  Instances of this type store an assignment of poset elements into integer
///  “layers” such that cover-graph edges go from lower layers to higher
///  layers (i.e., layers form a valid topological layering for that decomposition).
#[derive(Debug, Clone)]
pub struct Layering<T> {
    layers: Vec<Vec<T>>,
}

impl<T> Layering<T> {
    /// Returns the layers of this decomposition.
    ///
    /// `layers()[i]` contains the elements assigned to layer `i`.
    pub fn layers(&self) -> &Vec<Vec<T>> {
        &self.layers
    }

    /// Returns the number of layers.
    pub fn height(&self) -> usize {
        self.layers.len()
    }

    /// Returns an iterator over the sizes of each layer, in increasing layer index order.
    pub fn layer_sizes(&self) -> impl Iterator<Item = usize> + '_ {
        self.layers.iter().map(Vec::len)
    }

    /// Returns the maximum number of elements in any single computed layer.
    pub fn width_lower_bound(&self) -> usize {
        self.layer_sizes().max().unwrap_or(0)
    }
}

/// Sort a layer according to the barycenter heuristic
fn barycenter_sort<T: Eq + Hash + Clone>(
    evaluated_layer: &mut [LayerNode<T>],
    successors_map: &HashMap<LayerNode<T>, Vec<LayerNode<T>>>,
    predecessors_map: &HashMap<LayerNode<T>, Vec<LayerNode<T>>>,
    index_map: &HashMap<LayerNode<T>, usize>,
    fixed_is_below: bool,
) {
    let mut with_barycenters: Vec<(LayerNode<T>, f32)> = evaluated_layer
        .iter()
        .map(|e| {
            let positions: Vec<usize> = if fixed_is_below {
                match predecessors_map.get(e) {
                    Some(predecessors) => predecessors
                        .iter()
                        .filter_map(|n| index_map.get(n).copied())
                        .collect(),
                    None => Vec::new(),
                }
            } else {
                match successors_map.get(e) {
                    Some(successors) => successors
                        .iter()
                        .filter_map(|n| index_map.get(n).copied())
                        .collect(),
                    None => Vec::new(),
                }
            };

            let barycenter = if positions.is_empty() {
                f32::NAN
            } else {
                positions.iter().sum::<usize>() as f32 / positions.len() as f32
            };

            (e.clone(), barycenter)
        })
        .collect();

    with_barycenters.sort_unstable_by(|(_, a), (_, b)| a.total_cmp(b));

    for (slot, (element, _)) in evaluated_layer.iter_mut().zip(with_barycenters) {
        *slot = element;
    }
}

/// Count edge crossings between two layers
fn layer_crossings_count<T: Eq + Hash + Clone>(
    fixed_layer: &[LayerNode<T>],
    evaluated_layer: &[LayerNode<T>],
    predecessors_map: &HashMap<LayerNode<T>, Vec<LayerNode<T>>>,
) -> u64 {
    let mut index_map = HashMap::with_capacity(fixed_layer.len());
    for (i, e) in fixed_layer.iter().enumerate() {
        index_map.insert(e.clone(), i);
    }

    let mut covers_positions: Vec<usize> = Vec::new();

    for element in evaluated_layer {
        let mut positions: Vec<_> = predecessors_map[element]
            .iter()
            .filter_map(|n| index_map.get(n))
            .collect();

        positions.sort_unstable();

        covers_positions.extend(positions);
    }

    inversions_count(&mut covers_positions)
}

/// Count inversions of an array of indices with merge sort.
fn inversions_count(arr: &mut [usize]) -> u64 {
    let n = arr.len();
    if n <= 1 {
        return 0;
    }
    let mid = n / 2;
    let mut left = arr[..mid].to_vec();
    let mut right = arr[mid..].to_vec();

    let mut inv = inversions_count(&mut left) + inversions_count(&mut right);

    let mut i = 0;
    let mut j = 0;

    for k in 0..n {
        if i < left.len() && (j >= right.len() || left[i] <= right[j]) {
            arr[k] = left[i];
            i += 1;
        } else {
            arr[k] = right[j];
            j += 1;
            inv += (left.len() - i) as u64;
        }
    }

    inv
}

/// A canonical representation for a poset data structure.
#[derive(Serialize, Deserialize)]
struct PosetData<T> {
    elements: Vec<T>,
    cover_relations: Vec<(T, T)>,
}

impl<T: Clone + Eq + Hash> From<Poset<T>> for PosetData<T> {
    fn from(poset: Poset<T>) -> Self {
        let elements = poset.node_indices.into_keys().collect();
        let cover_relations = poset
            .cover_graph
            .edge_indices()
            .map(|e| {
                let (a, b) = poset.cover_graph.edge_endpoints(e).unwrap();
                (poset.cover_graph[a].clone(), poset.cover_graph[b].clone())
            })
            .collect();

        PosetData {
            elements,
            cover_relations,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Poset;

    #[test]
    fn empty_poset_is_valid() {
        let p: Poset<String> = Poset::new();
        assert!(p.is_valid());
    }

    #[test]
    fn single_element_is_valid() {
        let mut p = Poset::new();
        p.add_element("a".to_string());
        assert!(p.is_valid());
    }

    #[test]
    fn loop_is_invalid() {
        let mut p = Poset::new();
        p.add_element("a".to_string());
        p.add_cover_unchecked("a".to_string(), "a".to_string());
        assert!(!p.is_valid());
    }

    #[test]
    fn simple_chain_is_valid() {
        let mut p = Poset::new();
        p.add_cover_unchecked("a".to_string(), "b".to_string());
        p.add_cover_unchecked("b".to_string(), "c".to_string());
        assert!(p.is_valid());
    }

    #[test]
    fn cycle_is_invalid() {
        // a < b and b < a => cycle
        let mut p = Poset::new();
        p.add_cover_unchecked("a".to_string(), "b".to_string());
        p.add_cover_unchecked("b".to_string(), "a".to_string());
        assert!(!p.is_valid());
    }

    #[test]
    fn redundant_edge_makes_poset_not_transitively_reduced() {
        // a < b, b < c, and a < c (a->c is redundant)
        let mut p = Poset::new();
        p.add_cover_unchecked("a".to_string(), "b".to_string());
        p.add_cover_unchecked("b".to_string(), "c".to_string());
        p.add_cover_unchecked("a".to_string(), "c".to_string()); // redundant cover
        assert!(!p.is_valid());
    }

    #[test]
    #[should_panic]
    fn from_covers_unchecked_panics_on_invalid_poset_in_debug() {
        // from_covers performs a debug_assert(is_valid()) — this should panic in debug
        // when the cover relations are not a valid poset (redundant edge).
        let covers = vec![
            ("a".to_string(), "b".to_string()),
            ("b".to_string(), "c".to_string()),
            ("a".to_string(), "c".to_string()), // redundant
        ];
        // This line should panic under debug assertions.
        let _ = Poset::from_covers_unchecked(covers);
    }

    #[test]
    fn remove_element_updates_validity() {
        // Start with redundant edge, remove the redundant edge's source node and check validity may hold.
        let mut p = Poset::new();
        p.add_cover_unchecked("a".to_string(), "b".to_string());
        p.add_cover_unchecked("b".to_string(), "c".to_string());
        p.add_cover_unchecked("a".to_string(), "c".to_string()); // redundant
        assert!(!p.is_valid());

        // Remove the redundant relation by removing node "a" and re-adding a non-redundant structure
        assert!(p.remove_element(&"a".to_string()));
        // now only b < c remains
        assert!(p.is_valid());
    }
}

#[cfg(test)]
mod relational_query_tests {
    use super::*;
    use crate::game::board::Position;

    // ---- fixtures ----

    /// a < b < c
    fn chain_poset() -> Poset<char> {
        Poset::from_covers_unchecked([('a', 'b'), ('b', 'c')])
    }

    /// a < b, a < c, b < d, c < d — b and c are incomparable
    fn diamond_poset() -> Poset<char> {
        Poset::from_covers_unchecked([('a', 'b'), ('a', 'c'), ('b', 'd'), ('c', 'd')])
    }

    /// two disjoint chains: a < b, and x < y < z
    fn multi_component_poset() -> Poset<char> {
        Poset::from_covers_unchecked([('a', 'b'), ('x', 'y'), ('y', 'z')])
    }

    /// Production-shaped fixture rather than a hand-built one — exercises
    /// the gravity-constrained cover structure boards actually have.
    fn gravity_board_poset() -> Poset<Position> {
        let (poset, _winning_sets) = crate::examples::mnk::m_n_k_board_config(4, 4, 3, true);
        poset
    }

    fn set_contains<T: Eq + std::hash::Hash + Clone>(
        poset: &Poset<T>,
        set: &fixedbitset::FixedBitSet,
        element: &T,
    ) -> bool {
        poset
            .get_index(element)
            .is_some_and(|idx| set.contains(idx.index()))
    }

    // ---- harness ----

    /// Runs every relational query against `poset` once before `build_cache()`
    /// (forcing the DFS/stack fallback) and once after (hitting the cache),
    /// asserting the two agree for every pair in `elements`.
    fn assert_cache_matches_uncached<T>(poset: &mut Poset<T>, elements: &[T])
    where
        T: Eq + std::hash::Hash + Clone,
    {
        fn snapshot<T: Eq + std::hash::Hash + Clone>(
            poset: &Poset<T>,
            elements: &[T],
        ) -> (
            Vec<Option<std::cmp::Ordering>>,
            Vec<Option<usize>>,
            Vec<Option<fixedbitset::FixedBitSet>>,
            Vec<Option<fixedbitset::FixedBitSet>>,
            Vec<Option<usize>>,
            Vec<Option<usize>>,
        ) {
            let mut compares = Vec::new();
            let mut intervals = Vec::new();
            let mut lowers_bitset = Vec::new();
            let mut uppers_bitset = Vec::new();
            let mut lowers_size = Vec::new();
            let mut uppers_size = Vec::new();

            for a in elements {
                lowers_bitset.push(poset.lower_set_bitset_ref(a).map(Cow::into_owned));
                uppers_bitset.push(poset.upper_set_bitset_ref(a).map(Cow::into_owned));
                lowers_size.push(poset.lower_set_size(a));
                uppers_size.push(poset.upper_set_size(a));
                for b in elements {
                    compares.push(poset.compare(a, b));
                    intervals.push(poset.interval_size(a, b));
                }
            }

            (
                compares,
                intervals,
                lowers_bitset,
                uppers_bitset,
                lowers_size,
                uppers_size,
            )
        }

        let before = snapshot(poset, elements);
        poset.build_cache();
        let after = snapshot(poset, elements);

        assert_eq!(before.0, after.0, "compare() diverged after build_cache()");
        assert_eq!(
            before.1, after.1,
            "interval_size() diverged after build_cache()"
        );
        assert_eq!(
            before.2, after.2,
            "lower_set_bitset_ref() diverged after build_cache()"
        );
        assert_eq!(
            before.3, after.3,
            "upper_set_bitset_ref() diverged after build_cache()"
        );
        assert_eq!(
            before.4, after.4,
            "lower_set_size() diverged after build_cache()"
        );
        assert_eq!(
            before.5, after.5,
            "upper_set_size() diverged after build_cache()"
        );
    }

    // ================================================================
    // Oracle: cached results must match the uncached fallback exactly.
    // ================================================================
    mod oracle {
        use super::*;

        #[test]
        fn chain_cache_matches_uncached() {
            let mut p = chain_poset();
            assert_cache_matches_uncached(&mut p, &['a', 'b', 'c']);
        }

        #[test]
        fn diamond_cache_matches_uncached() {
            let mut p = diamond_poset();
            assert_cache_matches_uncached(&mut p, &['a', 'b', 'c', 'd']);
        }

        #[test]
        fn multi_component_cache_matches_uncached() {
            let mut p = multi_component_poset();
            assert_cache_matches_uncached(&mut p, &['a', 'b', 'x', 'y', 'z']);
        }

        #[test]
        fn gravity_board_cache_matches_uncached() {
            let mut p = gravity_board_poset();
            let elements: Vec<Position> = p.elements().copied().collect();
            assert_cache_matches_uncached(&mut p, &elements);
        }
    }

    // ================================================================
    // Hand-verified: expected values worked out independently on the
    // diamond, which is small enough to check by hand.
    // ================================================================
    mod hand_verified {
        use super::*;

        #[test]
        fn diamond_compare_and_interval() {
            let mut p = diamond_poset();
            p.build_cache();

            // b and c: same rank, no path either direction.
            assert_eq!(p.compare(&'b', &'c'), None);

            // [a, d] spans the whole diamond.
            assert_eq!(p.interval_size(&'a', &'d'), Some(4));

            // [b, c]: incomparable endpoints, empty interval.
            assert_eq!(p.interval_size(&'b', &'c'), Some(0));

            let lower_d = p.lower_set_bitset_ref(&'d').unwrap();
            assert!(set_contains(&p, &lower_d, &'a'));
        }
    }

    // ================================================================
    // Properties: invariants that should hold regardless of poset shape.
    // ================================================================
    mod properties {
        use super::*;

        #[test]
        fn compare_is_reflexive() {
            let mut p = diamond_poset();
            p.build_cache();
            for e in ['a', 'b', 'c', 'd'] {
                assert_eq!(p.compare(&e, &e), Some(std::cmp::Ordering::Equal));
            }
        }

        #[test]
        fn compare_is_antisymmetric() {
            let mut p = diamond_poset();
            p.build_cache();
            for a in ['a', 'b', 'c', 'd'] {
                for b in ['a', 'b', 'c', 'd'] {
                    if p.compare(&a, &b) == Some(std::cmp::Ordering::Greater) {
                        assert_eq!(p.compare(&b, &a), Some(std::cmp::Ordering::Less))
                    }
                }
            }
        }

        #[test]
        fn incomparable_pairs_have_empty_interval() {
            let mut p = diamond_poset();
            p.build_cache();
            for a in ['a', 'b', 'c', 'd'] {
                for b in ['a', 'b', 'c', 'd'] {
                    if p.compare(&a, &b).is_none() {
                        assert_eq!(p.interval_size(&a, &b), Some(0));
                    }
                }
            }
        }
    }

    // ================================================================
    // Cache invalidation: every real mutation must clear the cache.
    // ================================================================
    mod cache_invalidation {
        use super::*;

        fn cached_diamond() -> Poset<char> {
            let mut p = diamond_poset();
            p.build_cache();
            assert!(
                p.transitive_closure_cache.is_some(),
                "precondition: cache should be built"
            );
            p
        }

        #[test]
        fn add_element_clears_cache() {
            let mut p = cached_diamond();
            p.add_element('e');
            assert!(p.transitive_closure_cache.is_none());
        }

        #[test]
        fn add_cover_unchecked_clears_cache() {
            let mut p = cached_diamond();
            p.add_cover_unchecked('a', 'b');
            assert!(p.transitive_closure_cache.is_none());
        }

        #[test]
        fn add_cover_checked_success_clears_cache() {
            let mut p = cached_diamond();
            let _ = p.add_cover_checked('a', 'b');
            assert!(p.transitive_closure_cache.is_none());
        }

        #[test]
        fn remove_element_clears_cache() {
            let mut p = cached_diamond();
            p.add_element('e');
            p.remove_element(&'e');
            assert!(p.transitive_closure_cache.is_none());
        }

        #[test]
        fn failed_add_cover_checked_does_not_invalidate_cache() {
            let mut p = diamond_poset();
            p.build_cache();
            let result = p.add_cover_checked('a', 'd'); // redundant cover
            assert!(result.is_err());
            assert!(p.transitive_closure_cache.is_some());
        }
    }
}
