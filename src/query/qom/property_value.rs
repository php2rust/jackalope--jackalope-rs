//! Upstream: jackalope/jackalope src/Jackalope/Query/QOM/PropertyValue.php

use php2rs_phpcr_phpcr::query::qom::{
    DynamicOperandInterface, OperandInterface, OperandKind, PropertyValueInterface,
};

/// The value of a property.
#[derive(Debug, Clone)]
pub struct PropertyValue {
    selector_name: String,
    property_name: String,
}

impl PropertyValue {
    /// Makes the object from its parts.
    #[must_use]
    pub fn new(selector_name: &str, property_name: &str) -> Self {
        Self {
            selector_name: selector_name.to_owned(),
            property_name: property_name.to_owned(),
        }
    }
}

impl OperandInterface for PropertyValue {
    fn kind(&self) -> OperandKind<'_> {
        OperandKind::PropertyValue(self)
    }
}

impl DynamicOperandInterface for PropertyValue {}

impl PropertyValueInterface for PropertyValue {
    fn get_selector_name(&self) -> &str {
        &self.selector_name
    }

    fn get_property_name(&self) -> &str {
        &self.property_name
    }
}
