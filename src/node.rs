//! Upstream: jackalope/jackalope src/Jackalope/Node.php

use std::any::Any;
use std::collections::HashSet;
use std::iter;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, Weak};

use indexmap::IndexMap;
use php2rs_compatibility_tools::regex::Pcre;
use php2rs_compatibility_tools::value::{Key, PhpArray, Thrown, Value};
use php2rs_phpcr_phpcr::node_type::{
    ConstraintViolationException, NoSuchNodeTypeException, NodeDefinitionInterface,
    NodeTypeInterface, NodeTypeManagerInterface,
};
use php2rs_phpcr_phpcr::poison::IgnorePoison;
use php2rs_phpcr_phpcr::{
    ExceptionClass, Filter, InvalidItemStateException, Item as PhpcrItem, ItemExistsException,
    ItemInterface, ItemNotFoundException, ItemVisitorInterface, Iter, NamedIter, NodeInterface,
    PathNotFoundException, PropertyInterface, PropertyType, RepositoryException, SessionInterface,
    items, named_items,
};
use php2rs_phpcr_phpcr_utils::{NodeHelper, PathHelper, UUIDHelper, ValueConverter};

use crate::item::{self, ItemCore, State, forward_item};
use crate::property::to_value;
use crate::support::{alive, identical, is_exception, path, rethrow, text, values};
use crate::transport::undefined_method;
use crate::version::HistoryCache;
use crate::{
    FactoryInterface, Item, NotImplementedException, ObjectManager, Property, RawNode, RawValue,
    node_type,
};

/// The type of the root node.
const ROOT_TYPE: &str = "rep:root";
const MIXIN_TYPES: &str = "jcr:mixinTypes";
const PRIMARY_TYPE: &str = "jcr:primaryType";

/// The class that PHP makes for a node.
///
/// The [`ObjectManager`] has an object of its own for each class.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum NodeClass {
    /// `Jackalope\Node`
    #[default]
    Node,
    /// `Jackalope\Version\Version`
    Version,
    /// `Jackalope\Version\VersionHistory`
    VersionHistory,
}

impl NodeClass {
    /// The name of the PHP class.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Node => "Jackalope\\Node",
            Self::Version => "Jackalope\\Version\\Version",
            Self::VersionHistory => "Jackalope\\Version\\VersionHistory",
        }
    }
}

/// A node of the tree.
///
/// Upstream has the subclasses `Version` and `VersionHistory`. Here they are
/// nodes of another [`NodeClass`], and a node has the methods of all three.
#[derive(Debug)]
pub struct Node {
    this: Weak<Self>,
    core: ItemCore,
    class: NodeClass,
    data: Mutex<NodeData>,
    definition: OnceLock<Arc<dyn NodeDefinitionInterface>>,
    /// What a version history keeps of its versions.
    pub(crate) history: Mutex<HistoryCache>,
}

#[derive(Debug)]
struct NodeData {
    index: i64,
    primary_type: Option<String>,
    properties: IndexMap<String, Arc<Property>>,
    /// The properties that are removed and not saved.
    deleted_properties: IndexMap<String, Arc<Property>>,
    nodes: Names,
    /// The names of the child nodes in the order of the backend, when the
    /// order was changed.
    original_nodes_order: Option<Vec<String>>,
}

/// The names of the child nodes with their keys in the PHP array.
///
/// `rename()` finds the next name by its key, and thus sees the gaps that a
/// removed node leaves.
#[derive(Debug, Clone, Default)]
struct Names {
    entries: Vec<(usize, String)>,
    next: usize,
}

impl Names {
    fn list(names: impl IntoIterator<Item = String>) -> Self {
        let entries: Vec<_> = names.into_iter().enumerate().collect();
        Self {
            next: entries.len(),
            entries,
        }
    }

    fn iter(&self) -> impl Iterator<Item = &String> {
        self.entries.iter().map(|(_, name)| name)
    }

    fn to_vec(&self) -> Vec<String> {
        self.iter().cloned().collect()
    }

    fn contains(&self, name: &str) -> bool {
        self.iter().any(|own| own == name)
    }

    /// `array_search($name, $names, true)`
    fn key(&self, name: &str) -> Option<usize> {
        self.entries
            .iter()
            .find(|(_, own)| own == name)
            .map(|(key, _)| *key)
    }

    fn get(&self, key: usize) -> Option<&str> {
        self.entries
            .iter()
            .find(|(own, _)| *own == key)
            .map(|(_, name)| name.as_str())
    }

    fn push(&mut self, name: String) {
        self.entries.push((self.next, name));
        self.next += 1;
    }

    /// `unset()`: the other names keep their keys.
    fn remove(&mut self, name: &str) -> bool {
        let position = self.entries.iter().position(|(_, own)| own == name);
        if let Some(position) = position {
            self.entries.remove(position);
        }
        position.is_some()
    }

    /// `array_splice($names, $offset, 0, $name)`: the names get new keys.
    fn insert(&mut self, offset: usize, name: String) {
        let mut names = self.to_vec();
        names.insert(offset.min(names.len()), name);
        *self = Self::list(names);
    }
}

impl Node {
    /// Makes a node of the class [`NodeClass::Node`].
    ///
    /// `raw_data` is the data of the transport. A `new` node is not in the
    /// backend yet.
    pub fn new(
        factory: &Arc<dyn FactoryInterface>,
        raw_data: &RawNode,
        path: &str,
        session: &Arc<dyn SessionInterface>,
        object_manager: &Arc<ObjectManager>,
        new: bool,
    ) -> Result<Arc<Self>, Thrown> {
        Self::with_class(
            NodeClass::Node,
            factory,
            raw_data,
            path,
            session,
            object_manager,
            new,
        )
    }

    /// Makes a node of any class.
    pub fn with_class(
        class: NodeClass,
        factory: &Arc<dyn FactoryInterface>,
        raw_data: &RawNode,
        path: &str,
        session: &Arc<dyn SessionInterface>,
        object_manager: &Arc<ObjectManager>,
        new: bool,
    ) -> Result<Arc<Self>, Thrown> {
        let core = ItemCore::new(factory, path, session, object_manager, new)?;
        let node = Arc::new_cyclic(|this| Self {
            this: Weak::clone(this),
            core,
            class,
            data: Mutex::new(NodeData {
                index: 1,
                primary_type: None,
                properties: IndexMap::new(),
                deleted_properties: IndexMap::new(),
                nodes: Names::default(),
                original_nodes_order: None,
            }),
            definition: OnceLock::new(),
            history: Mutex::default(),
        });
        node.parse_data(raw_data, None)?;
        Ok(node)
    }

    /// The class of the node.
    #[must_use]
    pub const fn node_class(&self) -> NodeClass {
        self.class
    }

    fn data(&self) -> MutexGuard<'_, NodeData> {
        self.data.lock().ignore_poison()
    }

    pub(crate) fn this(&self) -> Result<Arc<Self>, Thrown> {
        alive(&self.this)
    }

    fn own_property(&self, name: &str) -> Option<Arc<Property>> {
        self.data().properties.get(name).cloned()
    }

    fn own_properties(&self) -> Vec<Arc<Property>> {
        self.data().properties.values().cloned().collect()
    }

    fn primary_type(&self) -> String {
        self.data().primary_type.clone().unwrap_or_default()
    }

    fn node_type_manager(&self) -> Result<Arc<dyn NodeTypeManagerInterface>, Thrown> {
        self.core
            .session()?
            .get_workspace()?
            .get_node_type_manager()
    }

    /// Takes over the data of the transport.
    ///
    /// `update` is `None` for a node that is just made. Otherwise it tells
    /// whether the changes of the session are kept.
    fn parse_data(&self, raw_data: &RawNode, update: Option<bool>) -> Result<(), Thrown> {
        let keep_changes = update == Some(true);
        let object_manager = self.core.object_manager()?;
        let base = self.core.path();
        // What is in these lists at the end is not in the backend any more.
        let (mut old_nodes, mut old_properties) = if update.is_some() {
            let data = self.data();
            let nodes: IndexMap<String, ()> =
                data.nodes.iter().map(|name| (name.clone(), ())).collect();
            (nodes, data.properties.clone())
        } else {
            (IndexMap::new(), IndexMap::new())
        };
        let mut nodes_in_backend = Vec::new();
        for (key, value) in raw_data.iter() {
            match value {
                RawValue::Node(_) => {
                    let child = format!("{base}/{key}");
                    if (!keep_changes
                        || old_nodes.contains_key(key)
                        || object_manager
                            .get_cached_node(&child, NodeClass::Node)
                            .is_none())
                        && !object_manager.is_node_moved(&child)
                        && !object_manager.is_node_deleted(&child)
                    {
                        nodes_in_backend.push(key.to_owned());
                    }
                    old_nodes.shift_remove(key);
                }
                RawValue::Value(value) => {
                    self.parse_property(raw_data, key, value, update, &mut old_properties)?;
                }
            }
        }
        let Some(keep_changes) = update else {
            self.data().nodes = Names::list(nodes_in_backend);
            return Ok(());
        };
        let mut data = self.data();
        if keep_changes {
            data.merge_nodes(&nodes_in_backend);
        } else {
            data.nodes = Names::list(nodes_in_backend);
            data.original_nodes_order = None;
        }
        drop(data);
        for (name, property) in old_properties {
            if !(keep_changes && item::is_new(&*property)) {
                // This is no change for the backend, so not `remove()`.
                property.set_deleted();
                self.data().properties.shift_remove(&name);
            }
        }
        for name in old_nodes.keys() {
            let purged =
                object_manager.purge_disappeared_node(&format!("{base}/{name}"), keep_changes);
            if purged && keep_changes {
                self.data().nodes.remove(name);
            }
        }
        Ok(())
    }

    /// Takes over one entry of the data that is no child node.
    ///
    /// The key of a type is `:` and the name of the property. For a binary
    /// property there is only this key, and its value is the length, or the
    /// list of lengths.
    fn parse_property(
        &self,
        raw_data: &RawNode,
        key: &str,
        value: &Value,
        update: Option<bool>,
        old_properties: &mut IndexMap<String, Arc<Property>>,
    ) -> Result<(), Thrown> {
        let keep_changes = update == Some(true);
        if let Some(name) = key.strip_prefix(':') {
            if !matches!(value, Value::Int(_) | Value::Array(_))
                || key == "::NodeIteratorSize"
                || raw_data.value(name).is_some()
            {
                return Ok(());
            }
            old_properties.shift_remove(name);
            let Some(property) = self.own_property(name) else {
                self.store_property(name, value, PropertyType::BINARY, true)?;
                return Ok(());
            };
            if !(keep_changes && item::is_modified(&*property)) {
                property.store_length(value.clone());
                if property.is_dirty() {
                    property.set_clean();
                }
            }
            return Ok(());
        }
        if update.is_some() {
            if let Some(property) = self.own_property(key) {
                old_properties.shift_remove(key);
                if keep_changes && item::is_modified(&*property) {
                    return Ok(());
                }
            } else {
                let mut data = self.data();
                if let Some(property) = data.deleted_properties.get(key).cloned() {
                    if keep_changes {
                        return Ok(());
                    }
                    data.properties
                        .insert(key.to_owned(), Arc::clone(&property));
                    drop(data);
                    property.set_clean();
                }
            }
        }
        let r#type = match key {
            "jcr:index" => {
                if let Value::Int(index) = value {
                    self.data().index = *index;
                }
                return Ok(());
            }
            PRIMARY_TYPE => {
                self.data().primary_type = Some(text(value)?);
                PropertyType::NAME
            }
            MIXIN_TYPES => PropertyType::NAME,
            // One transport gives the name of the type, another its number.
            _ => match raw_data.value(&format!(":{key}")) {
                Some(Value::Int(number)) => *number,
                Some(name) => {
                    let name = text(name)?;
                    match name.parse() {
                        Ok(number) => number,
                        Err(_) => PropertyType::value_from_name(&name)?,
                    }
                }
                None => ValueConverter.determine_type(value, false)?,
            },
        };
        self.store_property(key, value, r#type, true).map(|_| ())
    }

    /// Sets the value of a property, and makes the property when there is
    /// none.
    ///
    /// `internal` tells that the value comes from the backend. This is
    /// upstream's `_setProperty()`.
    fn store_property(
        &self,
        name: &str,
        value: &Value,
        r#type: i64,
        internal: bool,
    ) -> Result<Arc<Property>, Thrown> {
        if name.is_empty() || name.contains('/') {
            return Err(Thrown::new(
                "InvalidArgumentException",
                format!("The name '{name}' is no valid property name"),
                0,
            ));
        }
        if let Some(property) = self.own_property(name) {
            if internal {
                property.store_value(value.clone(), r#type, false)?;
                if property.is_dirty() {
                    property.set_clean();
                }
            } else {
                property.set_value(value, Some(r#type))?;
            }
            return Ok(property);
        }
        let property = Property::new(
            self.core.factory(),
            Some((r#type, value)),
            &self.child_path(name)?,
            &self.core.session()?,
            &self.core.object_manager()?,
            !internal,
        )?;
        self.data()
            .properties
            .insert(name.to_owned(), Arc::clone(&property));
        if !internal {
            Item::set_modified(self)?;
        }
        Ok(property)
    }

    /// The absolute path of a child.
    fn child_path(&self, relative: &str) -> Result<String, Thrown> {
        if relative.is_empty() {
            return Err(Thrown::new(
                "InvalidArgumentException",
                "Name can not be empty",
                0,
            ));
        }
        if relative.starts_with('/') {
            return Ok(relative.to_owned());
        }
        let path = self.core.path();
        Ok(if path == "/" {
            format!("/{relative}")
        } else {
            format!("{path}/{relative}")
        })
    }

    /// Whether the transport must change the order of the child nodes.
    #[must_use]
    pub fn needs_child_reordering(&self) -> bool {
        self.data()
            .original_nodes_order
            .as_ref()
            .is_some_and(|order| !order.is_empty())
    }

    /// The moves that make the order of the child nodes: each name with the
    /// name that comes after it, `None` for the end.
    ///
    /// After that the order is no change any more.
    pub fn get_order_commands(&self) -> Result<Vec<(String, Option<String>)>, Thrown> {
        if !self.needs_child_reordering() {
            return Ok(Vec::new());
        }
        let (original, nodes) = {
            let data = self.data();
            (
                data.original_nodes_order.clone().unwrap_or_default(),
                data.nodes.to_vec(),
            )
        };
        let commands = NodeHelper::calculate_order_before(&original, &nodes)?;
        self.data().original_nodes_order = None;
        Ok(commands)
    }

    /// Sets a property, or removes it when the value is null.
    ///
    /// Without `validate` the node types are not asked whether they allow
    /// it.
    pub fn set_property_validated(
        &self,
        name: &str,
        value: &Value,
        r#type: i64,
        validate: bool,
    ) -> Result<Option<Arc<Property>>, Thrown> {
        self.check_state()?;
        if let Some(property) = self.own_property(name) {
            match property.get_value() {
                Ok(present) if identical(&present, value) => return Ok(Some(property)),
                // A value that cannot be read can still be set.
                Err(error) if !RepositoryException::is_class_of(&error) => return Err(error),
                _ => {}
            }
        }
        let mut value = value.clone();
        if validate {
            if name == "jcr:uuid" && !self.is_node_type("mix:referenceable")? {
                return Err(ConstraintViolationException::thrown(
                    "You can only change the uuid of newly created nodes that have \"referenceable\" mixin.",
                ));
            }
            if let Value::Array(list) = &mut value {
                *list = list
                    .iter()
                    .filter(|(_, value)| !matches!(value, Value::Null))
                    .map(|(key, value)| (key.clone(), value.clone()))
                    .collect();
            }
            self.validate_property(name, &value)?;
        }
        if let Some((prefix, _)) = name.split_once(':') {
            // This gives an error for an unknown prefix.
            self.core.session()?.get_namespace_uri(prefix)?;
        }
        if matches!(value, Value::Null) {
            if let Some(property) = self.own_property(name) {
                property.remove()?;
            }
            return Ok(None);
        }
        if name == "jcr:uuid" {
            self.core
                .object_manager()?
                .register_uuid(&text(&value)?, &item::get_path(self)?)?;
        }
        self.store_property(name, &value, r#type, false).map(Some)
    }

    /// Asks the node types whether the property can have this value.
    fn validate_property(&self, name: &str, value: &Value) -> Result<(), Thrown> {
        let mut types = self.get_mixin_node_types()?;
        types.push(self.get_primary_node_type()?);
        if matches!(value, Value::Null) {
            for node_type in &types {
                node_type::assert_can_remove_property(node_type.as_ref(), name)?;
            }
            return Ok(());
        }
        let mut first_error = None;
        for node_type in &types {
            match node_type::assert_can_set_property(node_type.as_ref(), name, value) {
                Ok(()) => return Ok(()),
                Err(error) if RepositoryException::is_class_of(&error) => {
                    first_error.get_or_insert(error);
                }
                Err(error) => return Err(error),
            }
        }
        let mut types = format!("Primary type {}", self.primary_type());
        if self.own_property(MIXIN_TYPES).is_some() {
            let mixins = self.get_property_value(MIXIN_TYPES, Some(PropertyType::STRING))?;
            types.extend([", mixins ", &texts(&mixins)?.join(",")]);
        }
        Err(ConstraintViolationException::thrown_from(
            format!(
                "Can not set property {name} on node {}. Node types do not allow for this: {types}",
                self.core.path()
            ),
            0,
            first_error,
        ))
    }

    /// The names of the mixin types, `None` without the property.
    fn mixin_names(&self) -> Result<Option<Vec<String>>, Thrown> {
        self.own_property(MIXIN_TYPES)
            .map(|property| texts(&property.get_value()?))
            .transpose()
    }

    /// The properties for the transport that stores a node which was added
    /// and deleted before the same save.
    ///
    /// # Errors
    ///
    /// `InvalidItemStateException` for a node that is not deleted.
    pub fn get_properties_for_store_deleted_node(
        &self,
    ) -> Result<Vec<(String, Arc<Property>)>, Thrown> {
        if !self.is_deleted() {
            return Err(InvalidItemStateException::thrown(
                "You are not supposed to call this on a not deleted node",
            ));
        }
        let own = self.own_property(PRIMARY_TYPE).ok_or_else(|| {
            Thrown::new("Error", "Call to a member function setClean() on null", 0)
        })?;
        own.set_clean();
        let property = Property::new(
            self.core.factory(),
            Some((own.get_type()?, &own.get_value()?)),
            &self.child_path(PRIMARY_TYPE)?,
            &self.core.session()?,
            &self.core.object_manager()?,
            false,
        )?;
        own.set_deleted();
        Ok(vec![(PRIMARY_TYPE.to_owned(), property)])
    }

    /// Tells the node that a child node is gone.
    ///
    /// Without `check` the node can be dirty, and it is no error when there
    /// is no such child.
    pub fn unset_child_node(&self, name: &str, check: bool) -> Result<(), Thrown> {
        if check {
            self.check_state()?;
        }
        let mut data = self.data();
        if !data.nodes.remove(name) {
            if !check {
                return Ok(());
            }
            return Err(ItemNotFoundException::thrown(
                "Could not remove child node because it's already gone",
            ));
        }
        if let Some(order) = &mut data.original_nodes_order {
            // Upstream flips the array twice, which also removes the names
            // that are in the list two times.
            let mut seen = HashSet::from([name.to_owned()]);
            order.retain(|own| seen.insert(own.clone()));
        }
        drop(data);
        Ok(())
    }

    /// Tells the node that it has a new child node.
    ///
    /// Without `check` the node can be dirty. `name` is the name of the
    /// child when it does not have it yet.
    pub fn add_child_node(
        &self,
        node: &Arc<dyn NodeInterface>,
        check: bool,
        name: Option<&str>,
    ) -> Result<(), Thrown> {
        if check {
            self.check_state()?;
        }
        let name = match name {
            Some(name) => name.to_owned(),
            None => node.get_name()?,
        };
        let child_type = node.get_primary_node_type()?.get_name();
        node_type::assert_can_add_child_node(
            self.get_primary_node_type()?.as_ref(),
            &name,
            child_type.as_deref(),
        )?;
        let mut data = self.data();
        data.nodes.push(name.clone());
        if let Some(order) = &mut data.original_nodes_order {
            order.push(name);
        }
        drop(data);
        Ok(())
    }

    /// Tells the node that a property is removed.
    ///
    /// # Errors
    ///
    /// `ItemNotFoundException` when there is no such property.
    pub fn unset_property(&self, name: &str) -> Result<(), Thrown> {
        self.check_state()?;
        Item::set_modified(self)?;
        let mut data = self.data();
        let property = data.properties.shift_remove(name).ok_or_else(|| {
            ItemNotFoundException::thrown(
                "Implementation Error: Could not remove property from node because it is already gone",
            )
        })?;
        data.deleted_properties.insert(name.to_owned(), property);
        drop(data);
        Ok(())
    }

    /// Tells all nodes below this one that are in memory to read their data
    /// again.
    pub fn set_children_dirty(&self) -> Result<(), Thrown> {
        let path = item::get_path(self)?;
        for child in self
            .core
            .object_manager()?
            .get_cached_descendants(&path, NodeClass::Node)
        {
            Item::set_dirty(&*child, false, None)?;
        }
        Ok(())
    }
}

impl NodeData {
    /// Puts the new nodes of the backend at the right places.
    fn merge_nodes(&mut self, nodes_in_backend: &[String]) {
        for (position, name) in nodes_in_backend.iter().enumerate() {
            // Upstream makes the list of the new names before the loop, but
            // the names of the backend are all different.
            if self.nodes.contains(name) {
                continue;
            }
            if let Some(order) = &mut self.original_nodes_order {
                order.insert(position.min(order.len()), name.clone());
            }
            if position == 0 {
                self.nodes.insert(0, name.clone());
            } else if let Some(key) = self.nodes.key(&nodes_in_backend[position - 1]) {
                self.nodes.insert(key + 1, name.clone());
            } else {
                self.nodes.push(name.clone());
            }
        }
    }
}

/// The texts of a list, or of one value.
fn texts(value: &Value) -> Result<Vec<String>, Thrown> {
    values(value).iter().map(text).collect()
}

/// The names that a filter lets pass.
///
/// A name that two patterns match is there two times, as in PHP.
fn filter_names(filter: Option<&Filter>, names: Vec<String>) -> Vec<String> {
    let patterns: Vec<Option<Pcre>> = match filter {
        None => return names,
        Some(Filter::Pattern(pattern)) => vec![name_pattern(pattern)],
        Some(Filter::Names(patterns)) => patterns.iter().map(|name| name_pattern(name)).collect(),
    };
    let mut filtered = Vec::new();
    for name in names {
        for pattern in patterns.iter().flatten() {
            if pattern.is_match(name.as_bytes()).unwrap_or(false) {
                filtered.push(name.clone());
            }
        }
    }
    filtered
}

/// The regular expression of a filter. One that PHP cannot use, because a
/// character in it is not escaped, matches nothing.
fn name_pattern(filter: &str) -> Option<Pcre> {
    let mut pattern = String::from("/^");
    for character in filter
        .trim_matches([' ', '\n', '\r', '\t', '\x0b', '\0'])
        .chars()
    {
        match character {
            '*' => pattern.push_str(".*"),
            '.' | '\\' | '{' | '}' | '(' | ')' | '+' | '^' | '$' => {
                pattern.extend(['\\', character]);
            }
            _ => pattern.push(character),
        }
    }
    pattern.push_str("$/");
    Pcre::new(pattern.as_bytes()).ok()
}

/// The names of the types that a filter names.
fn type_names(filter: &Filter) -> Vec<String> {
    match filter {
        Filter::Pattern(name) => vec![name.clone()],
        Filter::Names(names) => names.clone(),
    }
}

/// The error of a relative path that is absolute or empty.
fn assert_relative(path: &str) -> Result<(), Thrown> {
    if path.is_empty() || path.starts_with('/') {
        return Err(Thrown::new(
            "InvalidArgumentException",
            format!("'{path}' is not a relative path"),
            0,
        ));
    }
    Ok(())
}

impl Item for Node {
    fn core(&self) -> &ItemCore {
        &self.core
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn to_item(&self) -> Result<PhpcrItem, Thrown> {
        Ok(PhpcrItem::Node(self.this()?))
    }

    fn refresh(&self, keep_changes: bool, internal: bool) -> Result<(), Thrown> {
        if !internal && self.is_deleted() {
            return Err(InvalidItemStateException::thrown(
                "This item has been removed and can not be refreshed",
            ));
        }
        let object_manager = self.core.object_manager()?;
        let path = self.core.path();
        let backend_path = self.core.old_path().unwrap_or_else(|| path.clone());
        match object_manager.get_transport().get_node(&backend_path) {
            Ok(data) => self.parse_data(&data, Some(keep_changes)),
            Err(error) if ItemNotFoundException::is_class_of(&error) => {
                // Another session deleted the node.
                if !object_manager.purge_disappeared_node(&path, keep_changes) {
                    return Err(Thrown::new(
                        "LogicException",
                        format!("{path} should be purged and not kept"),
                        0,
                    ));
                }
                // Without data, all children and properties are gone.
                self.parse_data(&RawNode::new(), Some(false))?;
                if !internal {
                    self.set_deleted();
                }
                Ok(())
            }
            Err(error) => Err(error),
        }
    }

    /// The properties are saved too.
    fn confirm_saved(&self) -> Result<(), Thrown> {
        for property in self.own_properties() {
            if item::is_modified(&*property) || item::is_new(&*property) {
                property.confirm_saved()?;
            }
        }
        self.data().deleted_properties.clear();
        item::confirm_saved(self)
    }

    /// The properties move too.
    fn set_path(&self, path: &str, is_move: bool) -> Result<(), Thrown> {
        item::set_path(self, path, is_move)?;
        for property in self.own_properties() {
            let name = property.get_name()?;
            property.set_path(&format!("{path}/{name}"), is_move)?;
        }
        Ok(())
    }

    /// The properties must be read again too, when the changes are kept.
    /// New properties stay as they are.
    fn set_dirty(&self, keep_changes: bool, target_state: Option<State>) -> Result<(), Thrown> {
        self.core.set_dirty(keep_changes, target_state)?;
        if keep_changes {
            for property in self.own_properties() {
                if property.get_state() != State::New {
                    property.set_dirty(keep_changes, target_state)?;
                }
            }
        }
        Ok(())
    }

    /// The properties are deleted too.
    fn set_deleted(&self) {
        self.core.set_state(State::Deleted);
        for property in self.own_properties() {
            property.set_deleted();
        }
    }

    fn begin_transaction(&self) {
        item::begin_transaction(self);
        for property in self.own_properties() {
            property.begin_transaction();
        }
    }

    fn commit_transaction(&self) {
        item::commit_transaction(self);
        for property in self.own_properties() {
            property.commit_transaction();
        }
    }

    fn rollback_transaction(&self) {
        item::rollback_transaction(self);
        for property in self.own_properties() {
            property.rollback_transaction();
        }
    }
}

impl ItemInterface for Node {
    forward_item!();

    fn is_node(&self) -> bool {
        true
    }

    fn remove(&self) -> Result<(), Thrown> {
        if self.class == NodeClass::Version {
            return Err(RepositoryException::thrown(
                "You can not remove a version like this, use VersionHistory.removeVersion()",
            ));
        }
        self.check_state()?;
        let parent = item::get_parent(self)?;
        node_type::assert_can_remove_node(
            parent.get_primary_node_type()?.as_ref(),
            &item::get_name(self)?,
        )?;
        parent.unset_child_node(&self.core.name(), true)?;
        // After this the node has no parent any more.
        item::remove(self)
    }

    fn class(&self) -> &str {
        self.class.name()
    }
}

impl NodeInterface for Node {
    fn add_node(
        &self,
        rel_path: &str,
        primary_node_type_name: Option<&str>,
    ) -> Result<Arc<dyn NodeInterface>, Thrown> {
        self.check_state()?;
        let session = self.core.session()?;
        let object_manager = self.core.object_manager()?;
        if rel_path.contains('/') {
            // Another node is the parent.
            let new_path = path(PathHelper::absolutize_path(
                rel_path,
                &item::get_path(self)?,
                true,
                true,
            ))?;
            let parent_path = PathHelper::get_parent_path(&new_path)?;
            let name = PathHelper::get_node_name(&new_path)?;
            return match object_manager.get_node_by_path(&parent_path, NodeClass::Node) {
                Ok(parent) => parent.add_node(&name, primary_node_type_name),
                Err(error) if ItemNotFoundException::is_class_of(&error) => {
                    if session.property_exists(&parent_path)? {
                        return Err(ConstraintViolationException::thrown(format!(
                            "Node '{}': Not allowed to add a node below property at {parent_path}",
                            self.core.path()
                        )));
                    }
                    rethrow::<_, ItemNotFoundException, PathNotFoundException>(Err(error))
                }
                Err(error) => Err(error),
            };
        }
        let primary_type = self.primary_type();
        let node_type_name = match primary_node_type_name {
            Some(name) => Some(name.to_owned()),
            None if primary_type == ROOT_TYPE => Some("nt:unstructured".to_owned()),
            None => {
                let definitions = self
                    .node_type_manager()?
                    .get_node_type(&primary_type)?
                    .get_child_node_definitions()?;
                let mut name = None;
                for definition in definitions {
                    if definition.get_default_primary_type()?.is_some() {
                        name = definition.get_default_primary_type_name();
                        break;
                    }
                }
                name
            }
        };
        let own_path = self.core.path();
        let node_type_name = node_type_name.ok_or_else(|| {
            ConstraintViolationException::thrown(format!(
                "No matching child node definition found for `{rel_path}' in type `{primary_type}' for node '{own_path}'. Please specify the type explicitly."
            ))
        })?;
        if rel_path.contains(']') {
            return Err(RepositoryException::thrown(format!(
                "The node '{own_path}' does not allow an index in name of newly created node: {rel_path}"
            )));
        }
        if self.data().nodes.contains(rel_path) {
            return Err(ItemExistsException::thrown(format!(
                "The node '{own_path}' already has a child named '{rel_path}''."
            )));
        }
        let mut data = RawNode::new();
        data.set(PRIMARY_TYPE, Value::string(node_type_name));
        let child_path = self.child_path(rel_path)?;
        let node = Self::new(
            self.core.factory(),
            &data,
            &child_path,
            &session,
            &object_manager,
            true,
        )?;
        let child: Arc<dyn NodeInterface> = Arc::clone(&node) as _;
        self.add_child_node(&child, false, None)?;
        object_manager.add_node(&child_path, &node)?;
        if let Some(order) = &mut self.data().original_nodes_order {
            // Upstream adds the name here again.
            order.push(rel_path.to_owned());
        }
        Item::set_modified(self)?;
        Ok(node)
    }

    fn add_node_auto_named(
        &self,
        name_hint: Option<&str>,
        primary_node_type_name: Option<&str>,
    ) -> Result<Arc<dyn NodeInterface>, Thrown> {
        let namespaces = self
            .core
            .session()?
            .get_workspace()?
            .get_namespace_registry()?
            .get_namespaces()?;
        let used = self.data().nodes.to_vec();
        let name = NodeHelper::generate_auto_node_name(&used, &namespaces, "jcr", name_hint)?;
        self.add_node(&name, primary_node_type_name)
    }

    fn order_before(
        &self,
        src_child_rel_path: &str,
        dest_child_rel_path: Option<&str>,
    ) -> Result<(), Thrown> {
        if Some(src_child_rel_path) == dest_child_rel_path {
            return Ok(());
        }
        let nodes = {
            let mut data = self.data();
            let nodes = data.nodes.to_vec();
            data.original_nodes_order
                .get_or_insert_with(|| nodes.clone());
            nodes
        };
        let ordered =
            NodeHelper::order_before_array(src_child_rel_path, dest_child_rel_path, &nodes)?;
        self.data().nodes = Names::list(ordered);
        Item::set_modified(self)
    }

    fn rename(&self, new_name: &str) -> Result<(), Thrown> {
        let parent = item::get_parent(self)?;
        parent.check_state()?;
        let next = {
            let names = &parent.data().nodes;
            let key = names.key(&self.core.name()).unwrap_or_default();
            names.get(key + 1).map(str::to_owned)
        };
        let new_path = format!("{}/{new_name}", self.core.parent_path().unwrap_or_default());
        let new_path = if new_path.starts_with("//") {
            &new_path[1..]
        } else {
            &new_path
        };
        self.core.session()?.r#move(&self.core.path(), new_path)?;
        // PHP takes the name "0" for false.
        if let Some(next) = next.filter(|next| next != "0") {
            item::get_parent(self)?.order_before(new_name, Some(&next))?;
        }
        Ok(())
    }

    /// Sets a property. Null removes it; then the result is the property
    /// that was removed, or a deleted property when there was none.
    fn set_property(
        &self,
        name: &str,
        value: &Value,
        r#type: Option<i64>,
    ) -> Result<Arc<dyn PropertyInterface>, Thrown> {
        let r#type = r#type.unwrap_or(PropertyType::UNDEFINED);
        let present = self.own_property(name);
        if let Some(property) = self.set_property_validated(name, value, r#type, true)? {
            return Ok(property);
        }
        if let Some(property) = present {
            return Ok(property);
        }
        let property = Property::new(
            self.core.factory(),
            None,
            &self.child_path(name)?,
            &self.core.session()?,
            &self.core.object_manager()?,
            true,
        )?;
        property.set_deleted();
        Ok(property)
    }

    fn get_node(&self, rel_path: &str) -> Result<Arc<dyn NodeInterface>, Thrown> {
        self.check_state()?;
        if rel_path.is_empty() || rel_path.starts_with('/') {
            return Err(PathNotFoundException::thrown(format!(
                "{rel_path} is not a relative path"
            )));
        }
        let node = path(PathHelper::absolutize_path(
            rel_path,
            &self.core.path(),
            false,
            true,
        ))
        .and_then(|path| {
            self.core
                .object_manager()?
                .get_node_by_path(&path, NodeClass::Node)
        });
        Ok(rethrow::<_, ItemNotFoundException, PathNotFoundException>(
            node,
        )?)
    }

    fn get_nodes(
        &self,
        name_filter: Option<&Filter>,
        type_filter: Option<&Filter>,
    ) -> Result<NamedIter<Arc<dyn NodeInterface>>, Thrown> {
        self.check_state()?;
        let names = filter_names(name_filter, self.data().nodes.to_vec());
        let mut result: IndexMap<String, Arc<dyn NodeInterface>> = IndexMap::new();
        if !names.is_empty() {
            let base = self.core.path();
            let paths = names
                .iter()
                .map(|name| path(PathHelper::absolutize_path(name, &base, false, true)))
                .collect::<Result<_, _>>()?;
            for entry in self.core.object_manager()?.get_nodes_by_path(
                paths,
                NodeClass::Node,
                type_filter.map_or_default(type_names),
            )? {
                let (_, node) = entry?;
                result.insert(node.get_name()?, node);
            }
        }
        Ok(named_items(result.into_iter().collect()))
    }

    fn get_node_names(
        &self,
        name_filter: Option<&Filter>,
        type_filter: Option<&Filter>,
    ) -> Result<Iter<String>, Thrown> {
        self.check_state()?;
        if let Some(type_filter) = type_filter {
            return self
                .core
                .object_manager()?
                .filter_child_node_names_by_type(self, name_filter, &type_names(type_filter))
                .map(items);
        }
        Ok(items(filter_names(name_filter, self.data().nodes.to_vec())))
    }

    fn get_property(&self, rel_path: &str) -> Result<Arc<dyn PropertyInterface>, Thrown> {
        self.check_state()?;
        if rel_path.contains('/') {
            return self
                .core
                .session()?
                .get_property(&self.child_path(rel_path)?);
        }
        let property = self.own_property(rel_path).ok_or_else(|| {
            PathNotFoundException::thrown(format!("Property {rel_path} in {}", self.core.path()))
        })?;
        if property.is_deleted() {
            return Err(PathNotFoundException::thrown(format!(
                "Property '{rel_path}' of {} is deleted",
                self.core.path()
            )));
        }
        Ok(property)
    }

    fn get_property_value(&self, name: &str, r#type: Option<i64>) -> Result<Value, Thrown> {
        self.check_state()?;
        let value = self.get_property(name)?.get_value()?;
        match r#type {
            Some(r#type) => ValueConverter.convert_type(&value, r#type, PropertyType::UNDEFINED),
            None => Ok(value),
        }
    }

    fn get_property_value_with_default(
        &self,
        rel_path: &str,
        default_value: &Value,
    ) -> Result<Value, Thrown> {
        if self.has_property(rel_path)? {
            return self.get_property_value(rel_path, None);
        }
        Ok(default_value.clone())
    }

    fn get_properties(
        &self,
        name_filter: Option<&Filter>,
    ) -> Result<NamedIter<Arc<dyn PropertyInterface>>, Thrown> {
        self.check_state()?;
        let names = filter_names(
            name_filter,
            self.data().properties.keys().cloned().collect(),
        );
        let mut result: IndexMap<String, Arc<dyn PropertyInterface>> = IndexMap::new();
        for name in names {
            if let Some(property) = self.own_property(&name) {
                result.insert(name, property);
            }
        }
        Ok(named_items(result.into_iter().collect()))
    }

    fn get_properties_values(
        &self,
        name_filter: Option<&Filter>,
        dereference: bool,
    ) -> Result<PhpArray, Thrown> {
        let mut result = PhpArray::new();
        for entry in self.get_properties(name_filter)? {
            let (name, property) = entry?;
            let is_path = matches!(
                property.get_type()?,
                PropertyType::REFERENCE | PropertyType::WEAKREFERENCE | PropertyType::PATH
            );
            let value = if !dereference && is_path {
                to_value(property.get_string()?.map(Value::String))
            } else {
                property.get_value()?
            };
            result.insert(Key::from(name.as_str()), value);
        }
        Ok(result)
    }

    fn get_primary_item(&self) -> Result<PhpcrItem, Thrown> {
        let own_path = self.core.path();
        let item = self
            .get_primary_node_type()
            .and_then(|node_type| {
                node_type
                    .get_primary_item_name()
                    .map(|name| self.core.session()?.get_item(&format!("{own_path}/{name}")))
                    .transpose()
            })
            .map_err(|error| {
                if !is_exception(&error) {
                    return error;
                }
                RepositoryException::thrown(format!(
                    "An error occured while reading the primary item of the node '{own_path}': {}",
                    error.message.to_string_lossy()
                ))
            })?;
        item.ok_or_else(|| {
            ItemNotFoundException::thrown(format!("No primary item found for node '{own_path}'"))
        })
    }

    fn get_identifier(&self) -> Result<String, Thrown> {
        self.check_state()?;
        if self.is_node_type("mix:referenceable")? {
            if self.own_property("jcr:uuid").is_none() {
                self.set_property(
                    "jcr:uuid",
                    &Value::string(UUIDHelper::generate_uuid()),
                    None,
                )?;
            }
            return text(&self.get_property_value("jcr:uuid", None)?);
        }
        item::get_path(self)
    }

    fn get_index(&self) -> Result<i64, Thrown> {
        self.check_state()?;
        Ok(self.data().index)
    }

    fn get_references(
        &self,
        name: Option<&str>,
    ) -> Result<NamedIter<Arc<dyn PropertyInterface>>, Thrown> {
        self.check_state()?;
        self.core
            .object_manager()?
            .get_references(&self.core.path(), name)
            .map(named_items)
    }

    fn get_weak_references(
        &self,
        name: Option<&str>,
    ) -> Result<NamedIter<Arc<dyn PropertyInterface>>, Thrown> {
        self.check_state()?;
        self.core
            .object_manager()?
            .get_weak_references(&self.core.path(), name)
            .map(named_items)
    }

    fn has_node(&self, rel_path: &str) -> Result<bool, Thrown> {
        self.check_state()?;
        if !rel_path.contains('/') {
            return Ok(self.data().nodes.contains(rel_path));
        }
        assert_relative(rel_path)?;
        self.core
            .session()?
            .node_exists(&self.child_path(rel_path)?)
    }

    fn has_property(&self, rel_path: &str) -> Result<bool, Thrown> {
        self.check_state()?;
        if !rel_path.contains('/') {
            return Ok(self.own_property(rel_path).is_some());
        }
        assert_relative(rel_path)?;
        self.core
            .session()?
            .property_exists(&self.child_path(rel_path)?)
    }

    fn has_nodes(&self) -> Result<bool, Thrown> {
        self.check_state()?;
        Ok(!self.data().nodes.entries.is_empty())
    }

    fn has_properties(&self) -> Result<bool, Thrown> {
        self.check_state()?;
        Ok(!self.data().properties.is_empty())
    }

    fn get_primary_node_type(&self) -> Result<Arc<dyn NodeTypeInterface>, Thrown> {
        self.check_state()?;
        self.node_type_manager()?
            .get_node_type(&self.primary_type())
    }

    fn get_mixin_node_types(&self) -> Result<Vec<Arc<dyn NodeTypeInterface>>, Thrown> {
        self.check_state()?;
        let Some(names) = self.mixin_names()? else {
            return Ok(Vec::new());
        };
        let manager = self.node_type_manager()?;
        names
            .iter()
            .map(|name| manager.get_node_type(name))
            .collect()
    }

    fn is_node_type(&self, node_type_name: &str) -> Result<bool, Thrown> {
        self.check_state()?;
        let primary_type = self.primary_type();
        if primary_type == node_type_name {
            return Ok(true);
        }
        let mixins = self.mixin_names()?.unwrap_or_default();
        if mixins.iter().any(|name| name == node_type_name) {
            return Ok(true);
        }
        let manager = self.node_type_manager()?;
        for name in iter::once(&primary_type).chain(&mixins) {
            if manager.get_node_type(name)?.is_node_type(node_type_name)? {
                return Ok(true);
            }
        }
        Ok(false)
    }

    fn set_primary_type(&self, _node_type_name: &str) -> Result<(), Thrown> {
        self.check_state()?;
        Err(NotImplementedException::thrown("Write"))
    }

    fn add_mixin(&self, mixin_name: &str) -> Result<(), Thrown> {
        assert_mixin(self.node_type_manager()?.as_ref(), mixin_name)?;
        self.check_state()?;
        if let Some(property) = self.own_property(MIXIN_TYPES) {
            if texts(&property.get_value()?)?
                .iter()
                .any(|name| name == mixin_name)
            {
                return Ok(());
            }
            property.add_value(&Value::string(mixin_name))?;
        } else {
            self.set_property(
                MIXIN_TYPES,
                &Value::Array(PhpArray::list([Value::string(mixin_name)])),
                Some(PropertyType::NAME),
            )?;
        }
        Item::set_modified(self)
    }

    fn remove_mixin(&self, mixin_name: &str) -> Result<(), Thrown> {
        self.check_state()?;
        let unknown =
            || NoSuchNodeTypeException::thrown(format!("Node does not have type {mixin_name}"));
        let mut mixins = self.mixin_names()?.ok_or_else(unknown)?;
        let position = mixins
            .iter()
            .position(|name| name == mixin_name)
            .ok_or_else(unknown)?;
        mixins.remove(position);
        let mixins = PhpArray::list(mixins.into_iter().map(Value::string));
        self.set_property(MIXIN_TYPES, &Value::Array(mixins), None)
            .map(|_| ())
    }

    fn set_mixins(&self, mixin_names: &[String]) -> Result<(), Thrown> {
        let mut to_add = mixin_names.to_vec();
        let mut to_remove = Vec::new();
        if self.has_property(MIXIN_TYPES)? {
            for mixin in texts(&self.get_property_value(MIXIN_TYPES, None)?)? {
                match to_add.iter().position(|name| *name == mixin) {
                    Some(position) => {
                        to_add.remove(position);
                    }
                    None => to_remove.push(mixin),
                }
            }
        }
        // All types must exist before the first change.
        if !to_add.is_empty() {
            let manager = self.node_type_manager()?;
            for name in &to_add {
                assert_mixin(manager.as_ref(), name)?;
            }
        }
        for name in &to_add {
            self.add_mixin(name)?;
        }
        for name in &to_remove {
            self.remove_mixin(name)?;
        }
        Ok(())
    }

    fn can_add_mixin(&self, _mixin_name: &str) -> Result<bool, Thrown> {
        self.check_state()?;
        Err(NotImplementedException::thrown("Write"))
    }

    fn get_definition(&self) -> Result<Arc<dyn NodeDefinitionInterface>, Thrown> {
        self.check_state()?;
        if self.primary_type() == ROOT_TYPE {
            return Err(NotImplementedException::thrown(
                "what is the definition of the root node?",
            ));
        }
        if let Some(definition) = self.definition.get() {
            return Ok(Arc::clone(definition));
        }
        let definition =
            item::find_item_definition(self, NodeTypeInterface::get_child_node_definitions)?;
        Ok(Arc::clone(self.definition.get_or_init(|| definition)))
    }

    fn update(&self, src_workspace: &str) -> Result<(), Thrown> {
        self.check_state()?;
        if item::is_new(self) {
            return Ok(());
        }
        self.core
            .object_manager()?
            .get_transport()
            .as_writing()
            .ok_or_else(|| undefined_method("WritingInterface"))?
            .update_node(&self.this()?, src_workspace)?;
        Item::set_dirty(self, false, None)?;
        self.set_children_dirty()
    }

    fn get_corresponding_node_path(&self, workspace_name: &str) -> Result<String, Thrown> {
        self.check_state()?;
        let identifier = self.get_identifier()?;
        self.core
            .object_manager()?
            .get_transport()
            .get_node_path_for_identifier(&identifier, Some(workspace_name))
    }

    fn get_shared_set(&self) -> Result<NamedIter<Arc<dyn NodeInterface>>, Thrown> {
        self.check_state()?;
        Err(NotImplementedException::thrown(""))
    }

    fn remove_shared_set(&self) -> Result<(), Thrown> {
        self.check_state()?;
        Item::set_modified(self)?;
        Err(NotImplementedException::thrown("Write"))
    }

    fn remove_share(&self) -> Result<(), Thrown> {
        self.check_state()?;
        Item::set_modified(self)?;
        Err(NotImplementedException::thrown("Write"))
    }

    fn is_checked_out(&self) -> Result<bool, Thrown> {
        self.check_state()?;
        self.core
            .session()?
            .get_workspace()?
            .get_version_manager()?
            .is_checked_out(&item::get_path(self)?)
    }

    fn is_locked(&self) -> Result<bool, Thrown> {
        self.check_state()?;
        Err(NotImplementedException::thrown(""))
    }

    fn follow_lifecycle_transition(&self, _transition: &str) -> Result<(), Thrown> {
        self.check_state()?;
        Item::set_modified(self)?;
        Err(NotImplementedException::thrown("Write"))
    }

    fn get_allowed_lifecycle_transitions(&self) -> Result<Vec<String>, Thrown> {
        self.check_state()?;
        Err(NotImplementedException::thrown("Write"))
    }
}

/// The error of a type that is no mixin type.
fn assert_mixin(manager: &dyn NodeTypeManagerInterface, name: &str) -> Result<(), Thrown> {
    if manager.get_node_type(name)?.is_mixin() {
        return Ok(());
    }
    Err(ConstraintViolationException::thrown(format!(
        "Trying to add a mixin '{name}' that is a primary type"
    )))
}
