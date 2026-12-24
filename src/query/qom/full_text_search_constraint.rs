//! Upstream: jackalope/jackalope src/Jackalope/Query/QOM/FullTextSearchConstraint.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use php2rs_phpcr_phpcr::query::qom::{
    ConstraintInterface, ConstraintKind, FullTextSearchInterface, StaticOperandInterface,
};

use crate::query::qom::Literal;

/// The node or one of its properties matches a full text search.
#[derive(Debug, Clone)]
pub struct FullTextSearchConstraint {
    selector_name: String,
    property_name: Option<String>,
    search_expression: Arc<dyn StaticOperandInterface>,
}

impl FullTextSearchConstraint {
    /// Makes the constraint. Without a property name, it searches in all the
    /// properties of the node.
    #[must_use]
    pub fn new(
        selector_name: &str,
        property_name: Option<&str>,
        full_text_search_expression: &str,
    ) -> Self {
        Self {
            selector_name: selector_name.to_owned(),
            property_name: property_name.map(str::to_owned),
            search_expression: Arc::new(Literal::new(Value::from(full_text_search_expression))),
        }
    }
}

impl ConstraintInterface for FullTextSearchConstraint {
    fn kind(&self) -> ConstraintKind<'_> {
        ConstraintKind::FullTextSearch(self)
    }
}

impl FullTextSearchInterface for FullTextSearchConstraint {
    fn get_selector_name(&self) -> &str {
        &self.selector_name
    }

    fn get_property_name(&self) -> Option<&str> {
        self.property_name.as_deref()
    }

    fn get_full_text_search_expression(&self) -> &Arc<dyn StaticOperandInterface> {
        &self.search_expression
    }
}
