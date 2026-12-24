//! Upstream: jackalope/jackalope src/Jackalope/Query/QOM/DescendantNodeJoinCondition.php

use php2rs_phpcr_phpcr::query::qom::{
    DescendantNodeJoinConditionInterface, JoinConditionInterface, JoinConditionKind,
};

/// The node of one selector is below the node of the other.
#[derive(Debug, Clone)]
pub struct DescendantNodeJoinCondition {
    descendant_selector_name: String,
    ancestor_selector_name: String,
}

impl DescendantNodeJoinCondition {
    /// Makes the object from its parts.
    #[must_use]
    pub fn new(descendant_selector_name: &str, ancestor_selector_name: &str) -> Self {
        Self {
            descendant_selector_name: descendant_selector_name.to_owned(),
            ancestor_selector_name: ancestor_selector_name.to_owned(),
        }
    }
}

impl JoinConditionInterface for DescendantNodeJoinCondition {
    fn kind(&self) -> JoinConditionKind<'_> {
        JoinConditionKind::DescendantNodeJoinCondition(self)
    }
}

impl DescendantNodeJoinConditionInterface for DescendantNodeJoinCondition {
    fn get_descendant_selector_name(&self) -> &str {
        &self.descendant_selector_name
    }

    fn get_ancestor_selector_name(&self) -> &str {
        &self.ancestor_selector_name
    }
}
