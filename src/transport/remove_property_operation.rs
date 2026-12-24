//! Upstream: jackalope/jackalope src/Jackalope/Transport/RemovePropertyOperation.php

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::Property;

/// A session removed a property.
#[derive(Debug)]
pub struct RemovePropertyOperation {
    src_path: String,
    property: Arc<Property>,
    skip: AtomicBool,
}

impl RemovePropertyOperation {
    /// Makes the operation for the item at `src_path`.
    #[must_use]
    pub fn new(src_path: impl Into<String>, property: Arc<Property>) -> Self {
        Self {
            src_path: src_path.into(),
            property,
            skip: AtomicBool::new(false),
        }
    }

    /// The path of the property.
    #[must_use]
    pub fn src_path(&self) -> &str {
        &self.src_path
    }

    /// The property, for the case that the session discards its changes.
    #[must_use]
    pub const fn property(&self) -> &Arc<Property> {
        &self.property
    }

    /// Whether saving ignores this operation.
    #[must_use]
    pub fn skip(&self) -> bool {
        self.skip.load(Ordering::Relaxed)
    }

    /// Sets whether saving ignores this operation.
    pub fn set_skip(&self, skip: bool) {
        self.skip.store(skip, Ordering::Relaxed);
    }
}
