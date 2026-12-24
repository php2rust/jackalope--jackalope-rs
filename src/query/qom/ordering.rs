//! Upstream: jackalope/jackalope src/Jackalope/Query/QOM/Ordering.php

use std::sync::Arc;

use php2rs_phpcr_phpcr::query::qom::{DynamicOperandInterface, OrderingInterface};

/// The order of the query result by one operand.
#[derive(Debug, Clone)]
pub struct Ordering {
    operand: Arc<dyn DynamicOperandInterface>,
    order: String,
}

impl Ordering {
    /// Makes an ordering. `order` is `JCR_ORDER_ASCENDING` or
    /// `JCR_ORDER_DESCENDING`; without it the order is the empty text, where
    /// PHP has null.
    #[must_use]
    pub fn new(operand: Arc<dyn DynamicOperandInterface>, order: Option<&str>) -> Self {
        Self {
            operand,
            order: order.unwrap_or_default().to_owned(),
        }
    }
}

impl OrderingInterface for Ordering {
    fn get_operand(&self) -> &Arc<dyn DynamicOperandInterface> {
        &self.operand
    }

    fn get_order(&self) -> &str {
        &self.order
    }
}
