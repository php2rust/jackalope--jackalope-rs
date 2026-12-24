//! Upstream: jackalope/jackalope src/Jackalope/Transport/VersioningInterface.php

use php2rs_compatibility_tools::value::Thrown;

use crate::transport::TransportInterface;

/// Has versions of nodes.
pub trait VersioningInterface: TransportInterface {
    /// Checks the node in and gives the path of the new version.
    fn checkin_item(&self, path: &str) -> Result<String, Thrown>;

    /// Checks the node out.
    fn checkout_item(&self, path: &str) -> Result<(), Thrown>;

    /// Restores the node at `path` to the version at `version_path`.
    fn restore_item(
        &self,
        remove_existing: bool,
        version_path: &str,
        path: &str,
    ) -> Result<(), Thrown>;

    /// Removes a version from the history at `version_path`.
    fn remove_version(&self, version_path: &str, version_name: &str) -> Result<(), Thrown>;

    /// Adds a label to the version at `version_path`.
    fn add_version_label(
        &self,
        version_path: &str,
        label: &str,
        move_label: bool,
    ) -> Result<(), Thrown>;

    /// Removes a label from the version at `version_path`.
    fn remove_version_label(&self, version_path: &str, label: &str) -> Result<(), Thrown>;
}
