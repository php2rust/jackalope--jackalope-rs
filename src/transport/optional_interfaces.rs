//! The optional parts of a transport.
//!
//! Upstream: none

use std::any::{self, Any};
use std::fmt;

use crate::transport::{
    LockingInterface, NodeTypeCndManagementInterface, NodeTypeFilterInterface,
    NodeTypeManagementInterface, ObservationInterface, PermissionInterface, QueryInterface,
    TransactionInterface, VersioningInterface, WorkspaceManagementInterface, WritingInterface,
};

/// The optional interfaces of a transport, for which PHP uses `instanceof`.
///
/// A transport implements this trait and gives itself for each interface
/// that it has.
pub trait OptionalInterfaces: Any + fmt::Debug + Send + Sync {
    /// This transport as [`WritingInterface`].
    fn as_writing(&self) -> Option<&dyn WritingInterface> {
        None
    }

    /// This transport as [`LockingInterface`].
    fn as_locking(&self) -> Option<&dyn LockingInterface> {
        None
    }

    /// This transport as [`QueryInterface`].
    fn as_query(&self) -> Option<&dyn QueryInterface> {
        None
    }

    /// This transport as [`TransactionInterface`].
    fn as_transaction(&self) -> Option<&dyn TransactionInterface> {
        None
    }

    /// This transport as [`VersioningInterface`].
    fn as_versioning(&self) -> Option<&dyn VersioningInterface> {
        None
    }

    /// This transport as [`NodeTypeManagementInterface`].
    fn as_node_type_management(&self) -> Option<&dyn NodeTypeManagementInterface> {
        None
    }

    /// This transport as [`NodeTypeCndManagementInterface`].
    fn as_node_type_cnd_management(&self) -> Option<&dyn NodeTypeCndManagementInterface> {
        None
    }

    /// This transport as [`NodeTypeFilterInterface`].
    fn as_node_type_filter(&self) -> Option<&dyn NodeTypeFilterInterface> {
        None
    }

    /// This transport as [`PermissionInterface`].
    fn as_permission(&self) -> Option<&dyn PermissionInterface> {
        None
    }

    /// This transport as [`ObservationInterface`].
    fn as_observation(&self) -> Option<&dyn ObservationInterface> {
        None
    }

    /// This transport as [`WorkspaceManagementInterface`].
    fn as_workspace_management(&self) -> Option<&dyn WorkspaceManagementInterface> {
        None
    }

    /// The name of the class for error texts: the PHP class name where there
    /// is one, otherwise the name of the Rust type.
    fn class(&self) -> &str {
        any::type_name::<Self>()
    }
}
