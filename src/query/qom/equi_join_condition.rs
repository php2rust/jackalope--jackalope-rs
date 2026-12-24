//! Upstream: jackalope/jackalope src/Jackalope/Query/QOM/EquiJoinCondition.php

use php2rs_phpcr_phpcr::query::qom::{
    EquiJoinConditionInterface, JoinConditionInterface, JoinConditionKind,
};

/// A property of one selector equals a property of the other.
#[expect(clippy::struct_field_names, reason = "the names of upstream")]
#[derive(Debug, Clone)]
pub struct EquiJoinCondition {
    selector1_name: String,
    property1_name: String,
    selector2_name: String,
    property2_name: String,
}

impl EquiJoinCondition {
    /// Makes the object from its parts.
    #[must_use]
    pub fn new(
        selector1_name: &str,
        property1_name: &str,
        selector2_name: &str,
        property2_name: &str,
    ) -> Self {
        Self {
            selector1_name: selector1_name.to_owned(),
            property1_name: property1_name.to_owned(),
            selector2_name: selector2_name.to_owned(),
            property2_name: property2_name.to_owned(),
        }
    }
}

impl JoinConditionInterface for EquiJoinCondition {
    fn kind(&self) -> JoinConditionKind<'_> {
        JoinConditionKind::EquiJoinCondition(self)
    }
}

impl EquiJoinConditionInterface for EquiJoinCondition {
    fn get_selector1_name(&self) -> &str {
        &self.selector1_name
    }

    fn get_property1_name(&self) -> &str {
        &self.property1_name
    }

    fn get_selector2_name(&self) -> &str {
        &self.selector2_name
    }

    fn get_property2_name(&self) -> &str {
        &self.property2_name
    }
}
