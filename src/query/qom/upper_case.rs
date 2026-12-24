//! Upstream: jackalope/jackalope src/Jackalope/Query/QOM/UpperCase.php

use std::sync::Arc;

use php2rs_phpcr_phpcr::query::qom::{
    DynamicOperandInterface, OperandInterface, OperandKind, UpperCaseInterface,
};

/// An operand in upper case.
#[derive(Debug, Clone)]
pub struct UpperCase {
    operand: Arc<dyn DynamicOperandInterface>,
}

impl UpperCase {
    /// Makes the object from its parts.
    #[must_use]
    pub fn new(operand: Arc<dyn DynamicOperandInterface>) -> Self {
        Self { operand }
    }
}

impl OperandInterface for UpperCase {
    fn kind(&self) -> OperandKind<'_> {
        OperandKind::UpperCase(self)
    }
}

impl DynamicOperandInterface for UpperCase {}

impl UpperCaseInterface for UpperCase {
    fn get_operand(&self) -> &Arc<dyn DynamicOperandInterface> {
        &self.operand
    }
}
