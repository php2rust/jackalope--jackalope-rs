//! Upstream: jackalope/jackalope src/Jackalope/Version/Version.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Thrown, Value};
use php2rs_phpcr_phpcr::version::{VersionHistoryInterface, VersionInterface};
use php2rs_phpcr_phpcr::{ExceptionClass, NodeInterface};

use crate::item::Item;
use crate::{Node, NodeClass, NotImplementedException};

impl Node {
    /// The identifiers in a property with many references.
    fn references(&self, property: &str) -> Result<Vec<String>, Thrown> {
        let ids = self.get_property(property)?.get_string()?.into_vec();
        Ok(ids
            .into_iter()
            .map(|id| id.to_string_lossy().into_owned())
            .collect())
    }

    /// The versions in a property.
    ///
    /// The value of the property would be nodes of the class
    /// [`NodeClass::Node`].
    fn versions(&self, property: &str) -> Result<Vec<Arc<dyn VersionInterface>>, Thrown> {
        let object_manager = self.core().object_manager()?;
        self.references(property)?
            .iter()
            .map(|id| {
                object_manager
                    .get_node_by_identifier(id, NodeClass::Version)
                    .map(|version| version as _)
            })
            .collect()
    }

    /// The only version in a property.
    fn linear_version(&self, property: &str) -> Result<Option<Arc<dyn VersionInterface>>, Thrown> {
        match self.references(property)?.as_slice() {
            [] => Ok(None),
            [id] => {
                let version = self
                    .core()
                    .object_manager()?
                    .get_node_by_identifier(id, NodeClass::Version)?;
                Ok(Some(version))
            }
            _ => Err(NotImplementedException::thrown(
                "TODO: handle non-trivial case when there is a choice of successors to find the linear from",
            )),
        }
    }

    /// Tells the versions in a property that are in memory to read their
    /// data again.
    fn set_cached_versions_dirty(&self, property: &str) -> Result<(), Thrown> {
        let object_manager = self.core().object_manager()?;
        for id in self.references(property)? {
            if let Some(version) = object_manager.get_cached_node_by_uuid(&id, NodeClass::Version) {
                version.set_dirty(false, None)?;
            }
        }
        Ok(())
    }

    /// Tells the versions before this one that are in memory to read their
    /// data again.
    pub fn set_cached_predecessors_dirty(&self) -> Result<(), Thrown> {
        self.set_cached_versions_dirty("jcr:predecessors")
    }

    /// Tells the versions after this one that are in memory to read their
    /// data again.
    pub fn set_cached_successors_dirty(&self) -> Result<(), Thrown> {
        self.set_cached_versions_dirty("jcr:successors")
    }
}

impl VersionInterface for Node {
    fn get_containing_history(&self) -> Result<Arc<dyn VersionHistoryInterface>, Thrown> {
        let history = self.core().object_manager()?.get_node(
            &self.core().parent_path().unwrap_or_default(),
            "/",
            NodeClass::VersionHistory,
        )?;
        Ok(history)
    }

    fn get_created(&self) -> Result<Value, Thrown> {
        self.get_property("jcr:created")?.get_value()
    }

    fn get_linear_successor(&self) -> Result<Option<Arc<dyn VersionInterface>>, Thrown> {
        self.linear_version("jcr:successors")
    }

    fn get_successors(&self) -> Result<Vec<Arc<dyn VersionInterface>>, Thrown> {
        self.versions("jcr:successors")
    }

    fn get_linear_predecessor(&self) -> Result<Option<Arc<dyn VersionInterface>>, Thrown> {
        self.linear_version("jcr:predecessors")
    }

    fn get_predecessors(&self) -> Result<Vec<Arc<dyn VersionInterface>>, Thrown> {
        self.versions("jcr:predecessors")
    }

    fn get_frozen_node(&self) -> Result<Arc<dyn NodeInterface>, Thrown> {
        NodeInterface::get_node(self, "jcr:frozenNode")
    }
}
