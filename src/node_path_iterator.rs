//! Upstream: jackalope/jackalope src/Jackalope/NodePathIterator.php

use std::fmt;
use std::iter::FusedIterator;
use std::sync::Arc;

use indexmap::IndexMap;
use php2rs_compatibility_tools::value::Thrown;
use php2rs_phpcr_phpcr::NodeInterface;

use crate::NodeClass;

/// The part of the [`ObjectManager`](crate::ObjectManager) that a
/// [`NodePathIterator`] uses.
pub trait NodesByPath: fmt::Debug + Send + Sync {
    /// The nodes at these paths that exist and have one of the types. No
    /// type filter gives all nodes.
    fn get_nodes_by_path_as_array(
        &self,
        paths: &[String],
        class: NodeClass,
        type_filter: &[String],
    ) -> Result<IndexMap<String, Arc<dyn NodeInterface>>, Thrown>;
}

/// The nodes at a list of paths, which are read from the backend in batches.
///
/// It gives each path with its node. Paths without a node, or with a node of
/// another type, are left out.
#[derive(Debug)]
pub struct NodePathIterator {
    object_manager: Arc<dyn NodesByPath>,
    offset: usize,
    /// The nodes that are read. A path without a node has `None`.
    nodes: IndexMap<String, Option<Arc<dyn NodeInterface>>>,
    paths: Vec<String>,
    type_filter: Vec<String>,
    class: NodeClass,
    count: usize,
    batch_size: usize,
}

impl NodePathIterator {
    /// The number of nodes that are read at once.
    pub const BATCH_SIZE: usize = 50;

    /// Makes an iterator with the usual batch size, and reads the first
    /// batch.
    pub fn new(
        object_manager: Arc<dyn NodesByPath>,
        paths: Vec<String>,
        class: NodeClass,
        type_filter: Vec<String>,
    ) -> Result<Self, Thrown> {
        Self::with_batch_size(object_manager, paths, class, type_filter, Self::BATCH_SIZE)
    }

    /// Makes an iterator, and reads the first batch.
    pub fn with_batch_size(
        object_manager: Arc<dyn NodesByPath>,
        paths: Vec<String>,
        class: NodeClass,
        type_filter: Vec<String>,
        batch_size: usize,
    ) -> Result<Self, Thrown> {
        let mut iterator = Self {
            object_manager,
            offset: 0,
            nodes: IndexMap::new(),
            paths,
            type_filter,
            class,
            count: 0,
            batch_size,
        };
        iterator.load_batch(0)?;
        Ok(iterator)
    }

    /// The number of nodes that are read at once.
    #[must_use]
    pub const fn get_batch_size(&self) -> usize {
        self.batch_size
    }

    /// The names of the node types that a node can have.
    #[must_use]
    pub fn get_type_filter(&self) -> &[String] {
        &self.type_filter
    }

    /// The present node, `None` when there is none at the present path.
    #[must_use]
    pub fn current(&self) -> Option<Arc<dyn NodeInterface>> {
        self.nodes.get(self.paths.get(self.offset)?)?.clone()
    }

    /// The present path.
    #[must_use]
    pub fn key(&self) -> Option<&str> {
        self.paths.get(self.offset).map(String::as_str)
    }

    /// Goes back to the start.
    pub const fn rewind(&mut self) {
        self.offset = 0;
    }

    /// Goes to the path with this number.
    pub const fn seek(&mut self, offset: usize) {
        self.offset = offset;
    }

    /// Goes to the next path with a node, unless the present one has a node.
    /// Tells whether there is one.
    pub fn valid(&mut self) -> Result<bool, Thrown> {
        while let Some(path) = self.paths.get(self.offset) {
            if !self.nodes.contains_key(path) {
                self.load_batch(self.offset)?;
            }
            if self.current().is_some() {
                return Ok(true);
            }
            self.offset += 1;
        }
        Ok(false)
    }

    fn load_batch(&mut self, position: usize) -> Result<(), Thrown> {
        if self.paths.is_empty() {
            return Ok(());
        }
        // Upstream uses the present offset when the position is 0.
        let start = if position == 0 { self.offset } else { position };
        let start = start.min(self.paths.len());
        let end = start.saturating_add(self.batch_size).min(self.paths.len());
        let paths = &self.paths[start..end];
        let nodes =
            self.object_manager
                .get_nodes_by_path_as_array(paths, self.class, &self.type_filter)?;
        for path in paths {
            let node = nodes.get(path).cloned();
            self.count += usize::from(node.is_some());
            self.nodes.insert(path.clone(), node);
        }
        Ok(())
    }

    fn ensure_path_loaded(&mut self, path: &str) -> Result<(), Thrown> {
        if !self.paths.is_empty() && !self.nodes.contains_key(path) {
            // Starts at the first path that is not read.
            let mut position = self
                .paths
                .iter()
                .position(|path| !self.nodes.contains_key(path))
                .unwrap_or(self.paths.len());
            while position < self.paths.len() {
                self.load_batch(position)?;
                position += self.batch_size.max(1);
                if self.nodes.contains_key(path) {
                    break;
                }
            }
        }
        // A path that was not found does not exist.
        self.nodes.entry(path.to_owned()).or_default();
        Ok(())
    }

    /// Whether there is a node at this path: `isset($nodes[$path])`.
    pub fn contains(&mut self, path: &str) -> Result<bool, Thrown> {
        self.get(path).map(|node| node.is_some())
    }

    /// The node at this path: `$nodes[$path]`.
    pub fn get(&mut self, path: &str) -> Result<Option<Arc<dyn NodeInterface>>, Thrown> {
        self.ensure_path_loaded(path)?;
        Ok(self.nodes.get(path).cloned().flatten())
    }

    /// The number of nodes. This reads all of them.
    pub fn count(&mut self) -> Result<usize, Thrown> {
        // Upstream asks for the number of paths as a path, which reads the
        // batches to the end.
        let path = self.paths.len().to_string();
        self.ensure_path_loaded(&path)?;
        Ok(self.count)
    }
}

impl Iterator for NodePathIterator {
    type Item = Result<(String, Arc<dyn NodeInterface>), Thrown>;

    fn next(&mut self) -> Option<Self::Item> {
        match self.valid() {
            Ok(true) => {}
            Ok(false) => return None,
            Err(error) => {
                // The iteration ends at an error, as in PHP.
                self.offset = self.paths.len();
                return Some(Err(error));
            }
        }
        let entry = (self.key()?.to_owned(), self.current()?);
        self.offset += 1;
        Some(Ok(entry))
    }
}

impl FusedIterator for NodePathIterator {}
