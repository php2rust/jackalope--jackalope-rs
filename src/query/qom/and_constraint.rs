//! Upstream: jackalope/jackalope src/Jackalope/Query/QOM/AndConstraint.php

use std::sync::Arc;

use php2rs_phpcr_phpcr::query::qom::{AndInterface, ConstraintInterface, ConstraintKind};

/// Two constraints that must both hold.
#[derive(Debug, Clone)]
pub struct AndConstraint {
    constraint1: Arc<dyn ConstraintInterface>,
    constraint2: Arc<dyn ConstraintInterface>,
}

impl AndConstraint {
    /// Makes the object from its parts.
    #[must_use]
    pub fn new(
        constraint1: Arc<dyn ConstraintInterface>,
        constraint2: Arc<dyn ConstraintInterface>,
    ) -> Self {
        Self {
            constraint1,
            constraint2,
        }
    }
}

impl ConstraintInterface for AndConstraint {
    fn kind(&self) -> ConstraintKind<'_> {
        ConstraintKind::And(self)
    }
}

impl AndInterface for AndConstraint {
    fn get_constraint1(&self) -> &Arc<dyn ConstraintInterface> {
        &self.constraint1
    }

    fn get_constraint2(&self) -> &Arc<dyn ConstraintInterface> {
        &self.constraint2
    }
}
