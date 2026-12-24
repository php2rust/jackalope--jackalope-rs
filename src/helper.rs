//! Upstream: jackalope/jackalope src/Jackalope/Helper.php

use php2rs_compatibility_tools::dom::{Document, NodeId};
use php2rs_compatibility_tools::value::Thrown;
use php2rs_phpcr_phpcr::{ExceptionClass, RepositoryException};

/// Helpers for the XML of transports.
#[derive(Debug, Clone, Copy)]
pub struct Helper;

impl Helper {
    /// Reads an attribute as a boolean. Only the text `false` is false.
    ///
    /// # Errors
    ///
    /// `RepositoryException` when the element has no such attribute.
    pub fn get_bool_attribute(
        document: &Document,
        node: NodeId,
        attribute: &str,
    ) -> Result<bool, Thrown> {
        if !document.has_attribute(node, attribute) {
            return Err(RepositoryException::thrown(format!(
                "Expected attribute {attribute} not found on {}",
                node_path(document, node)
            )));
        }
        Ok(document.get_attribute(node, attribute) != "false")
    }
}

/// `DOMNode::getNodePath()` of an element: the names from the root, with a
/// position where siblings have the same name.
fn node_path(document: &Document, node: NodeId) -> String {
    let mut path = String::new();
    let mut current = Some(node).filter(|&node| node != document.root());
    while let Some(node) = current {
        let name = document.node_name(node);
        let parent = document.parent(node);
        let same_name: Vec<NodeId> = parent
            .map_or_default(|parent| document.children(parent))
            .iter()
            .copied()
            .filter(|&sibling| document.node_name(sibling) == name)
            .collect();
        let position = same_name.iter().position(|&sibling| sibling == node);
        let step = match position {
            Some(position) if same_name.len() > 1 => format!("/{name}[{}]", position + 1),
            _ => format!("/{name}"),
        };
        path.insert_str(0, &step);
        current = parent.filter(|&parent| parent != document.root());
    }
    path
}
