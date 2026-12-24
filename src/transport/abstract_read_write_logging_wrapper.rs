//! Upstream: jackalope/jackalope src/Jackalope/Transport/AbstractReadWriteLoggingWrapper.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Thrown;

use crate::Node;
use crate::transport::{
    AbstractReadLoggingWrapper, AddNodeOperation, MoveNodeOperation, RemoveNodeOperation,
    RemovePropertyOperation, WritingInterface, undefined_method,
};

/// Logs the calls that read data, and forwards the calls that write.
///
/// A type that implements this trait is a [`WritingInterface`].
pub trait AbstractReadWriteLoggingWrapper: AbstractReadLoggingWrapper {}

/// The transport that writes.
fn writing<T: AbstractReadWriteLoggingWrapper>(
    wrapper: &T,
) -> Result<&dyn WritingInterface, Thrown> {
    wrapper
        .transport()
        .as_writing()
        .ok_or_else(|| undefined_method("WritingInterface"))
}

impl<T: AbstractReadWriteLoggingWrapper> WritingInterface for T {
    fn assert_valid_name(&self, name: &str) -> Result<bool, Thrown> {
        writing(self)?.assert_valid_name(name)
    }

    fn copy_node(
        &self,
        src_abs_path: &str,
        dest_abs_path: &str,
        src_workspace: Option<&str>,
    ) -> Result<(), Thrown> {
        writing(self)?.copy_node(src_abs_path, dest_abs_path, src_workspace)
    }

    fn clone_from(
        &self,
        src_workspace: &str,
        src_abs_path: &str,
        dest_abs_path: &str,
        remove_existing: bool,
    ) -> Result<(), Thrown> {
        writing(self)?.clone_from(src_workspace, src_abs_path, dest_abs_path, remove_existing)
    }

    fn update_node(&self, node: &Arc<Node>, src_workspace: &str) -> Result<(), Thrown> {
        writing(self)?.update_node(node, src_workspace)
    }

    fn move_nodes(&self, operations: &[Arc<MoveNodeOperation>]) -> Result<(), Thrown> {
        writing(self)?.move_nodes(operations)
    }

    fn move_node_immediately(&self, src_abs_path: &str, dst_abs_path: &str) -> Result<(), Thrown> {
        writing(self)?.move_node_immediately(src_abs_path, dst_abs_path)
    }

    fn reorder_children(&self, node: &Arc<Node>) -> Result<(), Thrown> {
        writing(self)?.reorder_children(node)
    }

    fn delete_nodes(&self, operations: &[Arc<RemoveNodeOperation>]) -> Result<(), Thrown> {
        writing(self)?.delete_nodes(operations)
    }

    fn delete_properties(&self, operations: &[Arc<RemovePropertyOperation>]) -> Result<(), Thrown> {
        writing(self)?.delete_properties(operations)
    }

    fn delete_node_immediately(&self, path: &str) -> Result<(), Thrown> {
        writing(self)?.delete_node_immediately(path)
    }

    fn delete_property_immediately(&self, path: &str) -> Result<(), Thrown> {
        writing(self)?.delete_property_immediately(path)
    }

    fn store_nodes(&self, operations: &[Arc<AddNodeOperation>]) -> Result<(), Thrown> {
        writing(self)?.store_nodes(operations)
    }

    fn update_properties(&self, node: &Arc<Node>) -> Result<(), Thrown> {
        writing(self)?.update_properties(node)
    }

    fn register_namespace(&self, prefix: &str, uri: &str) -> Result<(), Thrown> {
        writing(self)?.register_namespace(prefix, uri)
    }

    fn unregister_namespace(&self, prefix: &str) -> Result<(), Thrown> {
        writing(self)?.unregister_namespace(prefix)
    }

    fn prepare_save(&self) -> Result<(), Thrown> {
        writing(self)?.prepare_save()
    }

    fn finish_save(&self) -> Result<(), Thrown> {
        writing(self)?.finish_save()
    }

    fn rollback_save(&self) -> Result<(), Thrown> {
        writing(self)?.rollback_save()
    }
}
