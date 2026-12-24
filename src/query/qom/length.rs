//! Upstream: jackalope/jackalope src/Jackalope/Query/QOM/Length.php

use std::sync::Arc;

use php2rs_phpcr_phpcr::query::qom::{
    DynamicOperandInterface, LengthInterface, OperandInterface, OperandKind, PropertyValueInterface,
};

/// The length of a property.
#[derive(Debug, Clone)]
pub struct Length {
    property_value: Arc<dyn PropertyValueInterface>,
}

impl Length {
    /// Makes the object from its parts.
    #[must_use]
    pub fn new(property_value: Arc<dyn PropertyValueInterface>) -> Self {
        Self { property_value }
    }
}

impl OperandInterface for Length {
    fn kind(&self) -> OperandKind<'_> {
        OperandKind::Length(self)
    }
}

impl DynamicOperandInterface for Length {}

impl LengthInterface for Length {
    fn get_property_value(&self) -> &Arc<dyn PropertyValueInterface> {
        &self.property_value
    }
}
