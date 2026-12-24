//! Upstream: jackalope/jackalope src/Jackalope/Version/VersionManager.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Thrown;
use php2rs_phpcr_phpcr::version::{
    MergeSource, VersionHistoryInterface, VersionInterface, VersionManagerInterface,
    VersionSelector,
};
use php2rs_phpcr_phpcr::{
    ExceptionClass, InvalidItemStateException, ItemInterface, NamedIter, NodeInterface,
    PathNotFoundException, UnsupportedRepositoryOperationException,
};
use php2rs_phpcr_phpcr_utils::PathHelper;

use crate::item::{self, Item};
use crate::{Node, NodeClass, NotImplementedException, ObjectManager};

/// Makes versions of nodes and restores them.
#[derive(Debug)]
pub struct VersionManager {
    object_manager: Arc<ObjectManager>,
}

impl VersionManager {
    /// Makes the version manager of a session.
    #[must_use]
    pub const fn new(object_manager: Arc<ObjectManager>) -> Self {
        Self { object_manager }
    }

    fn versionable_node(&self, abs_path: &str) -> Result<Arc<Node>, Thrown> {
        let node = self
            .object_manager
            .get_node_by_path(abs_path, NodeClass::Node)?;
        if !node.is_node_type("mix:simpleVersionable")? {
            return Err(UnsupportedRepositoryOperationException::thrown(format!(
                "Node at {abs_path} is not versionable"
            )));
        }
        Ok(node)
    }

    /// Tells the history that the version at this path is new or changed.
    fn notify_history(&self, version_path: &str) -> Result<(), Thrown> {
        let history = self.object_manager.get_cached_node(
            &PathHelper::get_parent_path(version_path)?,
            NodeClass::VersionHistory,
        );
        if let Some(history) = history {
            history.notify_history_changed();
        }
        Ok(())
    }
}

/// The version of this package behind the interface.
fn set_cached_predecessors_dirty(object_manager: &ObjectManager, path: &str) -> Result<(), Thrown> {
    object_manager
        .get_node_by_path(path, NodeClass::Version)?
        .set_cached_predecessors_dirty()
}

fn string_property(node: &Node, name: &str) -> Result<String, Thrown> {
    node.get_property(name)?
        .get_string()?
        .one()
        .map(|text| text.to_string_lossy().into_owned())
        .ok_or_else(|| {
            Thrown::new(
                "TypeError",
                format!("The property {name} must have one value, array given"),
                0,
            )
        })
}

impl VersionManagerInterface for VersionManager {
    fn checkin(&self, abs_path: &str) -> Result<Arc<dyn VersionInterface>, Thrown> {
        let node = self
            .object_manager
            .get_cached_node(abs_path, NodeClass::Node);
        if let Some(node) = &node
            && item::is_modified(&**node)
        {
            return Err(InvalidItemStateException::thrown(format!(
                "You may not checkin node at {abs_path} with pending unsaved changes"
            )));
        }
        let version = self.object_manager.checkin(abs_path)?;
        version.set_cached_predecessors_dirty()?;
        self.notify_history(&version.get_path()?)?;
        if let Some(node) = node {
            Item::set_dirty(&*node, false, None)?;
        }
        Ok(version)
    }

    fn checkout(&self, abs_path: &str) -> Result<(), Thrown> {
        self.object_manager.checkout(abs_path)?;
        if let Some(node) = self
            .object_manager
            .get_cached_node(abs_path, NodeClass::Node)
        {
            Item::set_dirty(&*node, false, None)?;
        }
        Ok(())
    }

    fn checkpoint(&self, abs_path: &str) -> Result<Arc<dyn VersionInterface>, Thrown> {
        let version = self.checkin(abs_path)?;
        self.checkout(abs_path)?;
        Ok(version)
    }

    fn is_checked_out(&self, abs_path: &str) -> Result<bool, Thrown> {
        Ok(self
            .versionable_node(abs_path)?
            .get_property_value("jcr:isCheckedOut", None)?
            .is_truthy())
    }

    fn get_version_history(
        &self,
        abs_path: &str,
    ) -> Result<Arc<dyn VersionHistoryInterface>, Thrown> {
        let id = string_property(&*self.versionable_node(abs_path)?, "jcr:versionHistory")?;
        let history = self
            .object_manager
            .get_node_by_identifier(&id, NodeClass::VersionHistory)?;
        Ok(history)
    }

    fn get_base_version(&self, abs_path: &str) -> Result<Arc<dyn VersionInterface>, Thrown> {
        let node = self
            .object_manager
            .get_node_by_path(abs_path, NodeClass::Node)?;
        let id = string_property(&node, "jcr:baseVersion").map_err(|error| {
            if PathNotFoundException::is_class_of(&error) {
                UnsupportedRepositoryOperationException::thrown(format!(
                    "No jcr:baseVersion version for {abs_path}"
                ))
            } else {
                error
            }
        })?;
        let version = self
            .object_manager
            .get_node_by_identifier(&id, NodeClass::Version)?;
        Ok(version)
    }

    fn remove_version_history(&self, _abs_path: &str) -> Result<(), Thrown> {
        Err(UnsupportedRepositoryOperationException::thrown(
            "Removing the version history is not supported.",
        ))
    }

    fn restore(
        &self,
        remove_existing: bool,
        version: &VersionSelector,
        abs_path: Option<&str>,
    ) -> Result<(), Thrown> {
        if self.object_manager.has_pending_changes() {
            return Err(InvalidItemStateException::thrown(
                "You may not call restore when there pending unsaved changes",
            ));
        }
        let (version_path, node_path) = match (version, abs_path) {
            (VersionSelector::Name(_), None) => {
                return Err(Thrown::new(
                    "InvalidArgumentException",
                    "To restore version by version name you need to specify the path to the node you want to restore to this name",
                    0,
                ));
            }
            (VersionSelector::Name(name), Some(abs_path)) => {
                let version = self.get_version_history(abs_path)?.get_version(name)?;
                (version.get_path()?, abs_path.to_owned())
            }
            (VersionSelector::Versions(_), _) => {
                return Err(NotImplementedException::thrown(
                    "TODO: implement restoring a list of versions",
                ));
            }
            (VersionSelector::Version(_), Some(_)) => {
                return Err(NotImplementedException::thrown(
                    "TODO: implement restoring a version to a specified path",
                ));
            }
            (VersionSelector::Version(version), None) => {
                let id = version
                    .get_containing_history()?
                    .get_versionable_identifier()?;
                let node = self
                    .object_manager
                    .get_node_by_identifier(&id, NodeClass::Node)?;
                (version.get_path()?, node.get_path()?)
            }
        };
        self.object_manager
            .restore(remove_existing, &version_path, &node_path)?;
        set_cached_predecessors_dirty(&self.object_manager, &version_path)?;
        self.notify_history(&version_path)
    }

    fn restore_by_label(
        &self,
        abs_path: &str,
        version_label: &str,
        remove_existing: bool,
    ) -> Result<(), Thrown> {
        let version = self
            .get_version_history(abs_path)?
            .get_version_by_label(version_label)?;
        self.restore(remove_existing, &VersionSelector::Version(version), None)
    }

    fn merge(
        &self,
        _source: &MergeSource,
        _src_workspace: Option<&str>,
        _best_effort: bool,
        _is_shallow: bool,
    ) -> Result<NamedIter<Arc<dyn NodeInterface>>, Thrown> {
        Err(NotImplementedException::thrown(""))
    }

    fn done_merge(
        &self,
        _abs_path: &str,
        _version: &Arc<dyn VersionInterface>,
    ) -> Result<(), Thrown> {
        Err(NotImplementedException::thrown(""))
    }

    fn cancel_merge(
        &self,
        _abs_path: &str,
        _version: &Arc<dyn VersionInterface>,
    ) -> Result<(), Thrown> {
        Err(NotImplementedException::thrown(""))
    }

    fn create_configuration(
        &self,
        _abs_path: &str,
        _baseline: &Arc<dyn VersionInterface>,
    ) -> Result<Arc<dyn NodeInterface>, Thrown> {
        Err(NotImplementedException::thrown(""))
    }

    fn set_activity(
        &self,
        _activity: &Arc<dyn NodeInterface>,
    ) -> Result<Arc<dyn NodeInterface>, Thrown> {
        Err(NotImplementedException::thrown(""))
    }

    fn get_activity(&self) -> Result<Option<Arc<dyn NodeInterface>>, Thrown> {
        Err(NotImplementedException::thrown(""))
    }

    fn create_activity(&self, _title: &str) -> Result<Arc<dyn NodeInterface>, Thrown> {
        Err(NotImplementedException::thrown(""))
    }

    fn remove_activity(&self, _activity_node: &Arc<dyn NodeInterface>) -> Result<(), Thrown> {
        Err(NotImplementedException::thrown(""))
    }
}
