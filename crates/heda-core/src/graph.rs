//! The node tree, indexed the way `src/lib/db/queries/snapshot.ts` indexes it:
//! nodes in insertion order, and each parent's children sorted by circuit number
//! (ties keep insertion order, as Array.prototype.sort is stable).

use crate::model::Node;
use std::collections::{BTreeMap, HashMap, HashSet};

#[derive(Debug, Default, Clone)]
pub struct Graph {
    nodes: HashMap<String, Node>,
    /// Insertion order: an update keeps a node's place, a re-insert goes last.
    order: HashMap<String, u64>,
    /// The same insertion order indexed for `ids_in_order`, kept incrementally so a
    /// snapshot does not sort every node.
    by_order: BTreeMap<u64, String>,
    next_order: u64,
    children: HashMap<String, Vec<String>>,
    /// The roots in insertion order, so `root()` is O(1) and root changes are
    /// incremental instead of scanning every node on each edit.
    roots: BTreeMap<u64, String>,
    /// The first root in insertion order, kept here so `root()` is O(1): the schedule
    /// pass asks for it once per node, and a scan per node is quadratic.
    root: Option<String>,
    /// Load nodes (`load_data` without `panel_data`), kept incrementally so the
    /// schedule's single-dwelling and service-minimum checks do not walk the tree per
    /// row or per edit.
    loads: HashSet<String>,
}

impl Graph {
    pub fn new(nodes: Vec<Node>) -> Self {
        let mut graph = Graph::default();
        for node in nodes {
            let id = node.id.clone();
            let order = graph.next_order;
            graph.next_order += 1;
            if let Some(old_order) = graph.order.insert(id.clone(), order) {
                graph.by_order.remove(&old_order);
                if let Some(old) = graph.nodes.get(&id) {
                    if old.node_type == "root" {
                        graph.roots.remove(&old_order);
                    }
                    if is_load(old) {
                        graph.loads.remove(&id);
                    }
                }
            }
            graph.by_order.insert(order, id.clone());
            if node.node_type == "root" {
                graph.roots.insert(order, id.clone());
            }
            if is_load(&node) {
                graph.loads.insert(id.clone());
            }
            graph.nodes.insert(id, node);
        }
        graph.root = graph.roots.values().next().cloned();
        graph.index_children();
        graph
    }

    pub fn get(&self, id: &str) -> Option<&Node> {
        self.nodes.get(id)
    }

    pub fn len(&self) -> usize {
        self.nodes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }

    /// Every node id in insertion order.
    pub fn ids_in_order(&self) -> Vec<&str> {
        self.by_order.values().map(String::as_str).collect()
    }

    /// The first root in insertion order.
    pub fn root(&self) -> Option<&Node> {
        self.root.as_deref().and_then(|id| self.nodes.get(id))
    }

    /// Every load node (`load_data` without `panel_data`), in no particular order.
    pub fn loads(&self) -> impl Iterator<Item = &Node> + '_ {
        self.loads.iter().filter_map(|id| self.nodes.get(id))
    }

    pub fn children<'a>(
        &'a self,
        parent_id: &str,
    ) -> impl DoubleEndedIterator<Item = &'a Node> + 'a {
        self.children
            .get(parent_id)
            .into_iter()
            .flatten()
            .map(|id| &self.nodes[id])
    }

    /// Ids of `id` and every ancestor, nearest first. Bounded by the node count, so a
    /// looping parent chain in a tampered file cannot spin forever.
    pub fn ancestors_and_self(&self, id: &str) -> Vec<String> {
        self.ancestors_and_self_all(&[id.to_owned()])
    }

    /// Every id and ancestor of `ids`, nearest first per chain, stopping where another
    /// chain was already walked. One edit touching many nodes shares the ancestor walk
    /// instead of repeating it up to the root for each node.
    pub fn ancestors_and_self_all(&self, ids: &[String]) -> Vec<String> {
        let mut chain = Vec::new();
        let mut seen = HashSet::new();
        for id in ids {
            let mut current = Some(id.as_str());
            while let Some(id) = current {
                if !seen.insert(id) {
                    break;
                }
                chain.push(id.to_owned());
                current = self
                    .nodes
                    .get(id)
                    .and_then(|node| node.parent_id.as_deref());
            }
        }
        chain
    }

    /// Inserts or replaces nodes. An edit or an added node updates only its parent's
    /// child list, and only when the change can affect that list's order (a new node,
    /// or a changed circuit number). A single move between anchored parents re-links
    /// just the old and new parents' lists; interacting moves and moves that loop a
    /// chain fall back to rebuilding the whole index.
    pub fn upsert(&mut self, nodes: Vec<Node>) {
        if nodes.is_empty() {
            return;
        }
        let mut moved_count = 0usize;
        let mut moved_id: Option<String> = None;
        let mut moved_old_parent: Option<String> = None;
        let mut moved_was_anchored = false;
        let mut added = Vec::new();
        let mut dirty_parents: HashSet<String> = HashSet::new();
        for node in nodes {
            let id = node.id.clone();
            match self.nodes.get(&id).map(|old| {
                (
                    old.node_type.clone(),
                    old.parent_id.clone(),
                    old.circuit_number,
                    is_load(old),
                )
            }) {
                Some((old_type, old_parent, old_circuit, old_load)) => {
                    if old_parent != node.parent_id {
                        moved_count += 1;
                        if moved_count == 1 {
                            moved_id = Some(id.clone());
                            moved_old_parent = old_parent.clone();
                            moved_was_anchored = self.is_anchored(&id, &mut HashMap::new());
                        }
                    } else if old_circuit != node.circuit_number {
                        // Only a circuit change reorders a list; a patch that touches
                        // nothing order-relevant leaves its parent's list alone.
                        if let Some(parent) = parent_of(&node) {
                            if self
                                .children
                                .get(parent)
                                .is_some_and(|list| list.iter().any(|child| child == &id))
                            {
                                dirty_parents.insert(parent.to_owned());
                            }
                        }
                    }
                    let order = self.order[&id];
                    let is_root = node.node_type == "root";
                    let was_root = old_type == "root";
                    if was_root && !is_root {
                        self.roots.remove(&order);
                        if self.root.as_deref() == Some(id.as_str()) {
                            self.root = self.roots.values().next().cloned();
                        }
                    } else if !was_root && is_root {
                        self.roots.insert(order, id.clone());
                        let earlier = match self.root.as_deref() {
                            Some(current) => order < self.order[current],
                            None => true,
                        };
                        if earlier {
                            self.root = Some(id.clone());
                        }
                    }
                    let new_load = is_load(&node);
                    if old_load != new_load {
                        if new_load {
                            self.loads.insert(id.clone());
                        } else {
                            self.loads.remove(&id);
                        }
                    }
                }
                None => {
                    let order = self.next_order;
                    self.next_order += 1;
                    self.order.insert(id.clone(), order);
                    self.by_order.insert(order, id.clone());
                    if node.node_type == "root" {
                        self.roots.insert(order, id.clone());
                        if self.root.is_none() {
                            self.root = Some(id.clone());
                        }
                    }
                    if is_load(&node) {
                        self.loads.insert(id.clone());
                    }
                    added.push(id.clone());
                }
            }
            self.nodes.insert(id, node);
        }
        if moved_count > 0 {
            // One anchored move whose new chain stays anchored: only the moved node's
            // entry in its old/new parents' lists changes (its subtree's lists do
            // not), so re-link those two lists instead of rebuilding every list.
            // Anything interacting or loop-forming rebuilds, as before.
            let fast = moved_count == 1
                && moved_was_anchored
                && moved_id.as_ref().is_some_and(|mid| {
                    let new_parent = self.nodes.get(mid).and_then(parent_of).map(str::to_owned);
                    self.chain_ends_without(new_parent.as_deref(), mid)
                        && match &moved_old_parent {
                            None => true,
                            Some(old) => self
                                .children
                                .get(old)
                                .is_some_and(|list| list.iter().any(|child| child == mid)),
                        }
                });
            if !fast {
                return self.index_children();
            }
            let mid = moved_id.expect("one moved node");
            if let Some(old) = &moved_old_parent {
                if let Some(list) = self.children.get_mut(old) {
                    if let Some(position) = list.iter().position(|child| child == &mid) {
                        list.remove(position);
                    }
                }
            }
            if let Some(new_parent) = self.nodes.get(&mid).and_then(parent_of).map(str::to_owned) {
                self.insert_child_sorted(&new_parent, &mid);
            }
        }
        let mut anchored = HashMap::new();
        let mut links: HashMap<String, Vec<String>> = HashMap::new();
        for id in &added {
            if let Some(parent) = parent_of(&self.nodes[id]) {
                if self.is_anchored(id, &mut anchored) {
                    links.entry(parent.to_owned()).or_default().push(id.clone());
                }
            }
        }
        for (parent, ids) in links {
            dirty_parents.remove(&parent);
            if ids.len() == 1 {
                // One addition: binary-insert it (the common add-one-circuit edit)
                // instead of re-sorting the parent's whole list.
                self.insert_child_sorted(&parent, &ids[0]);
            } else {
                self.children.entry(parent.clone()).or_default().extend(ids);
                self.sort_children(&parent);
            }
        }
        for parent in dirty_parents {
            self.sort_children(&parent);
        }
    }

    /// Whether the parent chain from `start` (inclusive) ends without passing through
    /// `forbidden` or repeating a node.
    fn chain_ends_without(&self, start: Option<&str>, forbidden: &str) -> bool {
        let mut seen = HashSet::new();
        let mut current = start;
        while let Some(id) = current {
            if id == forbidden || !seen.insert(id) {
                return false;
            }
            let Some(node) = self.nodes.get(id) else {
                return true;
            };
            current = node
                .parent_id
                .as_deref()
                .filter(|parent| !parent.is_empty());
        }
        true
    }

    /// Inserts `id` into `parent`'s child list at its sorted place (the same
    /// `(circuit_number, insertion order)` key `sort_children` uses).
    fn insert_child_sorted(&mut self, parent: &str, id: &str) {
        let (circuit, order) = (self.nodes[id].circuit_number.unwrap_or(0.0), self.order[id]);
        let list = self.children.entry(parent.to_owned()).or_default();
        let position = list.partition_point(|existing| {
            let other = self.nodes[existing].circuit_number.unwrap_or(0.0);
            match other
                .partial_cmp(&circuit)
                .unwrap_or(std::cmp::Ordering::Equal)
            {
                std::cmp::Ordering::Less => true,
                std::cmp::Ordering::Greater => false,
                std::cmp::Ordering::Equal => self.order[existing] < order,
            }
        });
        list.insert(position, id.to_owned());
    }

    pub fn remove(&mut self, ids: &[String]) {
        if ids.is_empty() {
            return;
        }
        let mut removed: HashSet<&str> = HashSet::new();
        let mut parents: HashMap<String, usize> = HashMap::new();
        for id in ids {
            if !removed.insert(id.as_str()) {
                continue;
            }
            let order = self.order.remove(id);
            let Some(node) = self.nodes.remove(id) else {
                if let Some(order) = order {
                    self.by_order.remove(&order);
                    self.roots.remove(&order);
                }
                continue;
            };
            if let Some(order) = order {
                self.by_order.remove(&order);
                if node.node_type == "root" {
                    self.roots.remove(&order);
                    if self.root.as_deref() == Some(id.as_str()) {
                        self.root = self.roots.values().next().cloned();
                    }
                }
            }
            if is_load(&node) {
                self.loads.remove(id);
            }
            if let Some(parent) = parent_of(&node) {
                *parents.entry(parent.to_owned()).or_default() += 1;
            }
        }
        // Removing them from their parents' lists in one pass keeps each touched list
        // scanned once. A removed node absent from its parent's list sat on a loop, whose
        // other nodes may now be anchored, so the index is rebuilt.
        let mut unlinked = false;
        for (parent, expected) in parents {
            let removed_here = match self.children.get_mut(&parent) {
                Some(list) => {
                    let before = list.len();
                    list.retain(|id| !removed.contains(id.as_str()));
                    before - list.len()
                }
                None => 0,
            };
            unlinked |= removed_here != expected;
        }
        if unlinked {
            self.index_children();
        }
    }

    fn sort_children(&mut self, parent: &str) {
        let Some(mut ids) = self.children.remove(parent) else {
            return;
        };
        let mut keyed: Vec<(f64, u64, String)> = ids
            .drain(..)
            .map(|id| {
                let circuit = self.nodes[&id].circuit_number.unwrap_or(0.0);
                (circuit, self.order[&id], id)
            })
            .collect();
        keyed.sort_by(|a, b| {
            a.0.partial_cmp(&b.0)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then(a.1.cmp(&b.1))
        });
        self.children.insert(
            parent.to_owned(),
            keyed.into_iter().map(|(_, _, id)| id).collect(),
        );
    }

    fn index_children(&mut self) {
        // A tampered file can loop a parent chain; nodes on or below a loop stay
        // unlinked, so no calculation can recurse forever.
        let mut anchored: HashMap<&str, bool> = HashMap::new();
        let mut children: HashMap<String, Vec<String>> = HashMap::new();
        for node in self.nodes.values() {
            if let Some(parent_id) = parent_of(node) {
                if !self.is_anchored(&node.id, &mut anchored) {
                    continue;
                }
                children
                    .entry(parent_id.to_owned())
                    .or_default()
                    .push(node.id.clone());
            }
        }
        self.children = children;
        let parents: Vec<String> = self.children.keys().cloned().collect();
        for parent in parents {
            self.sort_children(&parent);
        }
    }

    /// Whether the parent chain above `id` ends (at a node without a parent, or a
    /// missing one) instead of looping. Answers are memoized in `known`.
    fn is_anchored<'a>(&'a self, id: &'a str, known: &mut HashMap<&'a str, bool>) -> bool {
        let mut chain: Vec<&str> = Vec::new();
        let mut in_chain: HashSet<&str> = HashSet::new();
        let mut current = Some(id);
        let answer = loop {
            let Some(id) = current else { break true };
            if let Some(&answer) = known.get(id) {
                break answer;
            }
            if !in_chain.insert(id) {
                break false;
            }
            chain.push(id);
            current = self
                .nodes
                .get(id)
                .and_then(|node| node.parent_id.as_deref())
                .filter(|parent| !parent.is_empty() && self.nodes.contains_key(*parent));
        };
        for id in chain {
            known.insert(id, answer);
        }
        answer
    }

    /// Every node below the root, each before its subtree, children in order.
    pub fn preorder(&self, root: &Node) -> Vec<&Node> {
        self.preorder_iter(root).collect()
    }

    /// The same preorder, lazily: a consumer that stops after the first few nodes
    /// (the service-minimum count, the A3 load scan) does not pay for the whole
    /// subtree vec.
    pub fn preorder_iter<'a>(&'a self, root: &Node) -> impl Iterator<Item = &'a Node> + 'a {
        let graph = self;
        let mut stack: Vec<&Node> = graph.children(&root.id).rev().collect();
        std::iter::from_fn(move || {
            let node = stack.pop()?;
            stack.extend(graph.children(&node.id).rev());
            Some(node)
        })
    }
}

fn parent_of(node: &Node) -> Option<&str> {
    node.parent_id.as_deref().filter(|id| !id.is_empty())
}

fn is_load(node: &Node) -> bool {
    node.load_data.is_some() && node.panel_data.is_none()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn node(id: &str, node_type: &str) -> Node {
        serde_json::from_value(json!({ "id": id, "node_type": node_type })).unwrap()
    }

    fn root_id(graph: &Graph) -> Option<&str> {
        graph.root().map(|root| root.id.as_str())
    }

    #[test]
    fn root_is_the_first_root_in_insertion_order() {
        let graph = Graph::new(vec![
            node("child", "panel"),
            node("root-b", "root"),
            node("root-a", "root"),
        ]);
        assert_eq!(root_id(&graph), Some("root-b"));
    }

    #[test]
    fn root_follows_upserts_and_removals() {
        let mut graph = Graph::new(vec![node("root", "root")]);
        assert_eq!(root_id(&graph), Some("root"));

        // A root inserted later keeps its place after the first one.
        graph.upsert(vec![node("other", "root")]);
        assert_eq!(root_id(&graph), Some("root"));

        // Removing the first root falls to the next one.
        graph.remove(&["root".to_owned()]);
        assert_eq!(root_id(&graph), Some("other"));

        // A node that stops being a root leaves none.
        graph.upsert(vec![node("other", "panel")]);
        assert_eq!(root_id(&graph), None);

        // ...and one that becomes a root is found again.
        graph.upsert(vec![node("other", "root")]);
        assert_eq!(root_id(&graph), Some("other"));
    }

    #[test]
    fn root_switches_in_insertion_order_when_a_node_changes_type() {
        let mut graph = Graph::new(vec![
            node("first", "panel"),
            node("second", "root"),
            node("third", "root"),
        ]);
        assert_eq!(root_id(&graph), Some("second"));

        // An earlier node becomes a root: it takes the place its insertion order gives.
        graph.upsert(vec![node("first", "root")]);
        assert_eq!(root_id(&graph), Some("first"));

        // Demoting the current root falls to the next root in insertion order.
        graph.upsert(vec![node("second", "panel")]);
        assert_eq!(root_id(&graph), Some("first"));
        graph.upsert(vec![node("first", "panel")]);
        assert_eq!(root_id(&graph), Some("third"));
    }

    #[test]
    fn ids_in_order_follows_updates_reinserts_and_removals() {
        let mut graph = Graph::new(vec![
            node("a", "panel"),
            node("b", "load"),
            node("c", "panel"),
        ]);
        assert_eq!(graph.ids_in_order(), ["a", "b", "c"]);

        // An update keeps the node's place.
        graph.upsert(vec![node("a", "panel")]);
        assert_eq!(graph.ids_in_order(), ["a", "b", "c"]);

        // A removed id that is inserted again goes last.
        graph.remove(&["b".to_owned()]);
        assert_eq!(graph.ids_in_order(), ["a", "c"]);
        graph.upsert(vec![node("b", "load")]);
        assert_eq!(graph.ids_in_order(), ["a", "c", "b"]);

        // Duplicate and unknown removals are harmless.
        graph.remove(&["a".to_owned(), "a".to_owned(), "missing".to_owned()]);
        assert_eq!(graph.ids_in_order(), ["c", "b"]);
    }

    #[test]
    fn empty_upserts_and_removals_leave_the_graph_as_it_was() {
        let root = node("root", "root");
        let child: Node =
            serde_json::from_value(json!({ "id": "p", "node_type": "panel", "parent_id": "root" }))
                .unwrap();
        let mut graph = Graph::new(vec![root, child]);
        graph.upsert(Vec::new());
        graph.remove(&[]);
        assert_eq!(root_id(&graph), Some("root"));
        assert_eq!(graph.ids_in_order(), ["root", "p"]);
        assert_eq!(
            graph
                .children("root")
                .map(|node| node.id.as_str())
                .collect::<Vec<_>>(),
            ["p"]
        );
    }

    fn load_node(id: &str) -> Node {
        serde_json::from_value(json!({
            "id": id, "node_type": "load", "parent_id": "root", "circuit_number": 1.0,
            "load_data": { "load_type": "convenience_outlet", "quantity": 1, "varies": 180.0 }
        }))
        .unwrap()
    }

    fn panel_node(id: &str) -> Node {
        serde_json::from_value(json!({
            "id": id, "node_type": "panel", "parent_id": "root", "circuit_number": 1.0,
            "panel_data": { "name": id, "phase": "one_phase", "ambient_temperature": 30 }
        }))
        .unwrap()
    }

    #[test]
    fn load_index_follows_upserts_and_removals() {
        let mut graph = Graph::new(vec![node("root", "root"), load_node("l")]);
        let loads = |graph: &Graph| {
            let mut ids: Vec<String> = graph.loads().map(|node| node.id.clone()).collect();
            ids.sort_unstable();
            ids
        };
        assert_eq!(loads(&graph), ["l"]);

        // Replacing the node with a panel takes it out of the load index.
        graph.upsert(vec![panel_node("l")]);
        assert!(loads(&graph).is_empty());

        // And turning it back into a load puts it back.
        graph.upsert(vec![load_node("l")]);
        assert_eq!(loads(&graph), ["l"]);

        graph.remove(&["l".to_owned()]);
        assert!(loads(&graph).is_empty());
    }

    #[test]
    fn removing_many_children_keeps_the_other_children_in_order() {
        let root = node("root", "root");
        let child = |id: &str, circuit: f64| -> Node {
            serde_json::from_value(json!({
                "id": id, "node_type": "panel", "parent_id": "root", "circuit_number": circuit
            }))
            .unwrap()
        };
        let mut graph = Graph::new(vec![
            root,
            child("a", 1.0),
            child("b", 2.0),
            child("c", 3.0),
            child("d", 4.0),
        ]);
        graph.remove(&["a".to_owned(), "c".to_owned()]);
        assert_eq!(
            graph
                .children("root")
                .map(|node| node.id.as_str())
                .collect::<Vec<_>>(),
            ["b", "d"]
        );
    }

    #[test]
    fn breaking_a_parent_loop_relinks_the_nodes_below_it() {
        let parented = |id: &str, parent: &str| -> Node {
            serde_json::from_value(json!({
                "id": id, "node_type": "panel", "parent_id": parent
            }))
            .unwrap()
        };
        let mut graph = Graph::new(vec![
            node("root", "root"),
            parented("a", "b"),
            parented("b", "a"),
            parented("c", "b"),
        ]);
        assert!(graph.children("a").next().is_none());
        assert!(graph.children("b").next().is_none());

        graph.remove(&["a".to_owned()]);
        assert_eq!(
            graph
                .children("b")
                .map(|node| node.id.as_str())
                .collect::<Vec<_>>(),
            ["c"]
        );
    }

    #[test]
    fn moving_one_panel_relinks_only_its_old_and_new_parents() {
        let circuit = |id: &str, parent: &str, number: f64| -> Node {
            serde_json::from_value(json!({
                "id": id, "node_type": "panel", "parent_id": parent, "circuit_number": number
            }))
            .unwrap()
        };
        fn ids<'a>(graph: &'a Graph, parent: &str) -> Vec<&'a str> {
            graph
                .children(parent)
                .map(|node| node.id.as_str())
                .collect()
        }
        let mut graph = Graph::new(vec![
            node("root", "root"),
            circuit("a", "root", 1.0),
            circuit("b", "root", 2.0),
            circuit("x", "a", 2.0),
            circuit("y", "a", 1.0),
            circuit("w", "x", 1.0),
            circuit("z", "b", 1.0),
        ]);
        assert_eq!(ids(&graph, "a"), ["y", "x"]);

        // Move x (with its subtree) from a to b: only a's and b's lists change.
        graph.upsert(vec![circuit("x", "b", 2.0)]);
        assert_eq!(ids(&graph, "a"), ["y"]);
        assert_eq!(ids(&graph, "b"), ["z", "x"]);
        assert_eq!(ids(&graph, "x"), ["w"]);

        // A circuit-number change re-sorts its parent; the fast move path is not used.
        graph.upsert(vec![circuit("z", "b", 9.0)]);
        assert_eq!(ids(&graph, "b"), ["x", "z"]);
    }

    #[test]
    fn moving_a_panel_below_itself_unlinks_the_loop() {
        let parented = |id: &str, parent: &str| -> Node {
            serde_json::from_value(json!({
                "id": id, "node_type": "panel", "parent_id": parent
            }))
            .unwrap()
        };
        let mut graph = Graph::new(vec![
            node("root", "root"),
            parented("a", "root"),
            parented("x", "a"),
        ]);
        graph.upsert(vec![parented("a", "x")]);
        assert!(graph.children("root").next().is_none());
        assert!(graph.children("a").next().is_none());
        assert!(graph.children("x").next().is_none());
    }

    #[test]
    fn batch_ancestors_walk_each_shared_chain_once() {
        let parented = |id: &str, parent: &str| -> Node {
            serde_json::from_value(json!({
                "id": id, "node_type": "panel", "parent_id": parent
            }))
            .unwrap()
        };
        let graph = Graph::new(vec![
            node("root", "root"),
            parented("a", "root"),
            parented("b", "a"),
            parented("c", "a"),
            parented("x", "y"),
            parented("y", "x"),
        ]);
        // b and c share a and root: each appears once, after the first chain that reaches it.
        assert_eq!(
            graph.ancestors_and_self_all(&["b".to_owned(), "c".to_owned(), "b".to_owned()]),
            ["b", "a", "root", "c"]
        );
        // A looping chain stops at the repeat instead of spinning.
        assert_eq!(
            graph.ancestors_and_self_all(&["x".to_owned(), "y".to_owned()]),
            ["x", "y"]
        );
    }
}
