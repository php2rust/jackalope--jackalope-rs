//! A transport that keeps the nodes in memory and logs what jackalope asks
//! for: `oracle/recorders/lib/memory_transport.php` in Rust.
//!
//! Upstream: none

use std::any::Any;
use std::collections::BTreeMap;
use std::mem;
use std::sync::{Arc, Mutex, Weak};
use std::time::{SystemTime, UNIX_EPOCH};

use indexmap::IndexMap;
use php2rs_compatibility_tools::value::stream::{Resource, stream_get_contents, temp_stream};
use php2rs_compatibility_tools::value::{PhpArray, Thrown, Value};
use php2rs_jackalope_jackalope::lock::Lock;
use php2rs_jackalope_jackalope::node_type::{
    NodeProcessor, NodeTypeData, NodeTypeManager, NodeTypeXmlConverter,
};
use php2rs_jackalope_jackalope::observation::{Event, EventFilter};
use php2rs_jackalope_jackalope::query::{Query, RawRow};
use php2rs_jackalope_jackalope::transport::{
    AddNodeOperation, BaseTransport, LockingInterface, MoveNodeOperation,
    NodeTypeManagementInterface, ObservationInterface, OptionalInterfaces, PermissionInterface,
    QueryInterface, RemoveNodeOperation, RemovePropertyOperation, TransactionInterface,
    TransportInterface, VersioningInterface, WorkspaceManagementInterface, WritingInterface,
};
use php2rs_jackalope_jackalope::{Item as _, Node, RawNode};
use php2rs_phpcr_phpcr::lock::LockException;
use php2rs_phpcr_phpcr::node_type::{NoSuchNodeTypeException, NodeTypeDefinitionInterface};
use php2rs_phpcr_phpcr::observation::{EventFilterInterface, EventInterface};
use php2rs_phpcr_phpcr::version::VersionException;
use php2rs_phpcr_phpcr::{
    CredentialsInterface, ExceptionClass, ItemInterface, ItemNotFoundException, Iter,
    LoginException, NoSuchWorkspaceException, NodeInterface, OneOrMany, PathNotFoundException,
    PropertyInterface, PropertyType, SessionInterface, items,
};
use php2rs_phpcr_phpcr_utils::PathHelper;

use crate::scenario_support::{Show, show_all};
use crate::support::{strings, xml};

/// The type and the value of each property of a node.
type Properties = IndexMap<String, (i64, Value)>;
type Nodes = IndexMap<String, Properties>;

/// An event of a scenario.
#[derive(Debug, Clone, Default)]
pub struct EventData {
    pub r#type: i64,
    pub path: String,
    pub at: i64,
    pub user: String,
    pub identifier: Option<String>,
    pub user_data: Option<String>,
    pub info: Vec<(String, String)>,
    pub mixins: Vec<String>,
}

#[derive(Debug)]
struct State {
    nodes: Nodes,
    log: Vec<String>,
    rows: Vec<RawRow>,
    events: Vec<EventData>,
    permissions: Vec<String>,
    workspaces: Vec<String>,
    namespaces: IndexMap<String, String>,
    locks: BTreeMap<String, bool>,
    registered: Vec<NodeTypeData>,
    backup: Option<Nodes>,
    histories: usize,
    node_type_manager: Weak<NodeTypeManager>,
}

#[derive(Debug)]
pub struct MemoryTransport {
    base: BaseTransport,
    state: Mutex<State>,
}

fn name(value: &str) -> (i64, Value) {
    (PropertyType::NAME, Value::from(value))
}

fn string(value: &str) -> (i64, Value) {
    (PropertyType::STRING, Value::from(value))
}

fn reference(value: &str) -> (i64, Value) {
    (PropertyType::REFERENCE, Value::from(value))
}

fn list(values: &[String]) -> Value {
    Value::Array(PhpArray::list(
        values.iter().map(|value| Value::from(value.as_str())),
    ))
}

fn typed(r#type: &str) -> Properties {
    IndexMap::from([("jcr:primaryType".to_owned(), name(r#type))])
}

/// The texts of a value or of a list of values.
fn texts(value: Option<&(i64, Value)>) -> Vec<String> {
    let text = |value: &Value| {
        value
            .to_php_string()
            .unwrap()
            .to_string_lossy()
            .into_owned()
    };
    match value {
        None => Vec::new(),
        Some((_, Value::Array(values))) => values.values().map(text).collect(),
        Some((_, value)) => vec![text(value)],
    }
}

fn no_node(path: &str) -> Thrown {
    PathNotFoundException::thrown(format!("no node at {path}"))
}

fn parent(path: &str) -> String {
    PathHelper::get_parent_path(path).unwrap()
}

fn node_name(path: &str) -> String {
    PathHelper::get_node_name(path).unwrap()
}

impl State {
    fn children(&self, path: &str) -> Vec<String> {
        self.nodes
            .keys()
            .filter(|child| *child != "/" && parent(child) == path)
            .map(|child| node_name(child))
            .collect()
    }

    fn data(&self, path: &str) -> RawNode {
        let mut data = RawNode::new();
        for (name, (r#type, value)) in &self.nodes[path] {
            if *r#type == PropertyType::BINARY {
                let length = |value: &Value| {
                    let bytes = value.to_php_string().unwrap();
                    Value::from(i64::try_from(bytes.as_bytes().len()).unwrap())
                };
                let length = match value {
                    Value::Array(values) => {
                        Value::Array(PhpArray::list(values.values().map(length)))
                    }
                    value => length(value),
                };
                data.set(format!(":{name}"), length);
                continue;
            }
            data.set(name.as_str(), value.clone());
            data.set(
                format!(":{name}"),
                PropertyType::name_from_value(*r#type).unwrap(),
            );
        }
        for name in self.children(path) {
            data.set_node(name, RawNode::new());
        }
        data
    }

    fn find(&self, uuid: &str) -> Option<String> {
        let mut nodes = self.nodes.iter();
        nodes
            .find(|(_, properties)| texts(properties.get("jcr:uuid")) == [uuid])
            .map(|(path, _)| path.clone())
    }

    fn text(&self, path: &str, property: &str) -> String {
        texts(self.nodes[path].get(property)).remove(0)
    }

    fn exists(&self, path: &str) -> Result<(), Thrown> {
        if self.nodes.contains_key(path) {
            Ok(())
        } else {
            Err(no_node(path))
        }
    }

    /// The paths of a node and of the nodes below it.
    fn tree(&self, path: &str) -> Vec<String> {
        let below = format!("{path}/");
        let nodes = self.nodes.keys();
        nodes
            .filter(|node| *node == path || node.starts_with(&below))
            .cloned()
            .collect()
    }

    fn delete(&mut self, path: &str) {
        for node in self.tree(path) {
            self.nodes.shift_remove(&node);
        }
    }

    fn is_locked(&self, path: &str) -> bool {
        self.locks
            .iter()
            .any(|(lock, deep)| lock == path || *deep && path.starts_with(&format!("{lock}/")))
    }

    fn make_versionable(&mut self, path: &str) {
        let node = &self.nodes[path];
        let mixins = texts(node.get("jcr:mixinTypes"));
        if !mixins.iter().any(|mixin| mixin == "mix:versionable")
            || node.contains_key("jcr:versionHistory")
        {
            return;
        }
        self.histories += 1;
        let id = format!("h{}", self.histories);
        let history = format!("/jcr:system/jcr:versionStorage/{id}");
        let uuid = self.text(path, "jcr:uuid");
        for (path, r#type) in [
            ("/jcr:system", "rep:system"),
            ("/jcr:system/jcr:versionStorage", "rep:versionStorage"),
        ] {
            self.nodes
                .entry(path.to_owned())
                .or_insert_with(|| typed(r#type));
        }
        let mut properties = typed("nt:versionHistory");
        properties.insert("jcr:uuid".to_owned(), string(&id));
        properties.insert("jcr:versionableUuid".to_owned(), string(&uuid));
        self.nodes.insert(history.clone(), properties);
        self.nodes.insert(
            format!("{history}/jcr:versionLabels"),
            typed("nt:versionLabels"),
        );
        self.add_version(&history, "jcr:rootVersion", &[], Properties::new());
        let root = format!("{id}-jcr:rootVersion");
        let node = &mut self.nodes[path];
        node.insert("jcr:versionHistory".to_owned(), reference(&id));
        node.insert("jcr:baseVersion".to_owned(), reference(&root));
        node.insert(
            "jcr:predecessors".to_owned(),
            (PropertyType::REFERENCE, list(&[root])),
        );
        node.insert(
            "jcr:isCheckedOut".to_owned(),
            (PropertyType::BOOLEAN, Value::from(true)),
        );
    }

    fn add_version(
        &mut self,
        history: &str,
        version: &str,
        predecessors: &[String],
        frozen: Properties,
    ) {
        let id = node_name(history);
        let mut properties = typed("nt:version");
        properties.insert("jcr:uuid".to_owned(), string(&format!("{id}-{version}")));
        properties.insert(
            "jcr:created".to_owned(),
            (
                PropertyType::DATE,
                Value::from("2020-01-02T03:04:05.000+00:00"),
            ),
        );
        for (name, links) in [("jcr:predecessors", predecessors), ("jcr:successors", &[])] {
            properties.insert(name.to_owned(), (PropertyType::REFERENCE, list(links)));
        }
        self.nodes
            .insert(format!("{history}/{version}"), properties);
        let mut properties = typed("nt:frozenNode");
        properties.insert(
            "jcr:uuid".to_owned(),
            string(&format!("{id}-{version}-frozen")),
        );
        properties.extend(frozen);
        self.nodes
            .insert(format!("{history}/{version}/jcr:frozenNode"), properties);
    }

    /// The properties whose names do, or do not, start with `jcr:`.
    fn properties(&self, path: &str, jcr: bool) -> Properties {
        let properties = self.nodes[path].iter();
        properties
            .filter(|(name, _)| name.starts_with("jcr:") == jcr)
            .map(|(name, property)| (name.clone(), property.clone()))
            .collect()
    }
}

impl Default for MemoryTransport {
    fn default() -> Self {
        Self::new()
    }
}

impl MemoryTransport {
    pub fn new() -> Self {
        Self {
            base: BaseTransport::default(),
            state: Mutex::new(State {
                nodes: IndexMap::from([("/".to_owned(), typed("nt:unstructured"))]),
                log: Vec::new(),
                rows: Vec::new(),
                events: Vec::new(),
                permissions: strings(&["add_node", "read", "remove", "set_property"]),
                workspaces: strings(&["default", "other"]),
                namespaces: IndexMap::from([("my".to_owned(), "http://example.com/my".to_owned())]),
                locks: BTreeMap::new(),
                registered: Vec::new(),
                backup: None,
                histories: 0,
                node_type_manager: Weak::new(),
            }),
        }
    }

    fn with<T>(&self, action: impl FnOnce(&mut State) -> T) -> T {
        action(&mut self.state.lock().unwrap())
    }

    fn log(&self, method: &str, arguments: &[&dyn Show]) {
        let line = format!("{method}({})", show_all(arguments));
        self.with(|state| state.log.push(line));
    }

    /// The calls since the last question.
    pub fn take_log(&self) -> Vec<String> {
        self.with(|state| mem::take(&mut state.log))
    }

    pub fn set_rows(&self, rows: Vec<RawRow>) {
        self.with(|state| state.rows = rows);
    }

    pub fn set_events(&self, events: Vec<EventData>) {
        self.with(|state| state.events = events);
    }

    pub fn set_permissions(&self, permissions: Vec<String>) {
        self.with(|state| state.permissions = permissions);
    }

    /// All nodes with the values of their properties.
    pub fn dump(&self) -> Vec<(String, Vec<(String, Value)>)> {
        self.with(|state| {
            let nodes = state.nodes.iter();
            nodes
                .map(|(path, properties)| {
                    let properties = properties.iter();
                    let values = properties.map(|(name, (_, value))| (name.clone(), value.clone()));
                    (path.clone(), values.collect())
                })
                .collect()
        })
    }

    fn referrers(&self, path: &str, name: Option<&str>, wanted: i64) -> Vec<String> {
        self.with(|state| {
            let uuid = texts(state.nodes[path].get("jcr:uuid"));
            let Some(uuid) = uuid.first() else {
                return Vec::new();
            };
            let mut found = Vec::new();
            for (from, properties) in &state.nodes {
                for (property, value) in properties {
                    if value.0 == wanted
                        && texts(Some(value)).contains(uuid)
                        && name.is_none_or(|name| name == property)
                    {
                        found.push(format!("{}/{property}", from.trim_end_matches('/')));
                    }
                }
            }
            found
        })
    }

    fn process(&self, node: &Arc<dyn NodeInterface>) -> Result<Vec<Arc<AddNodeOperation>>, Thrown> {
        if node.is_node_type("mix:versionable")? {
            // make_versionable() sets what the node type asks for. This makes the uuid.
            node.get_identifier()?;
            return Ok(Vec::new());
        }
        let namespaces = node
            .get_session()?
            .get_workspace()?
            .get_namespace_registry()?
            .get_namespaces()?;
        NodeProcessor::new(
            Some("admin".to_owned()),
            namespaces,
            self.base.get_auto_last_modified(),
        )
        .process(node)
    }

    fn store_node(
        &self,
        path: &str,
        properties: Vec<Arc<dyn PropertyInterface>>,
    ) -> Result<(), Thrown> {
        self.with(|state| {
            state.nodes.entry(path.to_owned()).or_default();
        });
        for property in properties {
            self.store_property(path, property.as_ref())?;
        }
        let values = self.with(|state| {
            state.make_versionable(path);
            let properties = state.nodes[path].iter();
            properties
                .map(|(name, (_, value))| (name.clone(), value.clone()))
                .collect::<Vec<_>>()
        });
        self.log("storeNode", &[&path, &values]);
        Ok(())
    }

    fn store_property(
        &self,
        path: &str,
        property: &dyn PropertyInterface,
    ) -> Result<Value, Thrown> {
        fn value<T>(values: OneOrMany<T>, convert: impl FnMut(T) -> Value) -> Value {
            match values.map(convert) {
                OneOrMany::One(value) => value,
                OneOrMany::Many(values) => Value::Array(PhpArray::list(values)),
            }
        }
        let r#type = property.get_type()?;
        let value = match r#type {
            PropertyType::BINARY => value(property.get_binary()?, |stream| {
                let bytes = stream_get_contents(&stream, None, -1).unwrap().unwrap();
                Value::String(bytes)
            }),
            PropertyType::BOOLEAN => value(property.get_boolean()?, Value::from),
            PropertyType::LONG => value(property.get_long()?, Value::from),
            PropertyType::DOUBLE => value(property.get_double()?, Value::from),
            _ => value(property.get_string()?, Value::String),
        };
        let name = property.get_name()?;
        self.with(|state| state.nodes[path].insert(name, (r#type, value.clone())));
        Ok(value)
    }
}

impl OptionalInterfaces for MemoryTransport {
    fn as_writing(&self) -> Option<&dyn WritingInterface> {
        Some(self)
    }

    fn as_locking(&self) -> Option<&dyn LockingInterface> {
        Some(self)
    }

    fn as_query(&self) -> Option<&dyn QueryInterface> {
        Some(self)
    }

    fn as_transaction(&self) -> Option<&dyn TransactionInterface> {
        Some(self)
    }

    fn as_versioning(&self) -> Option<&dyn VersioningInterface> {
        Some(self)
    }

    fn as_node_type_management(&self) -> Option<&dyn NodeTypeManagementInterface> {
        Some(self)
    }

    fn as_permission(&self) -> Option<&dyn PermissionInterface> {
        Some(self)
    }

    fn as_observation(&self) -> Option<&dyn ObservationInterface> {
        Some(self)
    }

    fn as_workspace_management(&self) -> Option<&dyn WorkspaceManagementInterface> {
        Some(self)
    }
}

impl TransportInterface for MemoryTransport {
    fn get_repository_descriptors(&self) -> Result<PhpArray, Thrown> {
        Ok([
            ("jcr.repository.name", Value::from("memory")),
            ("option.transactions.supported", Value::from(true)),
            ("option.locking.supported", Value::from(true)),
            ("my.list", list(&strings(&["a", "b"]))),
        ]
        .into_iter()
        .collect())
    }

    fn get_accessible_workspace_names(&self) -> Result<Vec<String>, Thrown> {
        Ok(self.with(|state| state.workspaces.clone()))
    }

    fn login(
        &self,
        credentials: Option<&Arc<dyn CredentialsInterface>>,
        workspace_name: Option<&str>,
    ) -> Result<String, Thrown> {
        let credentials = credentials.map(|credentials| format!("{credentials:?}"));
        if credentials.is_some_and(|credentials| credentials.contains("nobody")) {
            return Err(LoginException::thrown("no such user"));
        }
        let name = workspace_name.unwrap_or("default").to_owned();
        if !self.with(|state| state.workspaces.contains(&name)) {
            return Err(NoSuchWorkspaceException::thrown(format!(
                "no workspace {name}"
            )));
        }
        Ok(name)
    }

    fn logout(&self) -> Result<(), Thrown> {
        self.log("logout", &[]);
        Ok(())
    }

    fn get_namespaces(&self) -> Result<Vec<(String, String)>, Thrown> {
        Ok(self.with(|state| state.namespaces.clone().into_iter().collect()))
    }

    fn get_node(&self, path: &str) -> Result<RawNode, Thrown> {
        self.log("getNode", &[&path]);
        self.with(|state| {
            if !state.nodes.contains_key(path) {
                return Err(ItemNotFoundException::thrown(format!("no node at {path}")));
            }
            Ok(state.data(path))
        })
    }

    fn get_nodes(&self, paths: &[String]) -> Result<Vec<(String, RawNode)>, Thrown> {
        self.log("getNodes", &[&paths]);
        Ok(self.with(|state| {
            let mut found = IndexMap::new();
            for path in paths {
                if state.nodes.contains_key(path) {
                    found.insert(path.clone(), state.data(path));
                }
            }
            found.into_iter().collect()
        }))
    }

    fn get_nodes_by_identifier(
        &self,
        identifiers: &[String],
    ) -> Result<Vec<(String, RawNode)>, Thrown> {
        self.log("getNodesByIdentifier", &[&identifiers]);
        Ok(self.with(|state| {
            let mut found = IndexMap::new();
            for uuid in identifiers {
                if let Some(path) = state.find(uuid) {
                    let data = state.data(&path);
                    found.insert(path, data);
                }
            }
            found.into_iter().collect()
        }))
    }

    fn get_property(&self, path: &str) -> Result<RawNode, Thrown> {
        Err(ItemNotFoundException::thrown(format!(
            "no property at {path}"
        )))
    }

    fn get_node_by_identifier(&self, uuid: &str) -> Result<RawNode, Thrown> {
        let path = self.get_node_path_for_identifier(uuid, None)?;
        let mut data = self.with(|state| state.data(&path));
        data.set(":jcr:path", path);
        Ok(data)
    }

    fn get_node_path_for_identifier(
        &self,
        uuid: &str,
        workspace: Option<&str>,
    ) -> Result<String, Thrown> {
        self.log("getNodePathForIdentifier", &[&uuid, &workspace]);
        self.with(|state| state.find(uuid))
            .ok_or_else(|| ItemNotFoundException::thrown(format!("no node with id {uuid}")))
    }

    fn get_binary_stream(&self, path: &str) -> Result<OneOrMany<Resource>, Thrown> {
        self.log("getBinaryStream", &[&path]);
        let (_, value) = self.with(|state| state.nodes[&parent(path)][&node_name(path)].clone());
        let stream = |value: &Value| temp_stream(value.to_php_string().unwrap().as_bytes());
        Ok(match &value {
            Value::Array(values) => OneOrMany::Many(values.values().map(stream).collect()),
            value => OneOrMany::One(stream(value)),
        })
    }

    fn get_references(&self, path: &str, name: Option<&str>) -> Result<Vec<String>, Thrown> {
        Ok(self.referrers(path, name, PropertyType::REFERENCE))
    }

    fn get_weak_references(&self, path: &str, name: Option<&str>) -> Result<Vec<String>, Thrown> {
        Ok(self.referrers(path, name, PropertyType::WEAKREFERENCE))
    }

    fn set_node_type_manager(&self, node_type_manager: Weak<NodeTypeManager>) {
        self.with(|state| state.node_type_manager = node_type_manager);
    }

    fn get_node_types(&self, node_types: &[String]) -> Result<Vec<NodeTypeData>, Thrown> {
        self.log("getNodeTypes", &[&node_types]);
        let document = xml(include_str!("data/nodetypes.xml"));
        let mut types = NodeTypeXmlConverter.get_node_types_from_xml(&document)?;
        types.extend(self.with(|state| state.registered.clone()));
        if node_types.is_empty() {
            return Ok(types);
        }
        types.retain(|r#type| node_types.contains(&r#type.name));
        if types.is_empty() {
            return Err(NoSuchNodeTypeException::thrown(format!(
                "no node type {}",
                node_types.join(", ")
            )));
        }
        Ok(types)
    }

    fn set_fetch_depth(&self, depth: i64) {
        self.base.set_fetch_depth(depth);
    }

    fn get_fetch_depth(&self) -> i64 {
        self.base.get_fetch_depth()
    }

    fn set_auto_last_modified(&self, auto_last_modified: bool) {
        self.base.set_auto_last_modified(auto_last_modified);
    }

    fn get_auto_last_modified(&self) -> bool {
        self.base.get_auto_last_modified()
    }
}

impl WritingInterface for MemoryTransport {
    fn assert_valid_name(&self, name: &str) -> Result<bool, Thrown> {
        self.base.assert_valid_name(name)
    }

    fn copy_node(
        &self,
        src_abs_path: &str,
        dest_abs_path: &str,
        src_workspace: Option<&str>,
    ) -> Result<(), Thrown> {
        self.log("copyNode", &[&src_abs_path, &dest_abs_path, &src_workspace]);
        self.with(|state| {
            state.exists(src_abs_path)?;
            for path in state.tree(src_abs_path) {
                let properties = state.nodes[&path].clone();
                let path = format!("{dest_abs_path}{}", &path[src_abs_path.len()..]);
                state.nodes.insert(path, properties);
            }
            Ok(())
        })
    }

    fn clone_from(
        &self,
        src_workspace: &str,
        src_abs_path: &str,
        dest_abs_path: &str,
        remove_existing: bool,
    ) -> Result<(), Thrown> {
        self.log(
            "cloneFrom",
            &[
                &src_workspace,
                &src_abs_path,
                &dest_abs_path,
                &remove_existing,
            ],
        );
        Ok(())
    }

    fn update_node(&self, node: &Arc<Node>, src_workspace: &str) -> Result<(), Thrown> {
        let node: Arc<dyn NodeInterface> = Arc::clone(node) as _;
        self.log("updateNode", &[&node, &src_workspace]);
        Ok(())
    }

    fn move_nodes(&self, operations: &[Arc<MoveNodeOperation>]) -> Result<(), Thrown> {
        for operation in operations {
            self.move_node_immediately(operation.src_path(), operation.dst_path())?;
        }
        Ok(())
    }

    fn move_node_immediately(&self, src_abs_path: &str, dst_abs_path: &str) -> Result<(), Thrown> {
        self.log("moveNode", &[&src_abs_path, &dst_abs_path]);
        self.with(|state| {
            state.exists(src_abs_path)?;
            for path in state.tree(src_abs_path) {
                let properties = state.nodes.shift_remove(&path).unwrap();
                let path = format!("{dst_abs_path}{}", &path[src_abs_path.len()..]);
                state.nodes.insert(path, properties);
            }
            Ok(())
        })
    }

    fn reorder_children(&self, node: &Arc<Node>) -> Result<(), Thrown> {
        let commands = node.get_order_commands()?;
        self.log("reorderChildren", &[&node.get_path()?, &commands]);
        let path = node.get_path()?;
        let path = path.trim_end_matches('/');
        for name in node.get_node_names(None, None)? {
            let name = name?;
            self.with(|state| {
                for moved in state.tree(&format!("{path}/{name}")) {
                    let properties = state.nodes.shift_remove(&moved).unwrap();
                    state.nodes.insert(moved, properties);
                }
            });
        }
        Ok(())
    }

    fn delete_nodes(&self, operations: &[Arc<RemoveNodeOperation>]) -> Result<(), Thrown> {
        for operation in operations {
            self.delete_node_immediately(operation.src_path())?;
        }
        Ok(())
    }

    fn delete_properties(&self, operations: &[Arc<RemovePropertyOperation>]) -> Result<(), Thrown> {
        for operation in operations {
            self.delete_property_immediately(operation.src_path())?;
        }
        Ok(())
    }

    fn delete_node_immediately(&self, path: &str) -> Result<(), Thrown> {
        self.log("deleteNode", &[&path]);
        self.with(|state| {
            state.exists(path)?;
            state.delete(path);
            Ok(())
        })
    }

    fn delete_property_immediately(&self, path: &str) -> Result<(), Thrown> {
        self.log("deleteProperty", &[&path]);
        self.with(|state| {
            if let Some(node) = state.nodes.get_mut(&parent(path)) {
                node.shift_remove(&node_name(path));
            }
        });
        Ok(())
    }

    fn store_nodes(&self, operations: &[Arc<AddNodeOperation>]) -> Result<(), Thrown> {
        for operation in operations {
            let node = operation.node();
            let own = (node.as_ref() as &dyn Any).downcast_ref::<Node>().unwrap();
            if own.is_deleted() {
                let properties = own.get_properties_for_store_deleted_node()?;
                let properties = properties.into_iter().map(|(_, property)| property as _);
                self.store_node(operation.src_path(), properties.collect())?;
                continue;
            }
            let added = self.process(node)?;
            let properties = node.get_properties(None)?;
            let properties = properties.map(|property| property.map(|(_, property)| property));
            self.store_node(operation.src_path(), properties.collect::<Result<_, _>>()?)?;
            self.store_nodes(&added)?;
        }
        Ok(())
    }

    fn update_properties(&self, node: &Arc<Node>) -> Result<(), Thrown> {
        self.process(&(Arc::clone(node) as _))?;
        let path = node.get_path()?;
        let mut changed = Vec::new();
        for property in node.get_properties(None)? {
            let (name, property) = property?;
            if property.is_new()? || property.is_modified()? {
                let value = self.store_property(&path, property.as_ref())?;
                changed.push((name, value));
            }
        }
        self.with(|state| state.make_versionable(&path));
        self.log("updateProperties", &[&path, &changed]);
        Ok(())
    }

    fn register_namespace(&self, prefix: &str, uri: &str) -> Result<(), Thrown> {
        self.log("registerNamespace", &[&prefix, &uri]);
        self.with(|state| state.namespaces.insert(prefix.to_owned(), uri.to_owned()));
        Ok(())
    }

    fn unregister_namespace(&self, prefix: &str) -> Result<(), Thrown> {
        self.log("unregisterNamespace", &[&prefix]);
        self.with(|state| state.namespaces.shift_remove(prefix));
        Ok(())
    }

    fn prepare_save(&self) -> Result<(), Thrown> {
        self.log("prepareSave", &[]);
        Ok(())
    }

    fn finish_save(&self) -> Result<(), Thrown> {
        self.log("finishSave", &[]);
        Ok(())
    }

    fn rollback_save(&self) -> Result<(), Thrown> {
        self.log("rollbackSave", &[]);
        Ok(())
    }
}

impl VersioningInterface for MemoryTransport {
    fn checkin_item(&self, path: &str) -> Result<String, Thrown> {
        self.log("checkinItem", &[&path]);
        self.with(|state| {
            state.exists(path)?;
            if !state.nodes[path].contains_key("jcr:versionHistory") {
                return Err(VersionException::thrown(format!("not versionable: {path}")));
            }
            let history = state.find(&state.text(path, "jcr:versionHistory")).unwrap();
            let base_id = state.text(path, "jcr:baseVersion");
            let base = state.find(&base_id).unwrap();
            let version = format!("1.{}", state.children(&history).len() - 2);
            let frozen = state.properties(path, false);
            state.add_version(&history, &version, &[base_id], frozen);
            let uuid = format!("{}-{version}", node_name(&history));
            let mut successors = texts(state.nodes[&base].get("jcr:successors"));
            successors.push(uuid.clone());
            state.nodes[&base]["jcr:successors"].1 = list(&successors);
            let node = &mut state.nodes[path];
            node["jcr:baseVersion"].1 = Value::from(uuid);
            node["jcr:predecessors"].1 = list(&[]);
            node["jcr:isCheckedOut"].1 = Value::from(false);
            Ok(format!("{history}/{version}"))
        })
    }

    fn checkout_item(&self, path: &str) -> Result<(), Thrown> {
        self.log("checkoutItem", &[&path]);
        self.with(|state| {
            state.exists(path)?;
            state.nodes[path].insert(
                "jcr:isCheckedOut".to_owned(),
                (PropertyType::BOOLEAN, Value::from(true)),
            );
            Ok(())
        })
    }

    fn restore_item(
        &self,
        remove_existing: bool,
        version_path: &str,
        path: &str,
    ) -> Result<(), Thrown> {
        self.log("restoreItem", &[&remove_existing, &version_path, &path]);
        self.with(|state| {
            state.exists(version_path)?;
            let mut properties = state.properties(path, true);
            properties["jcr:baseVersion"].1 = Value::from(state.text(version_path, "jcr:uuid"));
            properties["jcr:isCheckedOut"].1 = Value::from(false);
            properties.extend(state.properties(&format!("{version_path}/jcr:frozenNode"), false));
            state.nodes[path] = properties;
            Ok(())
        })
    }

    fn remove_version(&self, version_path: &str, version_name: &str) -> Result<(), Thrown> {
        self.log("removeVersion", &[&version_path, &version_name]);
        self.with(|state| {
            let version = format!("{version_path}/{version_name}");
            state.exists(&version)?;
            let uuid = state.text(&version, "jcr:uuid");
            let links = ["jcr:successors", "jcr:predecessors"]
                .map(|name| (name, texts(state.nodes[&version].get(name))));
            for properties in state.nodes.values_mut() {
                for (name, next) in &links {
                    let mut value = texts(properties.get(*name));
                    if value.contains(&uuid) {
                        value.retain(|link| *link != uuid);
                        value.extend(next.iter().cloned());
                        properties[*name].1 = list(&value);
                    }
                }
            }
            state.delete(&version);
            Ok(())
        })
    }

    fn add_version_label(
        &self,
        version_path: &str,
        label: &str,
        move_label: bool,
    ) -> Result<(), Thrown> {
        self.log("addVersionLabel", &[&version_path, &label, &move_label]);
        self.with(|state| {
            let labels = format!("{}/jcr:versionLabels", parent(version_path));
            if state.nodes[&labels].contains_key(label) && !move_label {
                return Err(VersionException::thrown(format!("label exists: {label}")));
            }
            let uuid = state.text(version_path, "jcr:uuid");
            state.nodes[&labels].insert(label.to_owned(), reference(&uuid));
            Ok(())
        })
    }

    fn remove_version_label(&self, version_path: &str, label: &str) -> Result<(), Thrown> {
        self.log("removeVersionLabel", &[&version_path, &label]);
        self.with(|state| {
            let labels = format!("{}/jcr:versionLabels", parent(version_path));
            state.nodes[&labels].shift_remove(label);
        });
        Ok(())
    }
}

impl LockingInterface for MemoryTransport {
    fn lock_node(
        &self,
        abs_path: &str,
        is_deep: bool,
        is_session_scoped: bool,
        timeout_hint: i64,
        owner_info: Option<&str>,
    ) -> Result<Arc<Lock>, Thrown> {
        self.log(
            "lockNode",
            &[
                &abs_path,
                &is_deep,
                &is_session_scoped,
                &timeout_hint,
                &owner_info,
            ],
        );
        self.with(|state| {
            if state.is_locked(abs_path) {
                return Err(LockException::thrown(format!("already locked: {abs_path}")));
            }
            state.locks.insert(abs_path.to_owned(), is_deep);
            Ok(())
        })?;
        let lock = Lock::new();
        lock.set_lock_owner(owner_info.unwrap_or("admin"));
        lock.set_is_deep(is_deep);
        lock.set_node_path(abs_path);
        lock.set_lock_token(&format!("token:{abs_path}"));
        lock.set_is_session_scoped(is_session_scoped);
        lock.set_is_lock_owning_session(true);
        let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
        let now = i64::try_from(now.as_secs()).unwrap();
        lock.set_expire_time((timeout_hint != i64::MAX).then(|| now + timeout_hint));
        Ok(Arc::new(lock))
    }

    fn is_locked(&self, abs_path: &str) -> Result<bool, Thrown> {
        Ok(self.with(|state| state.is_locked(abs_path)))
    }

    fn unlock(&self, abs_path: &str, lock_token: &str) -> Result<(), Thrown> {
        self.log("unlock", &[&abs_path, &lock_token]);
        self.with(|state| state.locks.remove(abs_path));
        Ok(())
    }
}

impl TransactionInterface for MemoryTransport {
    fn begin_transaction(&self) -> Result<Option<String>, Thrown> {
        self.log("beginTransaction", &[]);
        self.with(|state| state.backup = Some(state.nodes.clone()));
        Ok(Some("token".to_owned()))
    }

    fn commit_transaction(&self) -> Result<(), Thrown> {
        self.log("commitTransaction", &[]);
        self.with(|state| state.backup = None);
        Ok(())
    }

    fn rollback_transaction(&self) -> Result<(), Thrown> {
        self.log("rollbackTransaction", &[]);
        self.with(|state| state.nodes = state.backup.take().unwrap());
        Ok(())
    }

    fn set_transaction_timeout(&self, seconds: i64) -> Result<(), Thrown> {
        self.log("setTransactionTimeout", &[&seconds]);
        Ok(())
    }
}

impl QueryInterface for MemoryTransport {
    fn query(&self, query: &dyn Query) -> Result<Vec<RawRow>, Thrown> {
        self.log(
            "query",
            &[
                &query.get_language()?,
                &query.get_statement()?,
                &query.get_limit(),
                &query.get_offset(),
            ],
        );
        Ok(self.with(|state| state.rows.clone()))
    }

    fn get_supported_query_languages(&self) -> Result<Vec<String>, Thrown> {
        Ok(strings(&["JCR-SQL2", "JCR-JQOM"]))
    }
}

impl PermissionInterface for MemoryTransport {
    fn get_permissions(&self, path: &str) -> Result<Vec<String>, Thrown> {
        self.log("getPermissions", &[&path]);
        Ok(self.with(|state| state.permissions.clone()))
    }
}

impl NodeTypeManagementInterface for MemoryTransport {
    fn register_node_types(
        &self,
        types: &[Arc<dyn NodeTypeDefinitionInterface>],
        allow_update: bool,
    ) -> Result<(), Thrown> {
        for r#type in types {
            let name = r#type.get_name();
            let supertypes = r#type.get_declared_supertype_names();
            self.log("registerNodeTypes", &[&name, &supertypes, &allow_update]);
            let data = NodeTypeData {
                name: name.unwrap_or_default(),
                is_abstract: r#type.is_abstract(),
                is_mixin: r#type.is_mixin(),
                is_queryable: r#type.is_queryable(),
                has_orderable_child_nodes: r#type.has_orderable_child_nodes(),
                primary_item_name: r#type.get_primary_item_name(),
                declared_super_type_names: supertypes,
                ..NodeTypeData::default()
            };
            self.with(|state| state.registered.push(data));
        }
        Ok(())
    }
}

impl ObservationInterface for MemoryTransport {
    fn get_events(
        &self,
        since: i64,
        filter: &Arc<dyn EventFilterInterface>,
        _session: &Arc<dyn SessionInterface>,
    ) -> Result<Iter<Arc<dyn EventInterface>>, Thrown> {
        self.log("getEvents", &[&since]);
        let (data, manager) =
            self.with(|state| (state.events.clone(), state.node_type_manager.upgrade()));
        let manager = manager.unwrap();
        let filter = (filter.as_ref() as &dyn Any)
            .downcast_ref::<EventFilter>()
            .unwrap();
        let mut events: Vec<Arc<dyn EventInterface>> = Vec::new();
        for data in data.into_iter().filter(|data| data.at >= since) {
            let event = Event::new(Arc::clone(&manager) as _);
            event.set_type(data.r#type);
            event.set_path(&data.path);
            event.set_date(data.at);
            event.set_user_id(&data.user);
            event.set_identifier(data.identifier.as_deref());
            event.set_user_data(data.user_data.as_deref());
            for (key, value) in &data.info {
                event.add_info(key, value);
            }
            event.set_primary_node_type_name("nt:unstructured");
            event.set_mixin_node_type_names(&data.mixins);
            if filter.r#match(&event)? {
                events.push(Arc::new(event));
            }
        }
        Ok(items(events))
    }

    fn set_user_data(&self, user_data: Option<&str>) -> Result<(), Thrown> {
        self.log("setUserData", &[&user_data]);
        Ok(())
    }
}

impl WorkspaceManagementInterface for MemoryTransport {
    fn create_workspace(&self, name: &str, src_workspace: Option<&str>) -> Result<(), Thrown> {
        self.log("createWorkspace", &[&name, &src_workspace]);
        self.with(|state| state.workspaces.push(name.to_owned()));
        Ok(())
    }

    fn delete_workspace(&self, name: &str) -> Result<(), Thrown> {
        self.log("deleteWorkspace", &[&name]);
        self.with(|state| state.workspaces.retain(|workspace| workspace != name));
        Ok(())
    }
}
