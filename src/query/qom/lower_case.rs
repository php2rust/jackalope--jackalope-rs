//! Upstream: jackalope/jackalope src/Jackalope/Query/QOM/LowerCase.php

use std::sync::Arc;

use php2rs_phpcr_phpcr::query::qom::{
    DynamicOperandInterface, LowerCaseInterface, OperandInterface, OperandKind,
};

/// An operand in lower case.
#[derive(Debug, Clone)]
pub struct LowerCase {
    operand: Arc<dyn DynamicOperandInterface>,
}

impl LowerCase {
    /// Makes the object from its parts.
    #[must_use]
    pub fn new(operand: Arc<dyn DynamicOperandInterface>) -> Self {
        Self { operand }
    }
}

impl OperandInterface for LowerCase {
    fn kind(&self) -> OperandKind<'_> {
        OperandKind::LowerCase(self)
    }
}

impl DynamicOperandInterface for LowerCase {}

impl LowerCaseInterface for LowerCase {
    fn get_operand(&self) -> &Arc<dyn DynamicOperandInterface> {
        &self.operand
    }
}
