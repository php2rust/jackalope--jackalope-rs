//! Upstream: jackalope/jackalope src/Jackalope/Transport/TransportInterface.php

use std::sync::{Arc, Weak};

use php2rs_compatibility_tools::value::stream::Resource;
use php2rs_compatibility_tools::value::{PhpArray, Thrown};
use php2rs_phpcr_phpcr::{CredentialsInterface, OneOrMany};

use crate::RawNode;
use crate::node_type::{NodeTypeData, NodeTypeManager};
use crate::transport::OptionalInterfaces;

/// The connection of Jackalope to a backend.
///
/// These methods read data. What else a backend can do is in the
/// [`OptionalInterfaces`].
pub trait TransportInterface: OptionalInterfaces {
    /// The descriptors of the repository, with the constants of
    /// `RepositoryInterface` as keys.
    fn get_repository_descriptors(&self) -> Result<PhpArray, Thrown>;

    /// The names of the workspaces that the user can log in to.
    fn get_accessible_workspace_names(&self) -> Result<Vec<String>, Thrown>;

    /// Logs in and gives the name of the workspace. Without a name it is the
    /// default workspace.
    fn login(
        &self,
        credentials: Option<&Arc<dyn CredentialsInterface>>,
        workspace_name: Option<&str>,
    ) -> Result<String, Thrown>;

    /// Ends the login.
    fn logout(&self) -> Result<(), Thrown>;

    /// The prefixes of the backend and their namespaces.
    fn get_namespaces(&self) -> Result<Vec<(String, String)>, Thrown>;

    /// The data of the node at `path`. `ItemNotFoundException` if there is
    /// none.
    fn get_node(&self, path: &str) -> Result<RawNode, Thrown>;

    /// The data of the nodes at `paths`, with their paths. A node that does
    /// not exist is not in the result; children that were also fetched can be.
    fn get_nodes(&self, paths: &[String]) -> Result<Vec<(String, RawNode)>, Thrown>;

    /// The data of the nodes with these identifiers, with their paths.
    fn get_nodes_by_identifier(
        &self,
        identifiers: &[String],
    ) -> Result<Vec<(String, RawNode)>, Thrown>;

    /// The data of the property at `path`, in the form of a node with only
    /// this property.
    fn get_property(&self, path: &str) -> Result<RawNode, Thrown>;

    /// The data of the node with this identifier. The key `:jcr:path` has the
    /// path of the node.
    fn get_node_by_identifier(&self, uuid: &str) -> Result<RawNode, Thrown>;

    /// The path of the node with this identifier, in the given workspace or
    /// the current one.
    fn get_node_path_for_identifier(
        &self,
        uuid: &str,
        workspace: Option<&str>,
    ) -> Result<String, Thrown>;

    /// The data of the binary property at `path`: one stream, or a list for a
    /// property with many values.
    fn get_binary_stream(&self, path: &str) -> Result<OneOrMany<Resource>, Thrown>;

    /// The paths of the properties that refer to the node at `path`, all or
    /// those with this name.
    fn get_references(&self, path: &str, name: Option<&str>) -> Result<Vec<String>, Thrown>;

    /// The paths of the properties that refer weakly to the node at `path`.
    fn get_weak_references(&self, path: &str, name: Option<&str>) -> Result<Vec<String>, Thrown>;

    /// Gives the transport the node types of the session.
    fn set_node_type_manager(&self, node_type_manager: Weak<NodeTypeManager>);

    /// The node types with these names, or all for an empty list.
    fn get_node_types(&self, node_types: &[String]) -> Result<Vec<NodeTypeData>, Thrown>;

    /// Sets how many levels of children the transport fetches with a node.
    fn set_fetch_depth(&self, depth: i64);

    /// How many levels of children the transport fetches with a node.
    fn get_fetch_depth(&self) -> i64;

    /// Sets whether the transport updates `jcr:lastModified` by itself.
    fn set_auto_last_modified(&self, auto_last_modified: bool);

    /// Whether the transport updates `jcr:lastModified` by itself.
    fn get_auto_last_modified(&self) -> bool;
}
