//! Upstream: jackalope/jackalope src/Jackalope/NodeType/NodeTypeManager.php

use std::mem;
use std::sync::{Arc, Mutex, Weak};

use indexmap::IndexMap;
use php2rs_compatibility_tools::value::Thrown;
use php2rs_phpcr_phpcr::node_type::{
    NoSuchNodeTypeException, NodeDefinitionTemplateInterface, NodeTypeDefinitionInterface,
    NodeTypeExistsException, NodeTypeInterface, NodeTypeManagerInterface,
    NodeTypeTemplateInterface, PropertyDefinitionTemplateInterface,
};
use php2rs_phpcr_phpcr::poison::IgnorePoison;
use php2rs_phpcr_phpcr::{
    ExceptionClass, NamedIter, NamespaceRegistryInterface, RepositoryException, named_items,
};

use crate::node_type::{NodeType, NodeTypeDefinition};
use crate::support::alive;
use crate::{FactoryInterface, NotImplementedException, ObjectManager};

type NodeTypes = IndexMap<String, Arc<NodeType>>;

/// Node types with their names.
pub type NamedNodeTypes = Vec<(String, Arc<dyn NodeTypeInterface>)>;

/// The node types of a workspace.
///
/// The manager gets a type from the transport when it is needed first.
#[derive(Debug)]
pub struct NodeTypeManager {
    this: Weak<Self>,
    factory: Arc<dyn FactoryInterface>,
    object_manager: Weak<ObjectManager>,
    namespace_registry: Arc<dyn NamespaceRegistryInterface>,
    types: Mutex<Types>,
}

#[derive(Debug, Default)]
struct Types {
    primary: NodeTypes,
    mixin: NodeTypes,
    /// The direct subtypes of each type.
    tree: IndexMap<String, NodeTypes>,
    fetched_all_from_backend: bool,
}

impl Types {
    fn get(&self, name: &str) -> Option<&Arc<NodeType>> {
        self.primary.get(name).or_else(|| self.mixin.get(name))
    }

    fn add(&mut self, node_type: Arc<NodeType>) {
        let name = node_type.get_name().unwrap_or_default();
        for supertype in node_type.get_declared_supertype_names() {
            self.tree
                .entry(supertype)
                .or_default()
                .insert(name.clone(), Arc::clone(&node_type));
        }
        if node_type.is_mixin() {
            self.mixin.insert(name, node_type);
        } else {
            self.primary.insert(name, node_type);
        }
    }

    fn collect_subtypes(&self, name: &str, found: &mut NodeTypes) {
        for (subtype_name, subtype) in self.tree.get(name).into_iter().flatten() {
            found.insert(subtype_name.clone(), Arc::clone(subtype));
            self.collect_subtypes(subtype_name, found);
        }
    }
}

fn list<'a>(types: impl IntoIterator<Item = (&'a String, &'a Arc<NodeType>)>) -> NamedNodeTypes {
    types
        .into_iter()
        .map(|(name, node_type)| (name.clone(), Arc::clone(node_type) as _))
        .collect()
}

impl NodeTypeManager {
    /// Makes the manager. The user must keep the object manager.
    pub fn new(
        factory: Arc<dyn FactoryInterface>,
        object_manager: Weak<ObjectManager>,
        namespace_registry: Arc<dyn NamespaceRegistryInterface>,
    ) -> Arc<Self> {
        Arc::new_cyclic(|this| Self {
            this: Weak::clone(this),
            factory,
            object_manager,
            namespace_registry,
            types: Mutex::default(),
        })
    }

    /// Gets one node type from the backend, or all without a name.
    fn fetch_node_types(&self, name: Option<&str>) -> Result<(), Thrown> {
        {
            let types = self.types.lock().ignore_poison();
            if types.fetched_all_from_backend || name.is_some_and(|name| types.get(name).is_some())
            {
                return Ok(());
            }
        }
        let object_manager = alive(&self.object_manager)?;
        let fetched = if let Some(name) = name {
            object_manager.get_node_type(name)?
        } else {
            let fetched = object_manager.get_node_types(&[])?;
            self.types.lock().ignore_poison().fetched_all_from_backend = true;
            fetched
        };
        for data in fetched {
            let node_type = NodeType::from_data(&self.factory, Weak::clone(&self.this), data);
            let mut types = self.types.lock().ignore_poison();
            // Do not replace a type that was changed locally.
            if types
                .get(&node_type.get_name().unwrap_or_default())
                .is_none()
            {
                types.add(Arc::new(node_type));
            }
        }
        Ok(())
    }

    /// The direct subtypes of a node type, by name.
    pub fn get_declared_subtypes(&self, node_type_name: &str) -> Result<NamedNodeTypes, Thrown> {
        self.fetch_node_types(None)?;
        let types = self.types.lock().ignore_poison();
        Ok(list(types.tree.get(node_type_name).into_iter().flatten()))
    }

    /// The direct and indirect subtypes of a node type, by name.
    pub fn get_subtypes(&self, node_type_name: &str) -> Result<NamedNodeTypes, Thrown> {
        self.fetch_node_types(None)?;
        let mut found = NodeTypes::new();
        self.types
            .lock()
            .ignore_poison()
            .collect_subtypes(node_type_name, &mut found);
        Ok(list(&found))
    }

    fn create_node_type(
        &self,
        definition: &dyn NodeTypeDefinitionInterface,
        allow_update: bool,
    ) -> Result<Arc<NodeType>, Thrown> {
        let name = definition.get_name();
        if !allow_update && name.is_none() {
            // Upstream asks for the type `null`, which reads all types.
            self.fetch_node_types(None)?;
        }
        let name = name.unwrap_or_default();
        if !allow_update && self.has_node_type(&name)? {
            return Err(NodeTypeExistsException::thrown(format!(
                "NodeType already existing: {name}"
            )));
        }
        let definition = NodeTypeDefinition::from_definition(Weak::clone(&self.this), definition);
        Ok(Arc::new(NodeType::new(definition)))
    }
}

/// The texts between square brackets, which are the names of the types in a
/// CND.
fn bracketed(mut cnd: &str) -> Vec<&str> {
    let mut names = Vec::new();
    while let Some((name, rest)) = cnd
        .split_once('[')
        .and_then(|(_, rest)| rest.split_once(']'))
    {
        names.push(name);
        cnd = rest;
    }
    names
}

impl NodeTypeManagerInterface for NodeTypeManager {
    fn get_node_type(&self, node_type_name: &str) -> Result<Arc<dyn NodeTypeInterface>, Thrown> {
        if node_type_name.is_empty() {
            return Err(NoSuchNodeTypeException::thrown(
                "nodeTypeName is empty string",
            ));
        }
        let name = if let Some(expanded) = node_type_name.strip_prefix('{') {
            let mut parts = expanded.split('}');
            let uri = parts.next().unwrap_or_default();
            let prefix = self.namespace_registry.get_prefix(uri)?;
            format!("{prefix}:{}", parts.next().unwrap_or_default())
        } else {
            node_type_name.to_owned()
        };
        self.fetch_node_types(Some(&name))?;
        let types = self.types.lock().ignore_poison();
        types
            .get(&name)
            .map(|node_type| Arc::clone(node_type) as _)
            .ok_or_else(|| NoSuchNodeTypeException::thrown(name))
    }

    fn has_node_type(&self, name: &str) -> Result<bool, Thrown> {
        match self.fetch_node_types(Some(name)) {
            Err(error) if NoSuchNodeTypeException::is_class_of(&error) => return Ok(false),
            result => result?,
        }
        Ok(self.types.lock().ignore_poison().get(name).is_some())
    }

    fn get_all_node_types(&self) -> Result<NamedIter<Arc<dyn NodeTypeInterface>>, Thrown> {
        self.fetch_node_types(None)?;
        let types = self.types.lock().ignore_poison();
        let mut all = types.primary.clone();
        all.extend(types.mixin.clone());
        drop(types);
        Ok(named_items(list(&all)))
    }

    fn get_primary_node_types(&self) -> Result<NamedIter<Arc<dyn NodeTypeInterface>>, Thrown> {
        self.fetch_node_types(None)?;
        Ok(named_items(list(
            &self.types.lock().ignore_poison().primary,
        )))
    }

    fn get_mixin_node_types(&self) -> Result<NamedIter<Arc<dyn NodeTypeInterface>>, Thrown> {
        self.fetch_node_types(None)?;
        Ok(named_items(list(&self.types.lock().ignore_poison().mixin)))
    }

    fn create_node_type_template(
        &self,
        ntd: Option<&Arc<dyn NodeTypeDefinitionInterface>>,
    ) -> Result<Arc<dyn NodeTypeTemplateInterface>, Thrown> {
        Ok(self
            .factory
            .node_type_template(Weak::clone(&self.this), ntd.map(Arc::as_ref)))
    }

    fn create_node_definition_template(
        &self,
    ) -> Result<Arc<dyn NodeDefinitionTemplateInterface>, Thrown> {
        Ok(self
            .factory
            .node_definition_template(Weak::clone(&self.this) as _))
    }

    fn create_property_definition_template(
        &self,
    ) -> Result<Arc<dyn PropertyDefinitionTemplateInterface>, Thrown> {
        Ok(self
            .factory
            .property_definition_template(Weak::clone(&self.this) as _))
    }

    /// Registers the definition and gives the new node type. Upstream gives
    /// the definition back.
    fn register_node_type(
        &self,
        ntd: &Arc<dyn NodeTypeDefinitionInterface>,
        allow_update: bool,
    ) -> Result<Arc<dyn NodeTypeInterface>, Thrown> {
        let mut registered = self.register_node_types(&[Arc::clone(ntd)], allow_update)?;
        let (_, node_type) = registered
            .next()
            .ok_or_else(|| RepositoryException::thrown("No node type was registered"))??;
        Ok(node_type)
    }

    fn register_node_types(
        &self,
        definitions: &[Arc<dyn NodeTypeDefinitionInterface>],
        allow_update: bool,
    ) -> Result<NamedIter<Arc<dyn NodeTypeInterface>>, Thrown> {
        // Make all of them first: all or nothing.
        let mut node_types = NodeTypes::new();
        for definition in definitions {
            let node_type = self.create_node_type(definition.as_ref(), allow_update)?;
            node_types.insert(definition.get_name().unwrap_or_default(), node_type);
        }
        alive(&self.object_manager)?.register_node_types(definitions, allow_update)?;
        let mut types = self.types.lock().ignore_poison();
        for node_type in node_types.values() {
            types.add(Arc::clone(node_type));
        }
        drop(types);
        Ok(named_items(list(&node_types)))
    }

    fn register_node_types_cnd(
        &self,
        cnd: &str,
        allow_update: bool,
    ) -> Result<NamedIter<Arc<dyn NodeTypeInterface>>, Thrown> {
        // The new types must come from the backend.
        let fetched = {
            let mut types = self.types.lock().ignore_poison();
            mem::replace(&mut types.fetched_all_from_backend, false)
        };
        alive(&self.object_manager)?.register_node_types_cnd(cnd, allow_update)?;
        let mut registered = IndexMap::new();
        for name in bracketed(cnd) {
            registered.insert(name.to_owned(), self.get_node_type(name)?);
        }
        self.types.lock().ignore_poison().fetched_all_from_backend = fetched;
        Ok(named_items(registered.into_iter().collect()))
    }

    /// Forgets the node type, and then fails: upstream does not tell the
    /// backend.
    fn unregister_node_type(&self, name: &str) -> Result<(), Thrown> {
        let mut types = self.types.lock().ignore_poison();
        let removed = types
            .primary
            .shift_remove(name)
            .or_else(|| types.mixin.shift_remove(name));
        drop(types);
        if removed.is_none() {
            return Err(NoSuchNodeTypeException::thrown(format!(
                "NodeType not found: {name}"
            )));
        }
        Err(NotImplementedException::thrown(
            "TODO: remove from nodeTree and register with server (jackrabbit has not implemented this yet)",
        ))
    }

    fn unregister_node_types(&self, names: &[String]) -> Result<(), Thrown> {
        names
            .iter()
            .try_for_each(|name| self.unregister_node_type(name))
    }

    fn get_iterator(&self) -> Result<NamedIter<Arc<dyn NodeTypeInterface>>, Thrown> {
        self.get_all_node_types()
    }
}
