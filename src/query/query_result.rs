//! Upstream: jackalope/jackalope src/Jackalope/Query/QueryResult.php

use std::sync::Arc;

use indexmap::IndexSet;
use php2rs_compatibility_tools::value::Thrown;
use php2rs_phpcr_phpcr::query::{Prefetch, QueryResultInterface, RowInterface};
use php2rs_phpcr_phpcr::{Iter, NamedIter, NodeInterface};

use crate::query::{NodeIterator, RawRow, RowIterator};
use crate::{FactoryInterface, NodeClass, ObjectManager};

/// The rows that match a query.
#[derive(Debug)]
pub struct QueryResult {
    factory: Arc<dyn FactoryInterface>,
    rows: Arc<Vec<RawRow>>,
    object_manager: Arc<ObjectManager>,
}

impl QueryResult {
    /// Makes the result from the rows of the transport.
    #[must_use]
    pub fn new(
        factory: Arc<dyn FactoryInterface>,
        rows: Vec<RawRow>,
        object_manager: Arc<ObjectManager>,
    ) -> Self {
        Self {
            factory,
            rows: Arc::new(rows),
            object_manager,
        }
    }

    /// The rows, with the methods of [`RowIterator`].
    #[must_use]
    pub fn row_iterator(&self) -> RowIterator {
        RowIterator::new(
            Arc::clone(&self.factory),
            Arc::clone(&self.object_manager),
            Arc::clone(&self.rows),
        )
    }

    /// The nodes, with the methods of [`NodeIterator`].
    #[must_use]
    pub fn node_iterator(&self) -> NodeIterator {
        NodeIterator::new(Arc::clone(&self.object_manager), Arc::clone(&self.rows))
    }
}

impl QueryResultInterface for QueryResult {
    /// The rows also have columns for the path and the score. This does not
    /// give their names.
    fn get_column_names(&self) -> Result<Vec<String>, Thrown> {
        let names: IndexSet<&String> = self
            .rows
            .iter()
            .flatten()
            .map(|column| &column.name)
            .filter(|name| !name.ends_with("jcr:path") && !name.ends_with("jcr:score"))
            .collect();
        Ok(names.into_iter().cloned().collect())
    }

    fn get_rows(&self) -> Result<Iter<Arc<dyn RowInterface>>, Thrown> {
        Ok(Box::new(self.row_iterator()))
    }

    fn get_nodes(&self, prefetch: Prefetch) -> Result<NamedIter<Arc<dyn NodeInterface>>, Thrown> {
        if prefetch != Prefetch::All {
            return Ok(Box::new(self.node_iterator()));
        }
        let mut paths = Vec::new();
        for row in self.row_iterator() {
            paths.extend(row?.get_path(None)?);
        }
        Ok(Box::new(self.object_manager.get_nodes_by_path(
            paths,
            NodeClass::Node,
            Vec::new(),
        )?))
    }

    fn get_selector_names(&self) -> Result<Vec<String>, Thrown> {
        let names: IndexSet<&String> = self
            .rows
            .iter()
            .flatten()
            .filter_map(|column| column.selector_name.as_ref())
            .collect();
        Ok(names.into_iter().cloned().collect())
    }

    fn get_iterator(&self) -> Result<Iter<Arc<dyn RowInterface>>, Thrown> {
        self.get_rows()
    }
}
