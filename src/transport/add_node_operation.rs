//! Upstream: jackalope/jackalope src/Jackalope/Transport/AddNodeOperation.php

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use php2rs_phpcr_phpcr::NodeInterface;

/// A session added a node.
#[derive(Debug)]
pub struct AddNodeOperation {
    src_path: String,
    node: Arc<dyn NodeInterface>,
    skip: AtomicBool,
}

impl AddNodeOperation {
    /// Makes the operation for the item at `src_path`.
    #[must_use]
    pub fn new(src_path: impl Into<String>, node: Arc<dyn NodeInterface>) -> Self {
        Self {
            src_path: src_path.into(),
            node,
            skip: AtomicBool::new(false),
        }
    }

    /// The path of the new node.
    #[must_use]
    pub fn src_path(&self) -> &str {
        &self.src_path
    }

    /// The new node.
    #[must_use]
    pub const fn node(&self) -> &Arc<dyn NodeInterface> {
        &self.node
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
