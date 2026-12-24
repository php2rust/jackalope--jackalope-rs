//! Upstream: jackalope/jackalope src/Jackalope/Transport/NodeTypeCndManagementInterface.php

use php2rs_compatibility_tools::value::Thrown;

use crate::transport::TransportInterface;

/// Registers node types that are written in CND.
pub trait NodeTypeCndManagementInterface: TransportInterface {
    /// Registers the node types of the text `cnd`.
    fn register_node_types_cnd(&self, cnd: &str, allow_update: bool) -> Result<(), Thrown>;
}
