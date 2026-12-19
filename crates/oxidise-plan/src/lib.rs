//! Migration order. Cycles are reported. Unsupported modules are not dropped.

#![deny(missing_docs)]

use std::collections::{HashMap, VecDeque};

/// One module in the plan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModuleNode {
    /// Module name.
    pub name: String,
    /// Modules that must be migrated first.
    pub depends_on: Vec<String>,
    /// Lines of code.
    pub loc: u32,
    /// Unsafe sites counted by the caller.
    pub unsafe_count: u32,
    /// Constructs that block migration. Empty when the module can be ordered.
    pub unsupported: Vec<String>,
}

/// A blocked module and the reason it was not skipped silently.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlockedModule {
    /// Module name.
    pub name: String,
    /// First unsupported construct.
    pub reason: String,
}

/// Risk score and the factors that produced it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Risk {
    /// Module name.
    pub name: String,
    /// `loc + 10 * unsafe_count`.
    pub score: u32,
    /// One sentence per factor.
    pub factors: Vec<String>,
}

/// Leaves-first order, collapsed cycles, blocks, and risks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MigrationPlan {
    /// Acyclic modules, dependencies first.
    pub order: Vec<String>,
    /// Members of each cycle. They are not omitted.
    pub cycles: Vec<Vec<String>>,
    /// Modules with an unsupported construct.
    pub blocked: Vec<BlockedModule>,
    /// One risk per input module, in input order.
    pub risks: Vec<Risk>,
}

/// Orders `nodes` leaves-first. A cycle is listed in [`MigrationPlan::cycles`].
pub fn plan(nodes: &[ModuleNode]) -> MigrationPlan {
    let mut indegree: HashMap<&str, usize> = HashMap::new();
    let mut dependents: HashMap<&str, Vec<&str>> = HashMap::new();
    for node in nodes {
        indegree.entry(node.name.as_str()).or_insert(0);
        for dependency in &node.depends_on {
            *indegree.entry(node.name.as_str()).or_insert(0) += 1;
            dependents
                .entry(dependency.as_str())
                .or_default()
                .push(node.name.as_str());
        }
    }
    let mut queue: VecDeque<&str> = {
        let mut zeros: Vec<&str> = indegree
            .iter()
            .filter(|(_, degree)| **degree == 0)
            .map(|(name, _)| *name)
            .collect();
        zeros.sort_unstable();
        zeros.into()
    };
    let mut order = Vec::new();
    while let Some(name) = queue.pop_front() {
        order.push(name.to_string());
        if let Some(next) = dependents.get(name) {
            for dependent in next {
                if let Some(degree) = indegree.get_mut(dependent) {
                    *degree = degree.saturating_sub(1);
                    if *degree == 0 {
                        queue.push_back(dependent);
                    }
                }
            }
        }
    }
    let mut cycles = Vec::new();
    let mut cyclic: Vec<String> = indegree
        .iter()
        .filter(|(name, degree)| **degree > 0 && !order.iter().any(|done| done == *name))
        .map(|(name, _)| (*name).to_string())
        .collect();
    cyclic.sort();
    if !cyclic.is_empty() {
        cycles.push(cyclic);
    }
    let blocked = nodes
        .iter()
        .filter(|node| !node.unsupported.is_empty())
        .map(|node| BlockedModule {
            name: node.name.clone(),
            reason: node.unsupported[0].clone(),
        })
        .collect();
    let risks = nodes
        .iter()
        .map(|node| Risk {
            name: node.name.clone(),
            score: node
                .loc
                .saturating_add(node.unsafe_count.saturating_mul(10)),
            factors: vec![
                format!("{} lines", node.loc),
                format!("{} unsafe sites", node.unsafe_count),
            ],
        })
        .collect();
    MigrationPlan {
        order,
        cycles,
        blocked,
        risks,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn node(name: &str, depends_on: &[&str]) -> ModuleNode {
        ModuleNode {
            name: name.to_string(),
            depends_on: depends_on.iter().map(|item| (*item).to_string()).collect(),
            loc: 10,
            unsafe_count: 1,
            unsupported: vec![],
        }
    }

    #[test]
    fn dependencies_come_first_and_the_score_names_its_factors() {
        let nodes = vec![node("a", &["b"]), node("b", &["c"]), node("c", &[])];
        let first = plan(&nodes);
        let second = plan(&nodes);
        assert_eq!(
            first.order,
            vec!["c".to_string(), "b".to_string(), "a".to_string()]
        );
        assert_eq!(first, second);
        assert_eq!(first.risks[0].score, 20);
        assert_eq!(first.risks[0].factors[0], "10 lines");
    }

    #[test]
    fn a_cycle_and_an_unsupported_module_are_reported() {
        let mut blocked = node("blocked", &[]);
        blocked.unsupported.push("setjmp".to_string());
        let nodes = vec![node("a", &["b"]), node("b", &["a"]), blocked];
        let migration = plan(&nodes);
        assert!(migration.cycles.iter().any(|cycle| cycle.len() == 2));
        assert_eq!(migration.blocked[0].reason, "setjmp");
        assert!(migration.order.iter().any(|name| name == "blocked"));
    }
}
