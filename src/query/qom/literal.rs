//! Upstream: jackalope/jackalope src/Jackalope/Query/QOM/Literal.php

use php2rs_compatibility_tools::value::Value;
use php2rs_phpcr_phpcr::query::qom::{
    LiteralInterface, OperandInterface, OperandKind, StaticOperandInterface,
};

/// A literal value.
#[derive(Debug, Clone)]
pub struct Literal {
    literal_value: Value,
}

impl Literal {
    /// Makes a literal from its value.
    #[must_use]
    pub const fn new(literal_value: Value) -> Self {
        Self { literal_value }
    }
}

impl OperandInterface for Literal {
    fn kind(&self) -> OperandKind<'_> {
        OperandKind::Literal(self)
    }
}

impl StaticOperandInterface for Literal {}

impl LiteralInterface for Literal {
    fn get_literal_value(&self) -> &Value {
        &self.literal_value
    }
}
