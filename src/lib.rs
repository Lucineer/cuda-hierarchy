/*!
# cuda-hierarchy

Hierarchical control structures.

Fleets aren't flat — they have structure. Scouts report to navigators,
navigators to captains. Authority flows down, information flows up.
This crate manages the organizational tree.

- Tree-structured agent hierarchy
- Delegation (push work down)
- Escalation (push problems up)
- Span of control limits
- Authority levels
- Organizational flattening/adaptation
*/

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Authority level in the hierarchy
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Authority {
    Recruit = 0,
    Scout = 1,
    Messenger = 2,
    Navigator = 3,
    Captain = 4,
    FleetCommander = 5,
}

impl Authority {
    pub fn label(&self) -> &'static str {
        match self {
            Authority::Recruit => "Recruit", Authority::Scout => "Scout", Authority::Messenger => "Messenger",
            Authority::Navigator => "Navigator", Authority::Captain => "Captain", Authority::FleetCommander => "FleetCommander",
        }
    }
}

/// A node in the hierarchy
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AgentNode {
    pub id: String,
    pub authority: Authority,
    pub parent: Option<String>,
    pub children: Vec<String>,
    pub max_span: usize,      // max direct reports
    pub workload: f64,        // [0, 1] current load
    pub capacity: f64,        // [0, 1] total capacity
    pub active: bool,
}

impl AgentNode {
    pub fn new(id: &str, authority: Authority) -> Self {
        AgentNode { id: id.to_string(), authority, parent: None, children: vec![], max_span: 6, workload: 0.0, capacity: 1.0, active: true }
    }

    pub fn span(&self) -> usize { self.children.len() }

    pub fn overloaded(&self) -> bool { self.workload / self.capacity > 0.8 }

    pub fn can_accept(&self) -> bool { self.active && !self.overloaded() && self.children.len() < self.max_span }

    pub fn utilization(&self) -> f64 { self.workload / self.capacity }
}

/// A delegation — work pushed down the tree
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Delegation {
    pub task_id: String,
    pub from: String,
    pub to: String,
    pub description: String,
    pub priority: f64,
    pub status: DelegationStatus,
    pub delegated_at: u64,
    pub completed_at: Option<u64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum DelegationStatus { Pending, Accepted, Working, Completed, Rejected, Escalated }

/// An escalation — problem pushed up the tree
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Escalation {
    pub issue_id: String,
    pub from: String,
    pub to: String,
    pub reason: String,
    pub severity: f64,
    pub status: EscalationStatus,
    pub escalated_at: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum EscalationStatus { Open, Acknowledged, Resolved, Rejected }

/// The hierarchy
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Hierarchy {
    pub nodes: HashMap<String, AgentNode>,
    pub root: Option<String>,
    pub delegations: Vec<Delegation>,
    pub escalations: Vec<Escalation>,
    pub max_depth: usize,
}

impl Hierarchy {
    pub fn new() -> Self { Hierarchy { nodes: HashMap::new(), root: None, delegations: vec![], escalations: vec![], max_depth: 5 } }

    /// Add agent to hierarchy
    pub fn add(&mut self, node: AgentNode) -> String {
        let id = node.id.clone();
        if self.root.is_none() { self.root = Some(id.clone()); }
        self.nodes.insert(id.clone(), node);
        id
    }

    /// Set parent-child relationship
    pub fn assign(&mut self, child_id: &str, parent_id: &str) -> bool {
        if !self.nodes.contains_key(parent_id) || !self.nodes.contains_key(child_id) { return false; }
        let parent_span = self.nodes[parent_id].children.len();
        if parent_span >= self.nodes[parent_id].max_span { return false; }

        // Remove from old parent
        if let Some(old_parent) = self.nodes[child_id].parent.clone() {
            if let Some(p) = self.nodes.get_mut(&old_parent) { p.children.retain(|c| c != child_id); }
        }

        self.nodes[child_id].parent = Some(parent_id.to_string());
        self.nodes[parent_id].children.push(child_id.to_string());
        true
    }

    /// Get parent of node
    pub fn parent_of(&self, id: &str) -> Option<&str> {
        self.nodes.get(id).and_then(|n| n.parent.as_deref())
    }

    /// Get all children
    pub fn children_of(&self, id: &str) -> Vec<&str> {
        self.nodes.get(id).map(|n| n.children.iter().map(|s| s.as_str()).collect()).unwrap_or_default()
    }

    /// Get all descendants (recursive)
    pub fn descendants(&self, id: &str) -> Vec<String> {
        let mut result = vec![];
        let children = self.children_of(id);
        for child in children {
            result.push(child.to_string());
            result.extend(self.descendants(child));
        }
        result
    }

    /// Get depth of a node
    pub fn depth_of(&self, id: &str) -> usize {
        let mut depth = 0;
        let mut current = id;
        while let Some(parent) = self.parent_of(current) {
            depth += 1;
            current = parent;
            if depth > self.max_depth { break; }
        }
        depth
    }

    /// Find best delegate (lowest-loaded child that can accept)
    pub fn find_delegate(&self, parent_id: &str) -> Option<String> {
        let children = self.children_of(parent_id);
        children.iter()
            .filter(|c| self.nodes.get(*c).map(|n| n.can_accept()).unwrap_or(false))
            .min_by_key(|c| {
                let n = self.nodes.get(*c).unwrap();
                (n.workload * 100.0) as usize
            })
            .map(|s| s.to_string())
    }

    /// Delegate a task
    pub fn delegate(&mut self, from: &str, task_id: &str, desc: &str, priority: f64) -> Option<String> {
        let target = self.find_delegate(from)?;
        self.delegations.push(Delegation { task_id: task_id.to_string(), from: from.to_string(), to: target.clone(), description: desc.to_string(), priority, status: DelegationStatus::Pending, delegated_at: now(), completed_at: None });
        if let Some(node) = self.nodes.get_mut(&target) { node.workload = (node.workload + 0.1).min(1.0); }
        Some(target)
    }

    /// Escalate an issue upward
    pub fn escalate(&mut self, from: &str, reason: &str, severity: f64) -> Option<String> {
        let parent = self.parent_of(from)?;
        let id = format!("esc_{}", self.escalations.len());
        self.escalations.push(Escalation { issue_id: id.clone(), from: from.to_string(), to: parent.to_string(), reason: reason.to_string(), severity, status: EscalationStatus::Open, escalated_at: now() });
        Some(parent.to_string())
    }

    /// Complete a delegation
    pub fn complete_delegation(&mut self, task_id: &str) {
        for d in &mut self.delegations {
            if d.task_id == task_id && d.status != DelegationStatus::Completed {
                d.status = DelegationStatus::Completed;
                d.completed_at = Some(now());
                if let Some(node) = self.nodes.get_mut(&d.to) { node.workload = (node.workload - 0.1).max(0.0); }
            }
        }
    }

    /// Size of tree
    pub fn size(&self) -> usize { self.nodes.len() }

    /// Total depth of tree
    pub fn tree_depth(&self) -> usize {
        self.nodes.keys().map(|k| self.depth_of(k)).max().unwrap_or(0)
    }

    /// Most loaded agent
    pub fn most_loaded(&self) -> Option<(String, f64)> {
        self.nodes.iter()
            .filter(|(_, n)| n.active)
            .map(|(id, n)| (id.clone(), n.utilization()))
            .max_by(|a, b| a.1.partial_cmp(&b.1).unwrap())
    }

    /// Summary
    pub fn summary(&self) -> String {
        let active = self.nodes.values().filter(|n| n.active).count();
        format!("Hierarchy: {} agents ({} active), depth={}, delegations={}, escalations={}",
            self.nodes.len(), active, self.tree_depth(), self.delegations.len(), self.escalations.len())
    }
}

fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_millis() as u64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_add_and_assign() {
        let mut h = Hierarchy::new();
        h.add(AgentNode::new("root", Authority::Captain));
        h.add(AgentNode::new("scout1", Authority::Scout));
        assert!(h.assign("scout1", "root"));
        assert_eq!(h.children_of("root"), vec!["scout1"]);
    }

    #[test]
    fn test_span_limit() {
        let mut h = Hierarchy::new();
        h.add(AgentNode::new("root", Authority::Captain));
        for i in 0..6 { h.add(AgentNode::new(&format!("s{}", i), Authority::Scout)); }
        for i in 0..6 { assert!(h.assign(&format!("s{}", i), "root")); }
        h.add(AgentNode::new("s_overflow", Authority::Scout));
        assert!(!h.assign("s_overflow", "root")); // span = 6, max = 6
    }

    #[test]
    fn test_depth() {
        let mut h = Hierarchy::new();
        h.add(AgentNode::new("root", Authority::Captain));
        h.add(AgentNode::new("mid", Authority::Navigator));
        h.add(AgentNode::new("leaf", Authority::Scout));
        h.assign("mid", "root");
        h.assign("leaf", "mid");
        assert_eq!(h.depth_of("leaf"), 2);
    }

    #[test]
    fn test_descendants() {
        let mut h = Hierarchy::new();
        h.add(AgentNode::new("root", Authority::Captain));
        h.add(AgentNode::new("a", Authority::Scout));
        h.add(AgentNode::new("b", Authority::Scout));
        h.add(AgentNode::new("a1", Authority::Recruit));
        h.assign("a", "root"); h.assign("b", "root"); h.assign("a1", "a");
        let desc = h.descendants("root");
        assert_eq!(desc.len(), 3);
    }

    #[test]
    fn test_delegate() {
        let mut h = Hierarchy::new();
        h.add(AgentNode::new("captain", Authority::Captain));
        h.add(AgentNode::new("scout1", Authority::Scout));
        h.add(AgentNode::new("scout2", Authority::Scout));
        h.assign("scout1", "captain");
        h.assign("scout2", "captain");
        let target = h.delegate("captain", "t1", "explore area", 0.8);
        assert!(target.is_some());
    }

    #[test]
    fn test_escalate() {
        let mut h = Hierarchy::new();
        h.add(AgentNode::new("captain", Authority::Captain));
        h.add(AgentNode::new("scout1", Authority::Scout));
        h.assign("scout1", "captain");
        let target = h.escalate("scout1", "obstacle blocking path", 0.8);
        assert_eq!(target, Some("captain".to_string()));
    }

    #[test]
    fn test_complete_delegation() {
        let mut h = Hierarchy::new();
        h.add(AgentNode::new("capt", Authority::Captain));
        h.add(AgentNode::new("s", Authority::Scout));
        h.assign("s", "capt");
        h.delegate("capt", "t1", "task", 0.5);
        h.complete_delegation("t1");
        assert_eq!(h.delegations[0].status, DelegationStatus::Completed);
    }

    #[test]
    fn test_reassign() {
        let mut h = Hierarchy::new();
        h.add(AgentNode::new("root", Authority::Captain));
        h.add(AgentNode::new("a", Authority::Scout));
        h.add(AgentNode::new("b", Authority::Scout));
        h.assign("a", "root");
        h.assign("a", "b"); // reassign a to b
        assert_eq!(h.parent_of("a"), Some("b"));
    }

    #[test]
    fn test_overloaded() {
        let mut node = AgentNode::new("x", Authority::Scout);
        node.workload = 0.9;
        assert!(node.overloaded());
    }

    #[test]
    fn test_most_loaded() {
        let mut h = Hierarchy::new();
        h.add(AgentNode::new("capt", Authority::Captain));
        let mut s1 = AgentNode::new("s1", Authority::Scout);
        s1.workload = 0.8;
        h.nodes.insert("s1".into(), s1);
        h.add(AgentNode::new("s2", Authority::Scout));
        let loaded = h.most_loaded();
        assert_eq!(loaded.unwrap().0, "s1");
    }
}
