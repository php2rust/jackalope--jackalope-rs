//! Upstream: jackalope/jackalope src/Jackalope/Transport/WritingInterface.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Thrown;

use crate::Node;
use crate::transport::{
    AddNodeOperation, MoveNodeOperation, RemoveNodeOperation, RemovePropertyOperation,
    TransportInterface,
};

/// Changes the content of the repository.
pub trait WritingInterface: TransportInterface {
    /// Checks that the backend accepts the name of a node or a property.
    fn assert_valid_name(&self, name: &str) -> Result<bool, Thrown>;

    /// Copies a node, from another workspace if one is given, at once.
    fn copy_node(
        &self,
        src_abs_path: &str,
        dest_abs_path: &str,
        src_workspace: Option<&str>,
    ) -> Result<(), Thrown>;

    /// Clones a node of another workspace at once: the identifiers stay the
    /// same.
    fn clone_from(
        &self,
        src_workspace: &str,
        src_abs_path: &str,
        dest_abs_path: &str,
        remove_existing: bool,
    ) -> Result<(), Thrown>;

    /// Updates a node from the same node of another workspace.
    fn update_node(&self, node: &Arc<Node>, src_workspace: &str) -> Result<(), Thrown>;

    /// Moves nodes, in this order.
    fn move_nodes(&self, operations: &[Arc<MoveNodeOperation>]) -> Result<(), Thrown>;

    /// Moves a node at once, also when no save is in progress.
    fn move_node_immediately(&self, src_abs_path: &str, dst_abs_path: &str) -> Result<(), Thrown>;

    /// Writes the order of the children of the node.
    fn reorder_children(&self, node: &Arc<Node>) -> Result<(), Thrown>;

    /// Deletes nodes, in this order.
    fn delete_nodes(&self, operations: &[Arc<RemoveNodeOperation>]) -> Result<(), Thrown>;

    /// Deletes properties, in this order.
    fn delete_properties(&self, operations: &[Arc<RemovePropertyOperation>]) -> Result<(), Thrown>;

    /// Deletes a node at once.
    fn delete_node_immediately(&self, path: &str) -> Result<(), Thrown>;

    /// Deletes a property at once.
    fn delete_property_immediately(&self, path: &str) -> Result<(), Thrown>;

    /// Writes new nodes with their properties. A parent comes before its
    /// children.
    fn store_nodes(&self, operations: &[Arc<AddNodeOperation>]) -> Result<(), Thrown>;

    /// Writes the properties of a node that changed.
    fn update_properties(&self, node: &Arc<Node>) -> Result<(), Thrown>;

    /// Registers a prefix for a namespace.
    fn register_namespace(&self, prefix: &str, uri: &str) -> Result<(), Thrown>;

    /// Removes the namespace with this prefix.
    fn unregister_namespace(&self, prefix: &str) -> Result<(), Thrown>;

    /// The session starts to save its changes.
    fn prepare_save(&self) -> Result<(), Thrown>;

    /// The session saved all its changes.
    fn finish_save(&self) -> Result<(), Thrown>;

    /// Saving failed: the transport discards the changes since
    /// [`prepare_save`](Self::prepare_save).
    fn rollback_save(&self) -> Result<(), Thrown>;
}
