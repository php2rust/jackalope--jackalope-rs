//! Upstream: jackalope/jackalope src/Jackalope/Query/QOM/FullTextSearchScore.php

use php2rs_phpcr_phpcr::query::qom::{
    DynamicOperandInterface, FullTextSearchScoreInterface, OperandInterface, OperandKind,
};

/// The score of the full text search.
#[derive(Debug, Clone)]
pub struct FullTextSearchScore {
    selector_name: String,
}

impl FullTextSearchScore {
    /// Makes the object from its parts.
    #[must_use]
    pub fn new(selector_name: &str) -> Self {
        Self {
            selector_name: selector_name.to_owned(),
        }
    }
}

impl OperandInterface for FullTextSearchScore {
    fn kind(&self) -> OperandKind<'_> {
        OperandKind::FullTextSearchScore(self)
    }
}

impl DynamicOperandInterface for FullTextSearchScore {}

impl FullTextSearchScoreInterface for FullTextSearchScore {
    fn get_selector_name(&self) -> &str {
        &self.selector_name
    }
}
