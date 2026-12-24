//! Upstream: jackalope/jackalope src/Jackalope/Query/QOM/OrConstraint.php

use std::sync::Arc;

use php2rs_phpcr_phpcr::query::qom::{ConstraintInterface, ConstraintKind, OrInterface};

/// Two constraints of which one must hold.
#[derive(Debug, Clone)]
pub struct OrConstraint {
    constraint1: Arc<dyn ConstraintInterface>,
    constraint2: Arc<dyn ConstraintInterface>,
}

impl OrConstraint {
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

impl ConstraintInterface for OrConstraint {
    fn kind(&self) -> ConstraintKind<'_> {
        ConstraintKind::Or(self)
    }
}

impl OrInterface for OrConstraint {
    fn get_constraint1(&self) -> &Arc<dyn ConstraintInterface> {
        &self.constraint1
    }

    fn get_constraint2(&self) -> &Arc<dyn ConstraintInterface> {
        &self.constraint2
    }
}
