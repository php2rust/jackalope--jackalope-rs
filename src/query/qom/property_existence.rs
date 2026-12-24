//! Upstream: jackalope/jackalope src/Jackalope/Query/QOM/PropertyExistence.php

use php2rs_phpcr_phpcr::query::qom::{
    ConstraintInterface, ConstraintKind, PropertyExistenceInterface,
};

/// The node has a property.
#[derive(Debug, Clone)]
pub struct PropertyExistence {
    selector_name: String,
    property_name: String,
}

impl PropertyExistence {
    /// Makes the object from its parts.
    #[must_use]
    pub fn new(selector_name: &str, property_name: &str) -> Self {
        Self {
            selector_name: selector_name.to_owned(),
            property_name: property_name.to_owned(),
        }
    }
}

impl ConstraintInterface for PropertyExistence {
    fn kind(&self) -> ConstraintKind<'_> {
        ConstraintKind::PropertyExistence(self)
    }
}

impl PropertyExistenceInterface for PropertyExistence {
    fn get_selector_name(&self) -> &str {
        &self.selector_name
    }

    fn get_property_name(&self) -> &str {
        &self.property_name
    }
}
