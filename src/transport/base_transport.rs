//! Upstream: jackalope/jackalope src/Jackalope/Transport/BaseTransport.php

use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};

use php2rs_compatibility_tools::value::Thrown;
use php2rs_phpcr_phpcr_utils::PathHelper;

/// The settings that every transport has.
///
/// A transport keeps one of these and forwards the methods of
/// `TransportInterface` with the same names to it.
#[derive(Debug)]
pub struct BaseTransport {
    fetch_depth: AtomicI64,
    auto_last_modified: AtomicBool,
}

impl Default for BaseTransport {
    fn default() -> Self {
        Self {
            fetch_depth: AtomicI64::new(0),
            auto_last_modified: AtomicBool::new(true),
        }
    }
}

impl BaseTransport {
    /// Checks a name by the rules of the specification. A backend can have
    /// more rules.
    #[expect(clippy::unused_self, reason = "a method of the transport, as upstream")]
    pub fn assert_valid_name(&self, name: &str) -> Result<bool, Thrown> {
        PathHelper::assert_valid_local_name(name, true)
    }

    /// Sets how many levels of children the transport fetches with a node.
    pub fn set_fetch_depth(&self, depth: i64) {
        self.fetch_depth.store(depth, Ordering::Relaxed);
    }

    /// How many levels of children the transport fetches with a node.
    #[must_use]
    pub fn get_fetch_depth(&self) -> i64 {
        self.fetch_depth.load(Ordering::Relaxed)
    }

    /// Sets whether the transport updates `jcr:lastModified` by itself.
    pub fn set_auto_last_modified(&self, auto_last_modified: bool) {
        self.auto_last_modified
            .store(auto_last_modified, Ordering::Relaxed);
    }

    /// Whether the transport updates `jcr:lastModified` by itself.
    #[must_use]
    pub fn get_auto_last_modified(&self) -> bool {
        self.auto_last_modified.load(Ordering::Relaxed)
    }
}
