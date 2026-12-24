//! Upstream: jackalope/jackalope src/Jackalope/Query/QOM/SameNodeJoinCondition.php

use php2rs_phpcr_phpcr::query::qom::{
    JoinConditionInterface, JoinConditionKind, SameNodeJoinConditionInterface,
};

/// The two selectors have the same node, or the node at a path below it.
#[derive(Debug, Clone)]
pub struct SameNodeJoinCondition {
    selector1_name: String,
    selector2_name: String,
    selector2_path: Option<String>,
}

impl SameNodeJoinCondition {
    /// Makes the object from its parts.
    #[must_use]
    pub fn new(selector1_name: &str, selector2_name: &str, selector2_path: Option<&str>) -> Self {
        Self {
            selector1_name: selector1_name.to_owned(),
            selector2_name: selector2_name.to_owned(),
            selector2_path: selector2_path.map(str::to_owned),
        }
    }
}

impl JoinConditionInterface for SameNodeJoinCondition {
    fn kind(&self) -> JoinConditionKind<'_> {
        JoinConditionKind::SameNodeJoinCondition(self)
    }
}

impl SameNodeJoinConditionInterface for SameNodeJoinCondition {
    fn get_selector1_name(&self) -> &str {
        &self.selector1_name
    }

    fn get_selector2_name(&self) -> &str {
        &self.selector2_name
    }

    fn get_selector2_path(&self) -> Option<&str> {
        self.selector2_path.as_deref()
    }
}
