//! Upstream: jackalope/jackalope src/Jackalope/Query/QOM/NotConstraint.php

use std::sync::Arc;

use php2rs_phpcr_phpcr::query::qom::{ConstraintInterface, ConstraintKind, NotInterface};

/// A constraint that must not hold.
#[derive(Debug, Clone)]
pub struct NotConstraint {
    constraint: Arc<dyn ConstraintInterface>,
}

impl NotConstraint {
    /// Makes the object from its parts.
    #[must_use]
    pub fn new(constraint: Arc<dyn ConstraintInterface>) -> Self {
        Self { constraint }
    }
}

impl ConstraintInterface for NotConstraint {
    fn kind(&self) -> ConstraintKind<'_> {
        ConstraintKind::Not(self)
    }
}

impl NotInterface for NotConstraint {
    fn get_constraint(&self) -> &Arc<dyn ConstraintInterface> {
        &self.constraint
    }
}
