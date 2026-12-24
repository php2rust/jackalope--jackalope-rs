//! Upstream: jackalope/jackalope src/Jackalope/Query/QOM/DescendantNodeConstraint.php

use php2rs_phpcr_phpcr::query::qom::{
    ConstraintInterface, ConstraintKind, DescendantNodeInterface,
};

/// The node is below the node at a path.
#[derive(Debug, Clone)]
pub struct DescendantNodeConstraint {
    selector_name: String,
    ancestor_path: String,
}

impl DescendantNodeConstraint {
    /// Makes the object from its parts.
    #[must_use]
    pub fn new(selector_name: &str, ancestor_path: &str) -> Self {
        Self {
            selector_name: selector_name.to_owned(),
            ancestor_path: ancestor_path.to_owned(),
        }
    }
}

impl ConstraintInterface for DescendantNodeConstraint {
    fn kind(&self) -> ConstraintKind<'_> {
        ConstraintKind::DescendantNode(self)
    }
}

impl DescendantNodeInterface for DescendantNodeConstraint {
    fn get_selector_name(&self) -> &str {
        &self.selector_name
    }

    fn get_ancestor_path(&self) -> &str {
        &self.ancestor_path
    }
}
