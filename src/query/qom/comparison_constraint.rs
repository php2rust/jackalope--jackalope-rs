//! Upstream: jackalope/jackalope src/Jackalope/Query/QOM/ComparisonConstraint.php

use std::sync::Arc;

use php2rs_phpcr_phpcr::query::qom::{
    ComparisonInterface, ConstraintInterface, ConstraintKind, DynamicOperandInterface,
    StaticOperandInterface,
};

/// The comparison of a dynamic operand with a static one.
#[derive(Debug, Clone)]
pub struct ComparisonConstraint {
    operand1: Arc<dyn DynamicOperandInterface>,
    operator: String,
    operand2: Arc<dyn StaticOperandInterface>,
}

impl ComparisonConstraint {
    /// Makes the object from its parts.
    #[must_use]
    pub fn new(
        operand1: Arc<dyn DynamicOperandInterface>,
        operator: &str,
        operand2: Arc<dyn StaticOperandInterface>,
    ) -> Self {
        Self {
            operand1,
            operator: operator.to_owned(),
            operand2,
        }
    }
}

impl ConstraintInterface for ComparisonConstraint {
    fn kind(&self) -> ConstraintKind<'_> {
        ConstraintKind::Comparison(self)
    }
}

impl ComparisonInterface for ComparisonConstraint {
    fn get_operand1(&self) -> &Arc<dyn DynamicOperandInterface> {
        &self.operand1
    }

    fn get_operator(&self) -> &str {
        &self.operator
    }

    fn get_operand2(&self) -> &Arc<dyn StaticOperandInterface> {
        &self.operand2
    }
}
