//! Upstream: jackalope/jackalope src/Jackalope/ObjectManager.php

use std::any::Any;
use std::collections::HashMap;
use std::mem;
use std::sync::{Arc, Mutex, MutexGuard, Weak};

use indexmap::IndexMap;
use php2rs_compatibility_tools::value::Thrown;
use php2rs_compatibility_tools::value::stream::Resource;
use php2rs_phpcr_phpcr::node_type::NodeTypeDefinitionInterface;
use php2rs_phpcr_phpcr::poison::IgnorePoison;
use php2rs_phpcr_phpcr::{
    ExceptionClass, Filter, Item as PhpcrItem, ItemExistsException, ItemInterface,
    ItemNotFoundException, NodeInterface, OneOrMany, PathNotFoundException, PropertyInterface,
    RepositoryException, SessionInterface, UnsupportedRepositoryOperationException,
};
use php2rs_phpcr_phpcr_utils::PathHelper;
use php2rs_phpcr_phpcr_utils::cnd::parser::CndParser;
use php2rs_phpcr_phpcr_utils::cnd::writer::CndWriter;

use crate::item::{self, Item};
use crate::node_path_iterator::NodesByPath;
use crate::node_type::NodeTypeData;
use crate::support::{alive, is_exception, path, rethrow, text};
use crate::transport::{
    AddNodeOperation, MoveNodeOperation, Operation, RemoveNodeOperation, RemovePropertyOperation,
    TransactionInterface, TransportInterface, VersioningInterface, WritingInterface,
    undefined_method,
};
use crate::{FactoryInterface, Node, NodeClass, NodePathIterator, Property, RawNode, RawValue};

/// The nodes of a session: it reads them from the transport, keeps them in
/// memory, and collects the changes for the next save.
#[derive(Debug)]
pub struct ObjectManager {
    this: Weak<Self>,
    factory: Arc<dyn FactoryInterface>,
    session: Weak<dyn SessionInterface>,
    transport: Arc<dyn TransportInterface>,
    data: Mutex<Data>,
}

/// The nodes in memory by path. Each class has its own objects.
type Nodes = IndexMap<String, Arc<Node>>;

/// Properties with their paths.
pub type NamedProperties = Vec<(String, Arc<dyn PropertyInterface>)>;

#[derive(Debug, Default)]
struct Data {
    nodes: Nodes,
    versions: Nodes,
    version_histories: Nodes,
    paths_by_uuid: HashMap<String, String>,
    /// All changes in their order.
    operations_log: Vec<Operation>,
    // The changes by path, for quick answers.
    nodes_add: IndexMap<String, Arc<AddNodeOperation>>,
    nodes_remove: IndexMap<String, Arc<RemoveNodeOperation>>,
    properties_remove: IndexMap<String, Arc<RemovePropertyOperation>>,
    nodes_move: IndexMap<String, Arc<MoveNodeOperation>>,
}

impl Data {
    const fn by_class(&self, class: NodeClass) -> &Nodes {
        match class {
            NodeClass::Node => &self.nodes,
            NodeClass::Version => &self.versions,
            NodeClass::VersionHistory => &self.version_histories,
        }
    }

    const fn by_class_mut(&mut self, class: NodeClass) -> &mut Nodes {
        match class {
            NodeClass::Node => &mut self.nodes,
            NodeClass::Version => &mut self.versions,
            NodeClass::VersionHistory => &mut self.version_histories,
        }
    }

    fn move_source(&self, dst_path: &str) -> Option<String> {
        self.nodes_move
            .values()
            .find(|operation| operation.dst_path() == dst_path)
            .map(|operation| operation.src_path().to_owned())
    }

    /// The nodes below a path.
    fn below(&self, class: NodeClass, path: &str) -> Vec<(String, Arc<Node>)> {
        let prefix = format!("{path}/");
        self.by_class(class)
            .iter()
            .filter(|(path, _)| path.starts_with(&prefix))
            .map(|(path, node)| (path.clone(), Arc::clone(node)))
            .collect()
    }
}

/// `substr_replace($path, $new, 0, strlen($old))`
fn replace_start(path: &str, old: &str, new: &str) -> String {
    format!("{new}{}", &path[old.len()..])
}

/// Whether the path is below the parent.
fn is_below(path: &str, parent: &str) -> bool {
    path.strip_prefix(parent)
        .is_some_and(|rest| rest.starts_with('/'))
}

fn normalize(own_path: &str, destination: bool) -> Result<String, Thrown> {
    path(PathHelper::normalize_path(own_path, destination, true))
}

fn unsupported(message: &str) -> Thrown {
    UnsupportedRepositoryOperationException::thrown(message)
}

/// The node of this package behind the interface.
pub fn own_node(node: &Arc<dyn NodeInterface>) -> Result<Arc<Node>, Thrown> {
    let any: Arc<dyn Any + Send + Sync> = Arc::clone(node) as _;
    any.downcast().map_err(|_| {
        RepositoryException::thrown(format!("Internal Error: Unknown type {}", node.class()))
    })
}

/// The property of this package behind the interface.
fn own_property(property: &Arc<dyn PropertyInterface>) -> Result<Arc<Property>, Thrown> {
    let any: Arc<dyn Any + Send + Sync> = Arc::clone(property) as _;
    any.downcast().map_err(|_| {
        RepositoryException::thrown(format!("Internal Error: Unknown type {}", property.class()))
    })
}

impl ObjectManager {
    /// Makes the object manager of a session.
    #[must_use]
    pub fn new(
        factory: Arc<dyn FactoryInterface>,
        transport: Arc<dyn TransportInterface>,
        session: Weak<dyn SessionInterface>,
    ) -> Arc<Self> {
        Arc::new_cyclic(|this| Self {
            this: Weak::clone(this),
            factory,
            session,
            transport,
            data: Mutex::default(),
        })
    }

    fn data(&self) -> MutexGuard<'_, Data> {
        self.data.lock().ignore_poison()
    }

    fn session(&self) -> Result<Arc<dyn SessionInterface>, Thrown> {
        alive(&self.session)
    }

    fn writing(&self) -> Result<&dyn WritingInterface, Thrown> {
        self.transport
            .as_writing()
            .ok_or_else(|| unsupported("Transport does not support writing"))
    }

    fn versioning(&self) -> Result<&dyn VersioningInterface, Thrown> {
        self.transport
            .as_versioning()
            .ok_or_else(|| undefined_method("VersioningInterface"))
    }

    fn transaction(&self) -> Result<&dyn TransactionInterface, Thrown> {
        self.transport
            .as_transaction()
            .ok_or_else(|| undefined_method("TransactionInterface"))
    }

    fn cached(&self, class: NodeClass, path: &str) -> Option<Arc<Node>> {
        self.data().by_class(class).get(path).cloned()
    }

    /// All nodes in memory that are no versions.
    fn all_nodes(&self) -> Vec<(String, Arc<Node>)> {
        self.data()
            .nodes
            .iter()
            .map(|(path, node)| (path.clone(), Arc::clone(node)))
            .collect()
    }

    /// The node at an absolute path.
    ///
    /// # Errors
    ///
    /// `ItemNotFoundException` when there is no node.
    pub fn get_node_by_path(&self, abs_path: &str, class: NodeClass) -> Result<Arc<Node>, Thrown> {
        self.node_from_data(abs_path, class, None)
    }

    /// The node at an absolute path, for which the data can be there
    /// already.
    fn node_from_data(
        &self,
        abs_path: &str,
        class: NodeClass,
        data: Option<&RawNode>,
    ) -> Result<Arc<Node>, Thrown> {
        let abs_path = normalize(abs_path, false)?;
        if let Some(node) = self.cached(class, &abs_path) {
            return Ok(node);
        }
        // This gives an error for a path that is deleted or moved, also when
        // the data is there.
        let fetch_path = self.get_fetch_path(&abs_path)?;
        let fetched;
        let data = if let Some(data) = data {
            data
        } else {
            fetched = self.transport.get_node(&fetch_path)?;
            &fetched
        };
        // The child nodes that the transport also fetched.
        for (name, child) in data.iter() {
            let RawValue::Node(child) = child else {
                continue;
            };
            let is_complete =
                child.len() > 1 || child.len() == 1 && child.value("jcr:uuid").is_none();
            if !is_complete {
                continue;
            }
            let parent = if abs_path == "/" { "" } else { &abs_path };
            match self.node_from_data(&format!("{parent}/{name}"), class, Some(child)) {
                // The child is deleted or moved in the session.
                Err(error) if ItemNotFoundException::is_class_of(&error) => {}
                result => {
                    result?;
                }
            }
        }
        let node = Node::with_class(
            class,
            &self.factory,
            data,
            &abs_path,
            &self.session()?,
            &alive(&self.this)?,
            false,
        )?;
        let uuid = node.get_identifier()?;
        let mut data = self.data();
        if !uuid.is_empty() {
            data.paths_by_uuid.insert(uuid, abs_path.clone());
        }
        data.by_class_mut(class).insert(abs_path, Arc::clone(&node));
        drop(data);
        Ok(node)
    }

    /// The nodes at these paths, which are read in batches.
    pub fn get_nodes_by_path(
        &self,
        abs_paths: Vec<String>,
        class: NodeClass,
        type_filter: Vec<String>,
    ) -> Result<NodePathIterator, Thrown> {
        NodePathIterator::new(alive(&self.this)?, abs_paths, class, type_filter)
    }

    /// The nodes at these paths that exist and have one of the types.
    ///
    /// No type filter gives all nodes.
    pub fn get_nodes_by_path_as_array(
        &self,
        paths: &[String],
        class: NodeClass,
        type_filter: &[String],
    ) -> Result<IndexMap<String, Arc<Node>>, Thrown> {
        // `None` keeps the place of a node that is not read yet.
        let mut nodes: IndexMap<String, Option<Arc<Node>>> = IndexMap::new();
        let mut fetch_paths: IndexMap<String, String> = IndexMap::new();
        for abs_path in paths {
            if let Some(node) = self.cached(class, abs_path) {
                if type_filter.is_empty() || matches_type(&node, type_filter)? {
                    nodes.insert(abs_path.clone(), Some(node));
                }
            } else {
                nodes.insert(abs_path.clone(), None);
                fetch_paths.insert(abs_path.clone(), self.get_fetch_path(abs_path)?);
            }
        }
        if fetch_paths.is_empty() {
            return Ok(found(nodes));
        }
        let transport_paths: Vec<String> = fetch_paths.values().cloned().collect();
        let mut filter_here = false;
        let data = match self.transport.as_node_type_filter() {
            Some(transport) if !type_filter.is_empty() => {
                transport.get_nodes_filtered(&transport_paths, type_filter)?
            }
            _ => {
                filter_here = !type_filter.is_empty();
                self.transport.get_nodes(&transport_paths)?
            }
        };
        let mut session_paths: HashMap<String, String> = fetch_paths
            .into_iter()
            .map(|(abs_path, fetch_path)| (fetch_path, abs_path))
            .collect();
        for (fetch_path, item) in data {
            if let Some(abs_path) = session_paths.get(&fetch_path).cloned() {
                let node = self.node_from_data(&abs_path, class, Some(&item))?;
                if filter_here && !matches_type(&node, type_filter)? {
                    continue;
                }
                nodes.insert(abs_path, Some(node));
                session_paths.remove(&fetch_path);
                continue;
            }
            // A node that the transport also fetched, or one of another
            // type. It is kept in memory.
            let mut parent = fetch_path;
            let mut relative = String::new();
            loop {
                if session_paths.contains_key(&parent) {
                    // The name of the parent is in the path two times, as
                    // upstream has it.
                    self.node_from_data(&format!("{parent}{relative}"), class, Some(&item))?;
                    break;
                }
                if parent == "/" {
                    break;
                }
                parent = PathHelper::get_parent_path(&parent)?;
                relative = format!("/{}{relative}", PathHelper::get_node_name(&parent)?);
            }
        }
        Ok(found(nodes))
    }

    /// The names of the child nodes that have one of the types.
    pub fn filter_child_node_names_by_type(
        &self,
        node: &Node,
        name_filter: Option<&Filter>,
        type_filter: &[String],
    ) -> Result<Vec<String>, Thrown> {
        if let Some(transport) = self.transport.as_node_type_filter() {
            let names = node
                .get_node_names(name_filter, None)?
                .collect::<Result<Vec<_>, _>>()?;
            return transport.filter_child_node_names_by_type(
                &node.get_path()?,
                &names,
                type_filter,
            );
        }
        // This must read the nodes, which is slow.
        node.get_nodes(name_filter, Some(&Filter::Names(type_filter.to_vec())))?
            .map(|entry| entry.map(|(name, _)| name))
            .collect()
    }

    /// The path in the backend of a path in the session.
    ///
    /// It goes back through the changes that are not saved.
    ///
    /// # Errors
    ///
    /// `ItemNotFoundException` when the item is deleted or moved away.
    fn get_fetch_path(&self, abs_path: &str) -> Result<String, Thrown> {
        let mut abs_path = normalize(abs_path, false)?;
        let not_found = |reason: String| {
            Err(ItemNotFoundException::thrown(format!(
                "Path not found ({reason}"
            )))
        };
        for operation in self.data().operations_log.iter().rev() {
            let source = operation.src_path();
            match operation {
                Operation::MoveNode(operation) => {
                    if abs_path == source {
                        return not_found(format!("moved in current session): {abs_path}"));
                    }
                    if is_below(&abs_path, source) {
                        return not_found(format!(
                            "parent node {source} moved in current session): {abs_path}"
                        ));
                    }
                    let target = operation.dst_path();
                    if is_below(&abs_path, target) || abs_path == target {
                        abs_path = replace_start(&abs_path, target, source);
                    }
                }
                Operation::RemoveNode(_) | Operation::RemoveProperty(_) => {
                    if abs_path == source {
                        return not_found(format!("node deleted in current session): {abs_path}"));
                    }
                    if is_below(&abs_path, source) {
                        return not_found(format!(
                            "parent node {source} deleted in current session): {abs_path}"
                        ));
                    }
                }
                Operation::AddNode(_) => {
                    if abs_path == source {
                        // Before that there was nothing at this path.
                        return Ok(abs_path);
                    }
                }
            }
        }
        Ok(abs_path)
    }

    /// The property at an absolute path.
    ///
    /// # Errors
    ///
    /// `ItemNotFoundException` when there is no property.
    pub fn get_property_by_path(
        &self,
        abs_path: &str,
    ) -> Result<Arc<dyn PropertyInterface>, Thrown> {
        let (name, node_path) = split_property_path(abs_path)?;
        let node = self.get_node_by_path(&node_path, NodeClass::Node)?;
        rethrow::<_, PathNotFoundException, ItemNotFoundException>(node.get_property(&name))
    }

    /// The properties at these paths that exist.
    pub fn get_properties_by_path(&self, abs_paths: &[String]) -> Result<NamedProperties, Thrown> {
        let mut requested: IndexMap<&String, (String, String)> = IndexMap::new();
        let mut node_paths: IndexMap<String, ()> = IndexMap::new();
        for abs_path in abs_paths {
            let (name, node_path) = split_property_path(abs_path)?;
            node_paths.insert(node_path.clone(), ());
            requested.insert(abs_path, (name, node_path));
        }
        let mut nodes = self.get_nodes_by_path(
            node_paths.into_keys().collect(),
            NodeClass::Node,
            Vec::new(),
        )?;
        let mut properties = Vec::new();
        for (abs_path, (name, node_path)) in requested {
            if let Some(node) = nodes.get(&node_path)?
                && node.has_property(&name)?
            {
                properties.push((abs_path.clone(), node.get_property(&name)?));
            }
        }
        Ok(properties)
    }

    /// The node at a path that can be relative to `context`.
    pub fn get_node(
        &self,
        rel_path: &str,
        context: &str,
        class: NodeClass,
    ) -> Result<Arc<Node>, Thrown> {
        let abs_path = path(PathHelper::absolutize_path(rel_path, context, false, true))?;
        self.get_node_by_path(&abs_path, class)
    }

    /// The node with an identifier.
    ///
    /// # Errors
    ///
    /// `ItemNotFoundException` when there is no node.
    pub fn get_node_by_identifier(
        &self,
        identifier: &str,
        class: NodeClass,
    ) -> Result<Arc<Node>, Thrown> {
        let known = self.data().paths_by_uuid.get(identifier).cloned();
        if let Some(abs_path) = known {
            return self.get_node_by_path(&abs_path, class);
        }
        let mut data = self.transport.get_node_by_identifier(identifier)?;
        let abs_path = match data.remove(":jcr:path") {
            Some(RawValue::Value(value)) => text(&value)?,
            _ => String::new(),
        };
        let node = self.node_from_data(&abs_path, class, Some(&data))?;
        self.data()
            .paths_by_uuid
            .insert(identifier.to_owned(), abs_path);
        Ok(node)
    }

    /// The nodes with these identifiers that exist.
    pub fn get_nodes_by_identifier(
        &self,
        identifiers: &[String],
        class: NodeClass,
    ) -> Result<IndexMap<String, Arc<Node>>, Thrown> {
        let mut nodes: IndexMap<String, Option<Arc<Node>>> = IndexMap::new();
        for uuid in identifiers {
            let data = self.data();
            let node = data
                .paths_by_uuid
                .get(uuid)
                .and_then(|path| data.by_class(class).get(path))
                .cloned();
            drop(data);
            nodes.insert(uuid.clone(), node);
        }
        let missing: Vec<String> = nodes
            .iter()
            .filter(|(_, node)| node.is_none())
            .map(|(uuid, _)| uuid.clone())
            .collect();
        if !missing.is_empty() {
            for (abs_path, data) in self.transport.get_nodes_by_identifier(&missing)? {
                let node = self.node_from_data(&abs_path, class, Some(&data))?;
                if let Some(place @ None) = nodes.get_mut(&node.get_identifier()?) {
                    *place = Some(node);
                }
            }
        }
        Ok(found(nodes))
    }

    /// The stream of a binary property, or the list of its streams.
    pub fn get_binary_stream(&self, path: &str) -> Result<OneOrMany<Resource>, Thrown> {
        self.transport
            .get_binary_stream(&self.get_fetch_path(path)?)
    }

    /// The data of these node types, or of all types.
    pub fn get_node_types(&self, node_types: &[String]) -> Result<Vec<NodeTypeData>, Thrown> {
        self.transport.get_node_types(node_types)
    }

    /// The data of one node type.
    pub fn get_node_type(&self, node_type: &str) -> Result<Vec<NodeTypeData>, Thrown> {
        self.get_node_types(&[node_type.to_owned()])
    }

    /// Registers node types in the backend.
    ///
    /// # Errors
    ///
    /// `UnsupportedRepositoryOperationException` when the transport cannot
    /// do it.
    pub fn register_node_types(
        &self,
        types: &[Arc<dyn NodeTypeDefinitionInterface>],
        allow_update: bool,
    ) -> Result<(), Thrown> {
        if let Some(transport) = self.transport.as_node_type_management() {
            return transport.register_node_types(types, allow_update);
        }
        if let Some(transport) = self.transport.as_node_type_cnd_management() {
            let registry = self.session()?.get_workspace()?.get_namespace_registry()?;
            let cnd = CndWriter::new(registry).write_string(types)?;
            return transport.register_node_types_cnd(&cnd, allow_update);
        }
        Err(unsupported(&format!(
            "Transport of class {} does not support registering node types",
            self.transport.class()
        )))
    }

    /// The properties that refer to the node at this path.
    pub fn get_references(
        &self,
        path: &str,
        name: Option<&str>,
    ) -> Result<NamedProperties, Thrown> {
        let references = self
            .transport
            .get_references(&self.get_fetch_path(path)?, name)?;
        self.get_properties_by_path(&references)
    }

    /// The properties that refer weakly to the node at this path.
    pub fn get_weak_references(
        &self,
        path: &str,
        name: Option<&str>,
    ) -> Result<NamedProperties, Thrown> {
        let references = self
            .transport
            .get_weak_references(&self.get_fetch_path(path)?, name)?;
        self.get_properties_by_path(&references)
    }

    /// Registers the node types of a text in the compact notation.
    ///
    /// # Errors
    ///
    /// `UnsupportedRepositoryOperationException` when the transport cannot
    /// do it.
    pub fn register_node_types_cnd(&self, cnd: &str, allow_update: bool) -> Result<(), Thrown> {
        if let Some(transport) = self.transport.as_node_type_cnd_management() {
            return transport.register_node_types_cnd(cnd, allow_update);
        }
        if self.transport.as_node_type_management().is_none() {
            return Err(unsupported(
                "Transport does not support registering node types",
            ));
        }
        let workspace = self.session()?.get_workspace()?;
        let registry = workspace.get_namespace_registry()?;
        let manager = workspace.get_node_type_manager()?;
        let definitions = CndParser::new(Arc::clone(&manager)).parse_string(cnd)?;
        for (prefix, uri) in &definitions.namespaces {
            registry.register_namespace(prefix, uri)?;
        }
        let types: Vec<Arc<dyn NodeTypeDefinitionInterface>> = definitions
            .node_types
            .into_iter()
            .map(|(_, node_type)| node_type as _)
            .collect();
        manager
            .register_node_types(&types, allow_update)?
            .try_for_each(|entry| entry.map(|_| ()))
    }

    /// Writes all changes to the backend.
    ///
    /// # Errors
    ///
    /// `RepositoryException`, also for another exception of the transport.
    pub fn save(&self) -> Result<(), Thrown> {
        let transport = self.writing()?;
        if let Err(error) = self.write(transport) {
            if !is_exception(&error) {
                return Err(error);
            }
            transport.rollback_save()?;
            if RepositoryException::is_class_of(&error) {
                return Err(error);
            }
            return Err(RepositoryException::thrown_from(
                format!(
                    "Error inside the transport layer: {}",
                    error.message.to_string_lossy()
                ),
                error.code,
                Some(error),
            ));
        }
        let operations = self.data().operations_log.clone();
        for operation in &operations {
            // A move alone does not make the node modified. There is no node
            // when it was moved again.
            if let Operation::MoveNode(operation) = operation
                && let Some(node) = self.cached(NodeClass::Node, operation.dst_path())
            {
                node.confirm_saved()?;
            }
        }
        {
            // Before the new nodes are read again.
            let mut data = self.data();
            data.nodes_remove.clear();
            data.properties_remove.clear();
            data.nodes_move.clear();
        }
        for operation in &operations {
            if let Operation::AddNode(operation) = operation {
                let node = own_node(operation.node())?;
                if !node.is_deleted() {
                    node.confirm_saved()?;
                }
            }
        }
        for (_, node) in self.all_nodes() {
            if item::is_modified(&*node) || node.is_moved() {
                node.confirm_saved()?;
            }
        }
        let mut data = self.data();
        data.nodes_add.clear();
        data.operations_log.clear();
        drop(data);
        Ok(())
    }

    fn write(&self, transport: &dyn WritingInterface) -> Result<(), Thrown> {
        transport.prepare_save()?;
        let operations = self.data().operations_log.clone();
        execute_operations(transport, &operations)?;
        for (_, node) in self.all_nodes() {
            if item::is_modified(&*node) {
                transport.update_properties(&node)?;
                if node.needs_child_reordering() {
                    transport.reorder_children(&node)?;
                }
            }
        }
        transport.finish_save()
    }

    /// Makes a version of the node.
    pub fn checkin(&self, abs_path: &str) -> Result<Arc<Node>, Thrown> {
        let path = self.versioning()?.checkin_item(abs_path)?;
        self.get_node_by_path(&path, NodeClass::Version)
    }

    /// Makes it possible to change the node after a checkin.
    pub fn checkout(&self, abs_path: &str) -> Result<(), Thrown> {
        self.versioning()?.checkout_item(abs_path)
    }

    /// Adds a label to a version.
    pub fn add_version_label(
        &self,
        path: &str,
        label: &str,
        move_label: bool,
    ) -> Result<(), Thrown> {
        self.versioning()?
            .add_version_label(path, label, move_label)
    }

    /// Removes a label of a version.
    pub fn remove_version_label(&self, path: &str, label: &str) -> Result<(), Thrown> {
        self.versioning()?.remove_version_label(path, label)
    }

    /// Gives a node the state of a version.
    pub fn restore(
        &self,
        remove_existing: bool,
        version_path: &str,
        node_path: &str,
    ) -> Result<(), Thrown> {
        for (class, path) in [
            (NodeClass::Node, node_path),
            (NodeClass::Version, version_path),
        ] {
            if let Some(node) = self.cached(class, path) {
                node.set_children_dirty()?;
                Item::set_dirty(&*node, false, None)?;
            }
        }
        self.versioning()?
            .restore_item(remove_existing, version_path, node_path)
    }

    /// Removes a version from its history.
    pub fn remove_version(&self, version_path: &str, version_name: &str) -> Result<(), Thrown> {
        self.versioning()?
            .remove_version(version_path, version_name)?;
        let abs_path = format!("{version_path}/{version_name}");
        for class in [NodeClass::Node, NodeClass::Version] {
            if let Some(node) = self.cached(class, &abs_path) {
                let uuid = node.get_identifier()?;
                self.data().paths_by_uuid.remove(&uuid);
                node.set_deleted();
            }
        }
        {
            let mut data = self.data();
            data.nodes.shift_remove(&abs_path);
            data.versions.shift_remove(&abs_path);
        }
        self.cascade_delete(&abs_path, false)?;
        self.cascade_delete_version(&abs_path)
    }

    /// Tells all nodes to read their data again. Without `keep_changes`, the
    /// changes that are not saved are lost.
    pub fn refresh(&self, keep_changes: bool) -> Result<(), Thrown> {
        if !keep_changes {
            self.revert_operations()?;
        }
        self.data().paths_by_uuid.clear();
        for (_, node) in self.all_nodes() {
            if keep_changes && (node.is_deleted() || item::is_new(&*node)) {
                continue;
            }
            let uuid = node.get_identifier()?;
            let path = node.get_path()?;
            self.data().paths_by_uuid.insert(uuid, path);
            Item::set_dirty(&*node, keep_changes, None)?;
        }
        Ok(())
    }

    fn revert_operations(&self) -> Result<(), Thrown> {
        let (added, properties, removed, moved) = {
            let mut data = self.data();
            data.operations_log.clear();
            (
                mem::take(&mut data.nodes_add),
                mem::take(&mut data.properties_remove),
                data.nodes_remove.clone(),
                data.nodes_move.clone(),
            )
        };
        for (path, operation) in added {
            if !operation.skip() {
                own_node(operation.node())?.set_deleted();
                self.data().nodes.shift_remove(&path);
            }
        }
        // The deleted items get dirty later. A deleted item cannot be read
        // again.
        for operation in properties.values() {
            operation.property().set_clean();
        }
        for (path, operation) in removed {
            let node = Arc::clone(operation.node());
            node.set_clean();
            self.data().nodes.insert(path.clone(), Arc::clone(&node));
            self.tell_parent_of_child(&path, &node)?;
        }
        self.data().nodes_remove.clear();
        let mut item = None;
        for operation in moved.values().rev() {
            let (source, target) = (operation.src_path(), operation.dst_path());
            let at_target = self.cached(NodeClass::Node, target);
            if let Some(node) = &at_target {
                // There is none when the node was moved two times.
                node.set_path(source, false)?;
                item = Some(Arc::clone(node));
            }
            if let Some(parent) =
                self.cached(NodeClass::Node, &PathHelper::get_parent_path(target)?)
            {
                parent.unset_child_node(&PathHelper::get_node_name(target)?, false)?;
            }
            if let Some(item) = &item {
                self.tell_parent_of_child(source, item)?;
            }
            if let Some(node) = at_target {
                let mut data = self.data();
                data.nodes.insert(source.to_owned(), node);
                data.nodes.shift_remove(target);
            }
        }
        self.data().nodes_move.clear();
        Ok(())
    }

    /// Tells the parent at this path, when it is in memory, that it has its
    /// child again.
    fn tell_parent_of_child(&self, path: &str, child: &Arc<Node>) -> Result<(), Thrown> {
        let parent = self.cached(NodeClass::Node, &PathHelper::get_parent_path(path)?);
        if let Some(parent) = parent {
            let child: Arc<dyn NodeInterface> = Arc::clone(child) as _;
            parent.add_child_node(&child, false, None)?;
        }
        Ok(())
    }

    /// Whether there are changes that are not saved.
    #[must_use]
    pub fn has_pending_changes(&self) -> bool {
        !self.data().operations_log.is_empty()
            || self
                .all_nodes()
                .iter()
                .any(|(_, node)| item::is_modified(&**node))
    }

    fn remove_property(&self, abs_path: &str, property: Arc<Property>) {
        if item::is_new(&*property) {
            return;
        }
        // The operation keeps the property for a refresh.
        let operation = Arc::new(RemovePropertyOperation::new(abs_path, property));
        let mut data = self.data();
        data.properties_remove
            .insert(abs_path.to_owned(), Arc::clone(&operation));
        data.operations_log
            .push(Operation::RemoveProperty(operation));
    }

    /// `session_operation` tells that the node is removed at the next save,
    /// `cascading` that its parent is removed.
    #[expect(
        clippy::fn_params_excessive_bools,
        reason = "the parameters of upstream"
    )]
    fn remove_node(
        &self,
        abs_path: &str,
        node: &Arc<Node>,
        session_operation: bool,
        cascading: bool,
    ) -> Result<(), Thrown> {
        if !session_operation && !cascading {
            self.writing()?.delete_node_immediately(abs_path)?;
        }
        let uuid = node.get_identifier()?;
        let mut data = self.data();
        data.paths_by_uuid.remove(&uuid);
        data.nodes.shift_remove(abs_path);
        if session_operation {
            // The operation keeps the node for a refresh.
            let operation = Arc::new(RemoveNodeOperation::new(abs_path, Arc::clone(node)));
            data.nodes_remove
                .insert(abs_path.to_owned(), Arc::clone(&operation));
            if !cascading {
                data.operations_log.push(Operation::RemoveNode(operation));
            }
        }
        drop(data);
        Ok(())
    }

    /// Removes the nodes below a removed node from memory.
    fn cascade_delete(&self, abs_path: &str, session_operation: bool) -> Result<(), Thrown> {
        let below = self.data().below(NodeClass::Node, abs_path);
        for (path, node) in below {
            self.remove_node(&path, &node, session_operation, true)?;
            if !node.is_deleted() {
                node.set_deleted();
            }
        }
        Ok(())
    }

    fn cascade_delete_version(&self, abs_path: &str) -> Result<(), Thrown> {
        let below = self.data().below(NodeClass::Version, abs_path);
        for (_, node) in below {
            let uuid = node.get_identifier()?;
            let mut data = self.data();
            data.paths_by_uuid.remove(&uuid);
            data.versions.shift_remove(abs_path);
            drop(data);
            if !node.is_deleted() {
                node.set_deleted();
            }
        }
        Ok(())
    }

    /// Removes a node at the next save, or a property of the node at this
    /// path.
    ///
    /// # Errors
    ///
    /// `RepositoryException` when the node is not in memory.
    pub fn remove_item(
        &self,
        abs_path: &str,
        property: Option<&Arc<dyn PropertyInterface>>,
    ) -> Result<(), Thrown> {
        self.writing()?;
        let node = self.cached(NodeClass::Node, abs_path).ok_or_else(|| {
            RepositoryException::thrown(format!(
                "Internal error: Item not found in local cache at {abs_path}"
            ))
        })?;
        if let Some(property) = property {
            let abs_path = path(PathHelper::absolutize_path(
                &property.get_name()?,
                abs_path,
                false,
                true,
            ))?;
            self.remove_property(&abs_path, own_property(property)?);
            return Ok(());
        }
        self.remove_node(abs_path, &node, true, false)?;
        self.cascade_delete(abs_path, true)
    }

    /// Gives the nodes in memory their new paths.
    fn rewrite_item_paths(&self, current: &str, new: &str) -> Result<(), Thrown> {
        let old_parent = self.cached(NodeClass::Node, &PathHelper::get_parent_path(current)?);
        if let Some(parent) = old_parent {
            let name = PathHelper::get_node_name(current)?;
            if !parent.has_node(&name)? {
                return Err(PathNotFoundException::thrown(format!(
                    "Source path can not be found: {current}"
                )));
            }
            parent.unset_child_node(&name, true)?;
        }
        let new_parent = self.cached(NodeClass::Node, &PathHelper::get_parent_path(new)?);
        if let Some(parent) = new_parent {
            let node: Arc<dyn NodeInterface> = self.get_node_by_path(current, NodeClass::Node)?;
            parent.add_child_node(&node, true, Some(&PathHelper::get_node_name(new)?))?;
        }
        for (path, node) in self.all_nodes() {
            if path != current && !is_below(&path, current) {
                continue;
            }
            let new_path = replace_start(&path, current, new);
            {
                let mut data = self.data();
                data.nodes.insert(new_path.clone(), Arc::clone(&node));
                data.nodes.shift_remove(&path);
            }
            node.set_path(&new_path, true)?;
            let uuid = node.get_identifier()?;
            let path = node.get_path()?;
            self.data().paths_by_uuid.insert(uuid, path);
        }
        Ok(())
    }

    /// Moves a node at the next save.
    pub fn move_node(&self, src_abs_path: &str, dest_abs_path: &str) -> Result<(), Thrown> {
        self.writing()?;
        let source = normalize(src_abs_path, false)?;
        let target = normalize(dest_abs_path, true)?;
        self.rewrite_item_paths(&source, &target)?;
        // Each move is recorded: there can be other changes between two.
        let operation = Arc::new(MoveNodeOperation::new(source.clone(), target));
        let mut data = self.data();
        data.operations_log
            .push(Operation::MoveNode(Arc::clone(&operation)));
        let source = data.move_source(&source).unwrap_or(source);
        data.nodes_move.insert(source, operation);
        drop(data);
        Ok(())
    }

    /// Moves a node in the backend now.
    pub fn move_node_immediately(
        &self,
        src_abs_path: &str,
        dest_abs_path: &str,
    ) -> Result<(), Thrown> {
        let transport = self.writing()?;
        let source = normalize(src_abs_path, false)?;
        let target = normalize(dest_abs_path, true)?;
        transport.move_node_immediately(&source, &target)?;
        self.rewrite_item_paths(&source, &target)
    }

    /// Removes a node or a property in the backend now.
    pub fn remove_item_immediately(&self, abs_path: &str) -> Result<(), Thrown> {
        let transport = self.writing()?;
        let abs_path = normalize(abs_path, false)?;
        match self.session()?.get_item(&abs_path)? {
            PhpcrItem::Node(node) => {
                let node = own_node(&node)?;
                self.remove_node(&abs_path, &node, false, false)?;
                self.cascade_delete(&abs_path, false)?;
                node.set_deleted();
            }
            PhpcrItem::Property(property) => {
                transport.delete_property_immediately(&abs_path)?;
                own_property(&property)?.set_deleted();
            }
        }
        Ok(())
    }

    /// Copies a node in the backend now.
    ///
    /// # Errors
    ///
    /// `ItemExistsException` when there is a node at the destination.
    pub fn copy_node_immediately(
        &self,
        src_abs_path: &str,
        dest_abs_path: &str,
        src_workspace: Option<&str>,
    ) -> Result<(), Thrown> {
        let transport = self.writing()?;
        let source = normalize(src_abs_path, false)?;
        let target = normalize(dest_abs_path, true)?;
        if self.session()?.node_exists(&target)? {
            return Err(ItemExistsException::thrown(
                "Node already exists at destination (update-on-copy is currently not supported)",
            ));
        }
        transport.copy_node(&source, &target, src_workspace)
    }

    /// Clones a node of another workspace in the backend now.
    ///
    /// # Errors
    ///
    /// `ItemExistsException` when there is a node at the destination and
    /// `remove_existing` is false.
    pub fn clone_from_immediately(
        &self,
        src_workspace: &str,
        src_abs_path: &str,
        dest_abs_path: &str,
        remove_existing: bool,
    ) -> Result<(), Thrown> {
        let transport = self.writing()?;
        let source = normalize(src_abs_path, false)?;
        let target = normalize(dest_abs_path, true)?;
        if !remove_existing && self.session()?.node_exists(&target)? {
            return Err(ItemExistsException::thrown(
                "Node already exists at destination and removeExisting is false",
            ));
        }
        transport.clone_from(src_workspace, &source, &target, remove_existing)
    }

    /// Adds a node at the next save.
    ///
    /// # Errors
    ///
    /// `ItemExistsException` when there is a node in memory at this path.
    pub fn add_node(&self, abs_path: &str, node: &Arc<Node>) -> Result<(), Thrown> {
        self.writing()?;
        let mut data = self.data();
        if data.nodes.contains_key(abs_path) {
            return Err(ItemExistsException::thrown(abs_path));
        }
        data.nodes.insert(abs_path.to_owned(), Arc::clone(node));
        // A new node has no identifier.
        let operation = Arc::new(AddNodeOperation::new(abs_path, Arc::clone(node) as _));
        data.nodes_add
            .insert(abs_path.to_owned(), Arc::clone(&operation));
        data.operations_log.push(Operation::AddNode(operation));
        drop(data);
        Ok(())
    }

    /// The names of the actions that the user can do at this path.
    pub fn get_permissions(&self, abs_path: &str) -> Result<Vec<String>, Thrown> {
        self.transport
            .as_permission()
            .ok_or_else(|| unsupported("Transport does not support permissions"))?
            .get_permissions(abs_path)
    }

    /// Forgets all nodes and changes.
    ///
    /// The list of the operations stays, as upstream has it.
    pub fn clear(&self) {
        let mut data = self.data();
        *data = Data {
            operations_log: mem::take(&mut data.operations_log),
            ..Data::default()
        };
    }

    /// The transport of the session.
    #[must_use]
    pub const fn get_transport(&self) -> &Arc<dyn TransportInterface> {
        &self.transport
    }

    /// Begins a transaction of the backend.
    pub fn begin_transaction(&self) -> Result<(), Thrown> {
        self.notify_items(Item::begin_transaction);
        self.transaction()?.begin_transaction().map(drop)
    }

    /// Commits the transaction of the backend.
    pub fn commit_transaction(&self) -> Result<(), Thrown> {
        self.notify_items(Item::commit_transaction);
        self.transaction()?.commit_transaction()
    }

    /// Rolls the transaction of the backend back.
    pub fn rollback_transaction(&self) -> Result<(), Thrown> {
        self.transaction()?.rollback_transaction()?;
        self.notify_items(Item::rollback_transaction);
        Ok(())
    }

    /// Tells the nodes in memory and the deleted items of a transaction.
    fn notify_items(&self, notify: impl Fn(&dyn Item)) {
        let (removed, properties) = {
            let data = self.data();
            (data.nodes_remove.clone(), data.properties_remove.clone())
        };
        for (_, node) in self.all_nodes() {
            notify(&*node);
        }
        for operation in removed.values() {
            notify(&**operation.node());
        }
        for operation in properties.values() {
            notify(&**operation.property());
        }
    }

    /// Whether the node at this path of the backend is moved in the session.
    #[must_use]
    pub fn is_node_moved(&self, abs_path: &str) -> bool {
        self.data().nodes_move.contains_key(abs_path)
    }

    /// Whether the node at this path is deleted in the session, and there is
    /// no other node now.
    #[must_use]
    pub fn is_node_deleted(&self, abs_path: &str) -> bool {
        let data = self.data();
        data.nodes_remove.contains_key(abs_path)
            && data
                .nodes_add
                .get(abs_path)
                .is_none_or(|operation| operation.skip())
            && data.move_source(abs_path).is_none()
    }

    /// The node at this path when it is in memory, also when it is deleted.
    #[must_use]
    pub fn get_cached_node(&self, abs_path: &str, class: NodeClass) -> Option<Arc<Node>> {
        let data = self.data();
        data.by_class(class)
            .get(abs_path)
            .or_else(|| {
                data.nodes_remove
                    .get(abs_path)
                    .map(|operation| operation.node())
            })
            .cloned()
    }

    /// The nodes in memory below this path.
    #[must_use]
    pub fn get_cached_descendants(&self, abs_path: &str, class: NodeClass) -> Vec<Arc<Node>> {
        self.data()
            .below(class, abs_path)
            .into_iter()
            .map(|(_, node)| node)
            .collect()
    }

    /// The node with this identifier when it is in memory.
    #[must_use]
    pub fn get_cached_node_by_uuid(&self, uuid: &str, class: NodeClass) -> Option<Arc<Node>> {
        let path = self.data().paths_by_uuid.get(uuid).cloned()?;
        self.get_cached_node(&path, class)
    }

    /// Forgets a node that is not in the backend any more.
    ///
    /// It gives false for a node that must stay: a new or moved one, when the
    /// changes are kept.
    pub fn purge_disappeared_node(&self, abs_path: &str, keep_changes: bool) -> bool {
        let mut data = self.data();
        if let Some(node) = data.nodes.get(abs_path).cloned() {
            if keep_changes && (item::is_new(&*node) || data.move_source(abs_path).is_some()) {
                return false;
            }
            // `get_identifier()` would read the node again without end.
            let uuid = data
                .paths_by_uuid
                .iter()
                .find(|(_, path)| *path == abs_path)
                .map(|(uuid, _)| uuid.clone());
            if let Some(uuid) = uuid {
                data.paths_by_uuid.remove(&uuid);
            }
            data.nodes.shift_remove(abs_path);
            drop(data);
            node.set_deleted();
        }
        // The parent can also forget a node that was moved away.
        true
    }

    /// Records the identifier of the node at this path.
    ///
    /// # Errors
    ///
    /// `RuntimeException` when another node has it.
    pub fn register_uuid(&self, uuid: &str, abs_path: &str) -> Result<(), Thrown> {
        let mut data = self.data();
        if let Some(path) = data.paths_by_uuid.get(uuid) {
            return Err(Thrown::new(
                "RuntimeException",
                format!(
                    "Object path for UUID \"{uuid}\" has already been registered to \"{path}\""
                ),
                0,
            ));
        }
        data.paths_by_uuid
            .insert(uuid.to_owned(), abs_path.to_owned());
        drop(data);
        Ok(())
    }
}

impl NodesByPath for ObjectManager {
    fn get_nodes_by_path_as_array(
        &self,
        paths: &[String],
        class: NodeClass,
        type_filter: &[String],
    ) -> Result<IndexMap<String, Arc<dyn NodeInterface>>, Thrown> {
        let nodes = Self::get_nodes_by_path_as_array(self, paths, class, type_filter)?;
        Ok(nodes
            .into_iter()
            .map(|(path, node)| (path, node as _))
            .collect())
    }
}

/// The nodes without the empty places.
fn found(nodes: IndexMap<String, Option<Arc<Node>>>) -> IndexMap<String, Arc<Node>> {
    nodes
        .into_iter()
        .filter_map(|(key, node)| Some((key, node?)))
        .collect()
}

fn matches_type(node: &Node, type_filter: &[String]) -> Result<bool, Thrown> {
    for name in type_filter {
        if node.is_node_type(name)? {
            return Ok(true);
        }
    }
    Ok(false)
}

/// The name of a property and the path of its node.
fn split_property_path(abs_path: &str) -> Result<(String, String), Thrown> {
    let abs_path = normalize(abs_path, false)?;
    Ok((
        PathHelper::get_node_name(&abs_path)?,
        PathHelper::get_parent_path(&abs_path)?,
    ))
}

/// Gives the operations to the transport, those of the same type that
/// follow each other at once.
fn execute_operations(
    transport: &dyn WritingInterface,
    operations: &[Operation],
) -> Result<(), Thrown> {
    let active: Vec<&Operation> = operations
        .iter()
        .filter(|operation| !operation.skip())
        .collect();
    for batch in active.chunk_by(|a, b| a.r#type() == b.r#type()) {
        let mut added = Vec::new();
        let mut moved = Vec::new();
        let mut removed = Vec::new();
        let mut properties = Vec::new();
        for operation in batch {
            match operation {
                Operation::AddNode(operation) => added.push(Arc::clone(operation)),
                Operation::MoveNode(operation) => moved.push(Arc::clone(operation)),
                Operation::RemoveNode(operation) => removed.push(Arc::clone(operation)),
                Operation::RemoveProperty(operation) => properties.push(Arc::clone(operation)),
            }
        }
        match batch[0] {
            Operation::AddNode(_) => transport.store_nodes(&added)?,
            Operation::MoveNode(_) => transport.move_nodes(&moved)?,
            Operation::RemoveNode(_) => transport.delete_nodes(&removed)?,
            Operation::RemoveProperty(_) => transport.delete_properties(&properties)?,
        }
    }
    Ok(())
}
