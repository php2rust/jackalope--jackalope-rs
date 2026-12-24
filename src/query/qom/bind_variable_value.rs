//! Upstream: jackalope/jackalope src/Jackalope/Query/QOM/BindVariableValue.php

use php2rs_phpcr_phpcr::query::qom::{
    BindVariableValueInterface, OperandInterface, OperandKind, StaticOperandInterface,
};

/// The value of a bind variable.
#[derive(Debug, Clone)]
pub struct BindVariableValue {
    bind_variable_name: String,
}

impl BindVariableValue {
    /// Makes the object from its parts.
    #[must_use]
    pub fn new(bind_variable_name: &str) -> Self {
        Self {
            bind_variable_name: bind_variable_name.to_owned(),
        }
    }
}

impl OperandInterface for BindVariableValue {
    fn kind(&self) -> OperandKind<'_> {
        OperandKind::BindVariableValue(self)
    }
}

impl StaticOperandInterface for BindVariableValue {}

impl BindVariableValueInterface for BindVariableValue {
    fn get_bind_variable_name(&self) -> &str {
        &self.bind_variable_name
    }
}
