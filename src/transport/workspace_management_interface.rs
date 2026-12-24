//! Upstream: jackalope/jackalope src/Jackalope/Transport/WorkspaceManagementInterface.php

use php2rs_compatibility_tools::value::Thrown;

use crate::transport::TransportInterface;

/// Creates and deletes workspaces.
pub trait WorkspaceManagementInterface: TransportInterface {
    /// Creates a workspace, as a copy of `src_workspace` if there is one.
    fn create_workspace(&self, name: &str, src_workspace: Option<&str>) -> Result<(), Thrown>;

    /// Deletes a workspace with all its content.
    fn delete_workspace(&self, name: &str) -> Result<(), Thrown>;
}
