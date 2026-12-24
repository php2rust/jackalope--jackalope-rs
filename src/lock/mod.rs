//! The locks of nodes.
//!
//! Upstream: none

#[expect(
    clippy::module_inception,
    reason = "the file has the name of the PHP file"
)]
mod lock;
mod lock_info;
mod lock_manager;

pub use lock::Lock;
pub use lock_info::LockInfo;
pub use lock_manager::LockManager;
