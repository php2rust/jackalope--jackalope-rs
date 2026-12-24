//! Upstream: jackalope/jackalope src/Jackalope/Query/QOM/ChildNodeJoinCondition.php

use php2rs_phpcr_phpcr::query::qom::{
    ChildNodeJoinConditionInterface, JoinConditionInterface, JoinConditionKind,
};

/// The node of one selector is a child of the node of the other.
#[derive(Debug, Clone)]
pub struct ChildNodeJoinCondition {
    child_selector_name: String,
    parent_selector_name: String,
}

impl ChildNodeJoinCondition {
    /// Makes the object from its parts.
    #[must_use]
    pub fn new(child_selector_name: &str, parent_selector_name: &str) -> Self {
        Self {
            child_selector_name: child_selector_name.to_owned(),
            parent_selector_name: parent_selector_name.to_owned(),
        }
    }
}

impl JoinConditionInterface for ChildNodeJoinCondition {
    fn kind(&self) -> JoinConditionKind<'_> {
        JoinConditionKind::ChildNodeJoinCondition(self)
    }
}

impl ChildNodeJoinConditionInterface for ChildNodeJoinCondition {
    fn get_child_selector_name(&self) -> &str {
        &self.child_selector_name
    }

    fn get_parent_selector_name(&self) -> &str {
        &self.parent_selector_name
    }
}
