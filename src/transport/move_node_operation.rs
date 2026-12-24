//! Upstream: jackalope/jackalope src/Jackalope/Transport/MoveNodeOperation.php

use std::sync::atomic::{AtomicBool, Ordering};

/// A session moved a node.
#[derive(Debug)]
pub struct MoveNodeOperation {
    src_path: String,
    dst_path: String,
    skip: AtomicBool,
}

impl MoveNodeOperation {
    /// Makes the operation for the item at `src_path`.
    #[must_use]
    pub fn new(src_path: impl Into<String>, dst_path: impl Into<String>) -> Self {
        Self {
            src_path: src_path.into(),
            dst_path: dst_path.into(),
            skip: AtomicBool::new(false),
        }
    }

    /// The path of the node before the move.
    #[must_use]
    pub fn src_path(&self) -> &str {
        &self.src_path
    }

    /// The path of the node after the move.
    #[must_use]
    pub fn dst_path(&self) -> &str {
        &self.dst_path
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
