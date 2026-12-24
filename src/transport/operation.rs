//! Upstream: jackalope/jackalope src/Jackalope/Transport/Operation.php

use std::sync::Arc;

use crate::transport::{
    AddNodeOperation, MoveNodeOperation, RemoveNodeOperation, RemovePropertyOperation,
};

/// One change that a session keeps until it is saved.
#[derive(Debug, Clone)]
pub enum Operation {
    /// Add a node.
    AddNode(Arc<AddNodeOperation>),
    /// Move a node.
    MoveNode(Arc<MoveNodeOperation>),
    /// Remove a node.
    RemoveNode(Arc<RemoveNodeOperation>),
    /// Remove a property.
    RemoveProperty(Arc<RemovePropertyOperation>),
}

impl Operation {
    /// The type of a change that adds a node.
    pub const ADD_NODE: &str = "add-node";
    /// The type of a change that moves a node.
    pub const MOVE_NODE: &str = "move-node";
    /// The type of a change that removes a node.
    pub const REMOVE_NODE: &str = "remove-node";
    /// The type of a change that removes a property.
    pub const REMOVE_PROPERTY: &str = "remove-property";

    /// The type of the change, one of the constants.
    #[must_use]
    pub const fn r#type(&self) -> &'static str {
        match self {
            Self::AddNode(_) => Self::ADD_NODE,
            Self::MoveNode(_) => Self::MOVE_NODE,
            Self::RemoveNode(_) => Self::REMOVE_NODE,
            Self::RemoveProperty(_) => Self::REMOVE_PROPERTY,
        }
    }

    /// The path of the item that changes.
    #[must_use]
    pub fn src_path(&self) -> &str {
        match self {
            Self::AddNode(operation) => operation.src_path(),
            Self::MoveNode(operation) => operation.src_path(),
            Self::RemoveNode(operation) => operation.src_path(),
            Self::RemoveProperty(operation) => operation.src_path(),
        }
    }

    /// Whether saving ignores the change, for example because a later change
    /// makes it unnecessary.
    #[must_use]
    pub fn skip(&self) -> bool {
        match self {
            Self::AddNode(operation) => operation.skip(),
            Self::MoveNode(operation) => operation.skip(),
            Self::RemoveNode(operation) => operation.skip(),
            Self::RemoveProperty(operation) => operation.skip(),
        }
    }
}
