//! Upstream: jackalope/jackalope src/Jackalope/Transport/PermissionInterface.php

use php2rs_compatibility_tools::value::Thrown;

use crate::transport::TransportInterface;

/// Knows the permissions of the user.
pub trait PermissionInterface: TransportInterface {
    /// The permissions for the node at `path`: `add_node`, `read`, `remove`,
    /// `set_property`.
    fn get_permissions(&self, path: &str) -> Result<Vec<String>, Thrown>;
}
