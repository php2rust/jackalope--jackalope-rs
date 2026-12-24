//! The versions of nodes.
//!
//! Upstream: none

#[expect(
    clippy::module_inception,
    reason = "the file has the name of the PHP file"
)]
mod version;
mod version_history;
mod version_manager;

pub(crate) use version_history::HistoryCache;
pub use version_manager::VersionManager;
