//! Upstream: jackalope/jackalope src/Jackalope/Query/NodeIterator.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Thrown;
use php2rs_phpcr_phpcr::NodeInterface;

use crate::query::RawRow;
use crate::support::text;
use crate::{Node, NodeClass, ObjectManager};

/// Goes through the nodes of a result, and reads each one when its turn
/// comes.
#[derive(Debug, Clone)]
pub struct NodeIterator {
    object_manager: Arc<ObjectManager>,
    rows: Arc<Vec<RawRow>>,
    position: usize,
}

/// A node with its path.
type NamedNode = (String, Arc<dyn NodeInterface>);

/// The path in a row. The row of an outer join can have none.
fn path(row: &RawRow) -> Result<Option<String>, Thrown> {
    row.iter()
        .find(|column| column.name == "jcr:path")
        .filter(|column| !column.value.is_null())
        .map(|column| text(&column.value))
        .transpose()
}

impl NodeIterator {
    /// Starts at the first row.
    #[must_use]
    pub const fn new(object_manager: Arc<ObjectManager>, rows: Arc<Vec<RawRow>>) -> Self {
        Self {
            object_manager,
            rows,
            position: 0,
        }
    }

    /// Goes to the row of the node at this path.
    ///
    /// # Errors
    ///
    /// `OutOfBoundsException` when there is no such row.
    pub fn seek(&mut self, node_name: &str) -> Result<(), Thrown> {
        for (position, row) in self.rows.iter().enumerate() {
            if path(row)?.as_deref() == Some(node_name) {
                self.position = position;
                return Ok(());
            }
        }
        Err(Thrown::new(
            "OutOfBoundsException",
            format!("invalid seek position ({node_name})"),
            0,
        ))
    }

    /// The number of rows.
    #[must_use]
    pub fn len(&self) -> usize {
        self.rows.len()
    }

    /// Whether there are no rows.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }

    /// Goes to the first row.
    pub const fn rewind(&mut self) {
        self.position = 0;
    }

    /// The present node, `None` after the last row or for a row without a
    /// path.
    pub fn current(&self) -> Result<Option<Arc<Node>>, Thrown> {
        self.key()?
            .map(|path| self.object_manager.get_node_by_path(&path, NodeClass::Node))
            .transpose()
    }

    /// The path of the present node.
    pub fn key(&self) -> Result<Option<String>, Thrown> {
        self.rows.get(self.position).map_or(Ok(None), path)
    }

    /// Whether there is a present row.
    #[must_use]
    pub fn valid(&self) -> bool {
        self.position < self.rows.len()
    }

    fn step(&mut self) -> Result<Option<NamedNode>, Thrown> {
        while self.valid() {
            let entry = self.key()?.zip(self.current()?);
            self.position += 1;
            if let Some((path, node)) = entry {
                return Ok(Some((path, node)));
            }
        }
        Ok(None)
    }
}

/// This leaves out the rows without a path, for which PHP gives null.
impl Iterator for NodeIterator {
    type Item = Result<(String, Arc<dyn NodeInterface>), Thrown>;

    fn next(&mut self) -> Option<Self::Item> {
        let position = self.position;
        let entry = self.step().transpose();
        if matches!(entry, Some(Err(_))) && self.position == position {
            self.position += 1;
        }
        entry
    }
}
