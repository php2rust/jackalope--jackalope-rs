//! Upstream: jackalope/jackalope src/Jackalope/Transport/NodeTypeManagementInterface.php

use std::sync::Arc;

use php_value::Thrown;
use php2rust_phpcr::node_type::NodeTypeDefinitionInterface;

use crate::transport::TransportInterface;

/// Registers node types.
pub trait NodeTypeManagementInterface: TransportInterface {
    /// Registers node types.
    fn register_node_types(
        &self,
        types: &[Arc<dyn NodeTypeDefinitionInterface>],
        allow_update: bool,
    ) -> Result<(), Thrown>;
}
