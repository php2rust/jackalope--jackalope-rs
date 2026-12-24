//! Upstream: jackalope/jackalope src/Jackalope/Version/VersionHistory.php

use std::sync::{Arc, MutexGuard};

use indexmap::IndexMap;
use php2rs_compatibility_tools::value::Thrown;
use php2rs_phpcr_phpcr::poison::IgnorePoison;
use php2rs_phpcr_phpcr::version::{VersionException, VersionHistoryInterface, VersionInterface};
use php2rs_phpcr_phpcr::{
    ExceptionClass, ItemInterface, NamedIter, NodeInterface, named_items, node_of,
};

use crate::item::Item;
use crate::object_manager::own_node;
use crate::support::text;
use crate::{Node, NodeClass};

/// Versions by their names or labels.
type Versions = IndexMap<String, Arc<dyn VersionInterface>>;

/// What a version history keeps of its versions.
#[derive(Debug, Default)]
pub struct HistoryCache {
    versions: Option<Versions>,
    linear_versions: Option<Versions>,
    version_labels: Option<Versions>,
}

impl Node {
    fn cache(&self) -> MutexGuard<'_, HistoryCache> {
        self.history.lock().ignore_poison()
    }

    /// Forgets the versions and labels.
    pub fn notify_history_changed(&self) {
        *self.cache() = HistoryCache::default();
    }

    fn all_versions(&self) -> Result<Versions, Thrown> {
        if let Some(versions) = &self.cache().versions {
            return Ok(versions.clone());
        }
        let root = self.get_root_version()?;
        let mut versions = Versions::new();
        versions.insert(root.get_name()?, Arc::clone(&root));
        add_eventual_successors(&mut versions, root.as_ref())?;
        self.cache().versions = Some(versions.clone());
        Ok(versions)
    }

    fn all_linear_versions(&self) -> Result<Versions, Thrown> {
        if let Some(versions) = &self.cache().linear_versions {
            return Ok(versions.clone());
        }
        let mut versions = Versions::new();
        let mut next = Some(self.get_root_version()?);
        while let Some(version) = next {
            next = version.get_linear_successor()?;
            versions.insert(version.get_name()?, version);
        }
        self.cache().linear_versions = Some(versions.clone());
        Ok(versions)
    }

    fn labels(&self) -> Result<Versions, Thrown> {
        if let Some(labels) = &self.cache().version_labels {
            return Ok(labels.clone());
        }
        let object_manager = self.core().object_manager()?;
        let mut labels = Versions::new();
        let node = NodeInterface::get_node(self, "jcr:versionLabels")?;
        for entry in node.get_properties(None)? {
            let (_, property) = entry?;
            let name = property.get_name()?;
            if name == "jcr:primaryType" {
                continue;
            }
            let value = property.get_value()?;
            let id = node_of(&value)
                .ok_or_else(|| {
                    Thrown::new(
                        "Error",
                        format!(
                            "Call to a member function getIdentifier() on {}",
                            value.debug_type()
                        ),
                        0,
                    )
                })?
                .get_identifier()?;
            let version = object_manager.get_node_by_identifier(&id, NodeClass::Version)?;
            labels.insert(name, version);
        }
        self.cache().version_labels = Some(labels.clone());
        Ok(labels)
    }
}

/// `VersionHistory::getEventualSuccessors()`
fn add_eventual_successors(
    versions: &mut Versions,
    version: &dyn VersionInterface,
) -> Result<(), Thrown> {
    for successor in version.get_successors()? {
        versions.insert(successor.get_name()?, Arc::clone(&successor));
        add_eventual_successors(versions, successor.as_ref())?;
    }
    Ok(())
}

fn frozen_nodes(versions: &Versions) -> Result<NamedIter<Arc<dyn NodeInterface>>, Thrown> {
    let nodes = versions
        .values()
        .map(|version| Ok((version.get_name()?, version.get_frozen_node()?)))
        .collect::<Result<_, Thrown>>()?;
    Ok(named_items(nodes))
}

fn no_label(label: &str) -> Thrown {
    VersionException::thrown(format!("No label '{label}'"))
}

impl VersionHistoryInterface for Node {
    fn get_versionable_identifier(&self) -> Result<String, Thrown> {
        text(&self.get_property_value("jcr:versionableUuid", None)?)
    }

    fn get_root_version(&self) -> Result<Arc<dyn VersionInterface>, Thrown> {
        let version = self.core().object_manager()?.get_node(
            "jcr:rootVersion",
            &self.get_path()?,
            NodeClass::Version,
        )?;
        Ok(version)
    }

    fn get_all_linear_versions(&self) -> Result<NamedIter<Arc<dyn VersionInterface>>, Thrown> {
        Ok(named_items(
            self.all_linear_versions()?.into_iter().collect(),
        ))
    }

    fn get_all_versions(&self) -> Result<NamedIter<Arc<dyn VersionInterface>>, Thrown> {
        Ok(named_items(self.all_versions()?.into_iter().collect()))
    }

    fn get_all_linear_frozen_nodes(&self) -> Result<NamedIter<Arc<dyn NodeInterface>>, Thrown> {
        frozen_nodes(&self.all_linear_versions()?)
    }

    fn get_all_frozen_nodes(&self) -> Result<NamedIter<Arc<dyn NodeInterface>>, Thrown> {
        frozen_nodes(&self.all_versions()?)
    }

    fn get_version(&self, version_name: &str) -> Result<Arc<dyn VersionInterface>, Thrown> {
        self.all_versions()?
            .get(version_name)
            .cloned()
            .ok_or_else(|| VersionException::thrown(format!("No version '{version_name}'")))
    }

    fn get_version_by_label(&self, label: &str) -> Result<Arc<dyn VersionInterface>, Thrown> {
        self.labels()?
            .get(label)
            .cloned()
            .ok_or_else(|| no_label(label))
    }

    fn add_version_label(
        &self,
        version_name: &str,
        label: &str,
        move_label: bool,
    ) -> Result<(), Thrown> {
        let mut labels = self.labels()?;
        let version = self.get_version(version_name)?;
        self.core()
            .object_manager()?
            .add_version_label(&version.get_path()?, label, move_label)?;
        labels.insert(label.to_owned(), version);
        self.cache().version_labels = Some(labels);
        Ok(())
    }

    fn remove_version_label(&self, label: &str) -> Result<(), Thrown> {
        let mut labels = self.labels()?;
        let version = labels.get(label).ok_or_else(|| no_label(label))?;
        self.core()
            .object_manager()?
            .remove_version_label(&version.get_path()?, label)?;
        labels.shift_remove(label);
        self.cache().version_labels = Some(labels);
        Ok(())
    }

    fn has_version_label(
        &self,
        label: &str,
        version: Option<&Arc<dyn VersionInterface>>,
    ) -> Result<bool, Thrown> {
        Ok(self
            .get_version_labels(version)?
            .iter()
            .any(|own| own == label))
    }

    fn get_version_labels(
        &self,
        version: Option<&Arc<dyn VersionInterface>>,
    ) -> Result<Vec<String>, Thrown> {
        let labels = self.labels()?;
        let Some(version) = version else {
            return Ok(labels.into_keys().collect());
        };
        let id = version.get_identifier()?;
        let mut is_in_history = false;
        for own in self.all_versions()?.values() {
            if own.get_identifier()? == id {
                is_in_history = true;
                break;
            }
        }
        if !is_in_history {
            return Err(VersionException::thrown(format!(
                "Version {id} not found in history of {}",
                self.get_path()?
            )));
        }
        let mut result = Vec::new();
        for (label, own) in labels {
            if own.get_identifier()? == id {
                result.push(label);
            }
        }
        Ok(result)
    }

    fn remove_version(&self, version_name: &str) -> Result<(), Thrown> {
        let version = own_node(&(self.get_version(version_name)? as _))?;
        let object_manager = self.core().object_manager()?;
        let path = self.get_path()?;
        version.set_cached_predecessors_dirty()?;
        version.set_cached_successors_dirty()?;
        object_manager.remove_version(&path, version_name)?;
        if let Some(versions) = &mut self.cache().versions {
            versions.shift_remove(version_name);
        }
        Ok(())
    }
}
