//! Upstream: jackalope/jackalope src/Jackalope/Transport/RemoveNodeOperation.php

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::Node;

/// A session removed a node.
#[derive(Debug)]
pub struct RemoveNodeOperation {
    src_path: String,
    node: Arc<Node>,
    skip: AtomicBool,
}

impl RemoveNodeOperation {
    /// Makes the operation for the item at `src_path`.
    #[must_use]
    pub fn new(src_path: impl Into<String>, node: Arc<Node>) -> Self {
        Self {
            src_path: src_path.into(),
            node,
            skip: AtomicBool::new(false),
        }
    }

    /// The path of the node.
    #[must_use]
    pub fn src_path(&self) -> &str {
        &self.src_path
    }

    /// The node, for the case that the session discards its changes.
    #[must_use]
    pub const fn node(&self) -> &Arc<Node> {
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
