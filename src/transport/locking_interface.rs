//! Upstream: jackalope/jackalope src/Jackalope/Transport/LockingInterface.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Thrown;

use crate::lock::Lock;
use crate::transport::TransportInterface;

/// Locks nodes.
pub trait LockingInterface: TransportInterface {
    /// Locks the node at `abs_path`.
    ///
    /// `timeout_hint` is the number of seconds of the lock, `i64::MAX` for no
    /// limit. The transport makes the text about the owner when there is none.
    #[expect(
        clippy::fn_params_excessive_bools,
        reason = "the parameters of upstream"
    )]
    fn lock_node(
        &self,
        abs_path: &str,
        is_deep: bool,
        is_session_scoped: bool,
        timeout_hint: i64,
        owner_info: Option<&str>,
    ) -> Result<Arc<Lock>, Thrown>;

    /// Whether a lock applies to the node.
    fn is_locked(&self, abs_path: &str) -> Result<bool, Thrown>;

    /// Removes the lock with this token from the node.
    fn unlock(&self, abs_path: &str, lock_token: &str) -> Result<(), Thrown>;
}
