//! Upstream: jackalope/jackalope src/Jackalope/Transport/AbstractReadLoggingWrapper.php

use std::iter;
use std::sync::{Arc, Weak};

use php2rs_compatibility_tools::value::stream::Resource;
use php2rs_compatibility_tools::value::{PhpArray, Thrown, Value};
use php2rs_phpcr_phpcr::{CredentialsInterface, OneOrMany};

use crate::RawNode;
use crate::node_type::{NodeTypeData, NodeTypeManager};
use crate::transport::logging::LoggerInterface;
use crate::transport::{OptionalInterfaces, TransportInterface};

/// Logs the calls that read data from a transport.
///
/// A type that implements this trait is a [`TransportInterface`]. It also
/// says which [`OptionalInterfaces`] it has.
pub trait AbstractReadLoggingWrapper: OptionalInterfaces {
    /// The transport that does the work.
    fn transport(&self) -> &Arc<dyn TransportInterface>;

    /// The logger that gets the calls.
    fn logger(&self) -> &Arc<dyn LoggerInterface>;
}

/// Tells the logger about a call that reads nodes, with the fetch depth.
fn start_with_depth<T: AbstractReadLoggingWrapper>(wrapper: &T, method: &str, params: PhpArray) {
    let depth = Value::Int(wrapper.transport().get_fetch_depth());
    wrapper.logger().start_call(
        method,
        Some(params),
        Some(iter::once(("fetchDepth", depth)).collect()),
    );
}

/// The arguments of a call. An optional argument that is not given is not in
/// the list.
fn arguments(first: &str, second: Option<&str>) -> PhpArray {
    PhpArray::list([Some(first), second].into_iter().flatten().map(Value::from))
}

/// The arguments of a call with a list.
fn list_argument(list: &[String]) -> PhpArray {
    let list = list.iter().map(|text| Value::from(text.as_str()));
    PhpArray::list([Value::Array(PhpArray::list(list))])
}

impl<T: AbstractReadLoggingWrapper> TransportInterface for T {
    fn get_repository_descriptors(&self) -> Result<PhpArray, Thrown> {
        self.transport().get_repository_descriptors()
    }

    fn get_accessible_workspace_names(&self) -> Result<Vec<String>, Thrown> {
        self.transport().get_accessible_workspace_names()
    }

    fn login(
        &self,
        credentials: Option<&Arc<dyn CredentialsInterface>>,
        workspace_name: Option<&str>,
    ) -> Result<String, Thrown> {
        self.transport().login(credentials, workspace_name)
    }

    fn logout(&self) -> Result<(), Thrown> {
        self.transport().logout()
    }

    fn get_namespaces(&self) -> Result<Vec<(String, String)>, Thrown> {
        self.transport().get_namespaces()
    }

    fn get_node(&self, path: &str) -> Result<RawNode, Thrown> {
        start_with_depth(self, "getNode", arguments(path, None));
        let result = self.transport().get_node(path)?;
        self.logger().stop_call();
        Ok(result)
    }

    fn get_nodes(&self, paths: &[String]) -> Result<Vec<(String, RawNode)>, Thrown> {
        start_with_depth(self, "getNodes", list_argument(paths));
        let result = self.transport().get_nodes(paths)?;
        self.logger().stop_call();
        Ok(result)
    }

    fn get_nodes_by_identifier(
        &self,
        identifiers: &[String],
    ) -> Result<Vec<(String, RawNode)>, Thrown> {
        start_with_depth(self, "getNodesByIdentifier", list_argument(identifiers));
        let result = self.transport().get_nodes_by_identifier(identifiers)?;
        self.logger().stop_call();
        Ok(result)
    }

    fn get_property(&self, path: &str) -> Result<RawNode, Thrown> {
        start_with_depth(self, "getProperty", arguments(path, None));
        let result = self.transport().get_property(path)?;
        self.logger().stop_call();
        Ok(result)
    }

    fn get_node_by_identifier(&self, uuid: &str) -> Result<RawNode, Thrown> {
        start_with_depth(self, "getNodeByIdentifier", arguments(uuid, None));
        let result = self.transport().get_node_by_identifier(uuid)?;
        self.logger().stop_call();
        Ok(result)
    }

    fn get_node_path_for_identifier(
        &self,
        uuid: &str,
        workspace: Option<&str>,
    ) -> Result<String, Thrown> {
        self.logger().start_call(
            "getNodePathForIdentifier",
            Some(arguments(uuid, workspace)),
            None,
        );
        let result = self
            .transport()
            .get_node_path_for_identifier(uuid, workspace)?;
        self.logger().stop_call();
        Ok(result)
    }

    fn get_binary_stream(&self, path: &str) -> Result<OneOrMany<Resource>, Thrown> {
        self.logger()
            .start_call("getBinaryStream", Some(arguments(path, None)), None);
        let result = self.transport().get_binary_stream(path)?;
        self.logger().stop_call();
        Ok(result)
    }

    fn get_references(&self, path: &str, name: Option<&str>) -> Result<Vec<String>, Thrown> {
        self.logger()
            .start_call("getReferences", Some(arguments(path, name)), None);
        let result = self.transport().get_references(path, name)?;
        self.logger().stop_call();
        Ok(result)
    }

    fn get_weak_references(&self, path: &str, name: Option<&str>) -> Result<Vec<String>, Thrown> {
        self.logger()
            .start_call("getWeakReferences", Some(arguments(path, name)), None);
        let result = self.transport().get_weak_references(path, name)?;
        self.logger().stop_call();
        Ok(result)
    }

    fn set_node_type_manager(&self, node_type_manager: Weak<NodeTypeManager>) {
        self.transport().set_node_type_manager(node_type_manager);
    }

    fn get_node_types(&self, node_types: &[String]) -> Result<Vec<NodeTypeData>, Thrown> {
        self.logger()
            .start_call("getNodeTypes", Some(list_argument(node_types)), None);
        let result = self.transport().get_node_types(node_types)?;
        self.logger().stop_call();
        Ok(result)
    }

    fn set_fetch_depth(&self, depth: i64) {
        self.transport().set_fetch_depth(depth);
    }

    fn get_fetch_depth(&self) -> i64 {
        self.transport().get_fetch_depth()
    }

    fn set_auto_last_modified(&self, auto_last_modified: bool) {
        self.transport().set_auto_last_modified(auto_last_modified);
    }

    fn get_auto_last_modified(&self) -> bool {
        self.transport().get_auto_last_modified()
    }
}
