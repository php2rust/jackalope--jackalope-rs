//! Upstream: jackalope/jackalope src/Jackalope/Transport/NodeTypeFilterInterface.php

use php2rs_compatibility_tools::value::Thrown;

use crate::RawNode;
use crate::transport::TransportInterface;

/// Filters nodes by type in the backend, so that not all are fetched.
pub trait NodeTypeFilterInterface: TransportInterface {
    /// The nodes at `paths` that have one of the types, with their paths.
    fn get_nodes_filtered(
        &self,
        paths: &[String],
        type_filter: &[String],
    ) -> Result<Vec<(String, RawNode)>, Thrown>;

    /// The `names` of children of `parent_path` that have one of the types.
    fn filter_child_node_names_by_type(
        &self,
        parent_path: &str,
        names: &[String],
        type_filter: &[String],
    ) -> Result<Vec<String>, Thrown>;
}
