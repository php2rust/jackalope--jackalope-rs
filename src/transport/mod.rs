//! The connection to the backend.
//!
//! Upstream: none

mod abstract_read_logging_wrapper;
mod abstract_read_write_logging_wrapper;
mod add_node_operation;
mod base_transport;
mod locking_interface;
pub mod logging;
mod move_node_operation;
mod node_type_cnd_management_interface;
mod node_type_filter_interface;
mod node_type_management_interface;
mod observation_interface;
mod operation;
mod optional_interfaces;
mod permission_interface;
mod query_interface;
mod remove_node_operation;
mod remove_property_operation;
mod standard_node_types;
mod transaction_interface;
mod transport_interface;
mod versioning_interface;
mod workspace_management_interface;
mod writing_interface;

pub use abstract_read_logging_wrapper::AbstractReadLoggingWrapper;
pub use abstract_read_write_logging_wrapper::AbstractReadWriteLoggingWrapper;
pub use add_node_operation::AddNodeOperation;
pub use base_transport::BaseTransport;
pub use locking_interface::LockingInterface;
pub use move_node_operation::MoveNodeOperation;
pub use node_type_cnd_management_interface::NodeTypeCndManagementInterface;
pub use node_type_filter_interface::NodeTypeFilterInterface;
pub use node_type_management_interface::NodeTypeManagementInterface;
pub use observation_interface::ObservationInterface;
pub use operation::Operation;
pub use optional_interfaces::OptionalInterfaces;
pub use permission_interface::PermissionInterface;
use php2rs_compatibility_tools::value::Thrown;
pub use query_interface::QueryInterface;
pub use remove_node_operation::RemoveNodeOperation;
pub use remove_property_operation::RemovePropertyOperation;
pub use standard_node_types::StandardNodeTypes;
pub use transaction_interface::TransactionInterface;
pub use transport_interface::TransportInterface;
pub use versioning_interface::VersioningInterface;
pub use workspace_management_interface::WorkspaceManagementInterface;
pub use writing_interface::WritingInterface;

/// The error of a call to an interface that the transport does not have.
/// PHP finds no such method then.
pub(crate) fn undefined_method(interface: &str) -> Thrown {
    Thrown::new(
        "Error",
        format!("Call to undefined method: the transport is no {interface}"),
        0,
    )
}
