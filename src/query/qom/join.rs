//! Upstream: jackalope/jackalope src/Jackalope/Query/QOM/Join.php

use std::sync::Arc;

use php2rs_phpcr_phpcr::query::qom::{
    JoinConditionInterface, JoinInterface, SourceInterface, SourceKind,
};

/// The join of two sources.
#[expect(clippy::struct_field_names, reason = "the names of upstream")]
#[derive(Debug, Clone)]
pub struct Join {
    left: Arc<dyn SourceInterface>,
    right: Arc<dyn SourceInterface>,
    join_type: String,
    join_condition: Arc<dyn JoinConditionInterface>,
}

impl Join {
    /// Makes the object from its parts.
    #[must_use]
    pub fn new(
        left: Arc<dyn SourceInterface>,
        right: Arc<dyn SourceInterface>,
        join_type: &str,
        join_condition: Arc<dyn JoinConditionInterface>,
    ) -> Self {
        Self {
            left,
            right,
            join_type: join_type.to_owned(),
            join_condition,
        }
    }
}

impl SourceInterface for Join {
    fn kind(&self) -> SourceKind<'_> {
        SourceKind::Join(self)
    }
}

impl JoinInterface for Join {
    fn get_left(&self) -> &Arc<dyn SourceInterface> {
        &self.left
    }

    fn get_right(&self) -> &Arc<dyn SourceInterface> {
        &self.right
    }

    fn get_join_type(&self) -> &str {
        &self.join_type
    }

    fn get_join_condition(&self) -> &Arc<dyn JoinConditionInterface> {
        &self.join_condition
    }
}
