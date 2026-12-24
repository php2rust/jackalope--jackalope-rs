//! Upstream: jackalope/jackalope src/Jackalope/NodeType/NodeType.php

use std::any::Any;
use std::sync::{Arc, OnceLock, Weak};

use php2rs_compatibility_tools::value::{Thrown, Value};
use php2rs_phpcr_phpcr::node_type::{
    ConstraintViolationException, NoSuchNodeTypeException, NodeDefinitionInterface,
    NodeTypeDefinitionInterface, NodeTypeInterface, NodeTypeManagerInterface,
    PropertyDefinitionInterface,
};
use php2rs_phpcr_phpcr::{
    ExceptionClass, NamedIter, PropertyType, ValueFormatException, named_items,
};
use php2rs_phpcr_phpcr_utils::ValueConverter;

use crate::FactoryInterface;
use crate::node_type::node_type_definition::forward_definition;
use crate::node_type::{NodeTypeData, NodeTypeDefinition, NodeTypeManager};
use crate::support::{alive, is_exception, text};

type NodeTypes = Vec<Arc<dyn NodeTypeInterface>>;

/// A node type of the repository.
#[derive(Debug)]
pub struct NodeType {
    definition: NodeTypeDefinition,
    declared_supertypes: OnceLock<NodeTypes>,
    super_types: OnceLock<NodeTypes>,
}

forward_definition!(NodeType);

impl NodeType {
    /// Makes a node type from a definition.
    #[must_use]
    pub const fn new(definition: NodeTypeDefinition) -> Self {
        Self {
            definition,
            declared_supertypes: OnceLock::new(),
            super_types: OnceLock::new(),
        }
    }

    /// Makes a node type from the data of a transport.
    #[must_use]
    pub fn from_data(
        factory: &Arc<dyn FactoryInterface>,
        node_type_manager: Weak<NodeTypeManager>,
        data: NodeTypeData,
    ) -> Self {
        Self::new(NodeTypeDefinition::from_data(
            factory,
            node_type_manager,
            data,
        ))
    }

    fn name(&self) -> String {
        self.get_name().unwrap_or_default()
    }

    fn manager(&self) -> Result<Arc<NodeTypeManager>, Thrown> {
        alive(self.definition.node_type_manager())
    }

    /// Whether a property can have this value.
    ///
    /// With `throw`, the reason for `false` is an error. A list for a
    /// property with one value, and one value for a property with a list,
    /// are always an error.
    pub fn check_set_property(
        &self,
        property_name: &str,
        value: &Value,
        throw: bool,
    ) -> Result<bool, Thrown> {
        let converter = ValueConverter;
        let is_list = matches!(value, Value::Array(_));
        let r#type = match converter.determine_type(value, false) {
            Err(error) if ValueFormatException::is_class_of(&error) => {
                return refuse(throw, || {
                    let message = format!(
                        "Invalid value for property \"{property_name}\": {}",
                        error.message
                    );
                    Ok(ValueFormatException::thrown_from(
                        message,
                        error.code,
                        Some(error),
                    ))
                });
            }
            result => result?,
        };

        // Examine the definitions with this name first.
        let (wildcards, definitions): (Vec<_>, Vec<_>) = self
            .get_property_definitions()?
            .into_iter()
            .partition(|definition| definition.get_name().as_deref() == Some("*"));
        let explicit = definitions
            .iter()
            .find(|definition| definition.get_name().as_deref() == Some(property_name));
        if let Some(definition) = explicit {
            if !is_list && definition.is_multiple() {
                return Err(ConstraintViolationException::thrown(format!(
                    "The property definition is multivalued, but the value '{}' is not.",
                    text(value)?
                )));
            }
            if is_list && !definition.is_multiple() {
                return Err(ConstraintViolationException::thrown(format!(
                    "The value {} is multivalued, but the property definition for [{}]:{property_name} is not.",
                    value_as_string(value),
                    self.name()
                )));
            }
            if conversion_error(definition.as_ref(), value, r#type)?.is_none() {
                return Ok(true);
            }
            // A definition with this name must fit.
            return refuse(throw, || {
                let value = text(value)?;
                Ok(ConstraintViolationException::thrown(format!(
                    "The property '{property_name}' with value '{value}' can't be converted to an existing type."
                )))
            });
        }

        let wildcard = wildcards
            .iter()
            .find(|definition| definition.is_multiple() == is_list);
        if let Some(definition) = wildcard {
            let Some(error) = conversion_error(definition.as_ref(), value, r#type)? else {
                return Ok(true);
            };
            return refuse(throw, || {
                let message = format!("{property_name}: {}", error.message);
                Ok(ValueFormatException::thrown_from(
                    message,
                    error.code,
                    Some(error),
                ))
            });
        }

        refuse(throw, || {
            Ok(ConstraintViolationException::thrown(format!(
                "Node type definition {} does not allow to set the property with name '{property_name}' and value '{}'",
                self.name(),
                value_as_string(value)
            )))
        })
    }

    /// Whether a child node with this name and type can be added.
    ///
    /// With `throw`, the reason for `false` is an error.
    pub fn check_add_child_node(
        &self,
        child_node_name: &str,
        node_type_name: Option<&str>,
        throw: bool,
    ) -> Result<bool, Thrown> {
        let child_definitions = self.get_child_node_definitions()?;
        let type_text = node_type_name.unwrap_or_default();
        let mut node_type = None;
        if let Some(name) = node_type_name.filter(|name| !name.is_empty()) {
            // The last branch also wraps the errors of this closure.
            let found = self.manager()?.get_node_type(name).and_then(|found| {
                if found.is_mixin() {
                    return Err(ConstraintViolationException::thrown(format!(
                        "Can't add the child node '{child_node_name}' for node type '{type_text}' because the node type is mixin."
                    )));
                }
                if found.is_abstract() {
                    // The quotation mark is missing upstream.
                    return Err(ConstraintViolationException::thrown(format!(
                        "Can't add the child node '{child_node_name} for node type '{type_text}' because the node type is abstract."
                    )));
                }
                Ok(found)
            });
            match found {
                Ok(found) => node_type = Some(found),
                Err(error) if NoSuchNodeTypeException::is_class_of(&error) => {
                    return refuse(throw, || Ok(error));
                }
                Err(error) if is_exception(&error) => {
                    return refuse(throw, || {
                        let message = format!(
                            "Can't add the child node '{child_node_name}' for node type '{type_text}' because of an Exception: {}",
                            error.message
                        );
                        Ok(ConstraintViolationException::thrown_from(
                            message,
                            error.code,
                            Some(error),
                        ))
                    });
                }
                Err(error) => return Err(error),
            }
        }

        for child in child_definitions {
            let name = child.get_name();
            if name.as_deref() != Some("*") && name.as_deref() != Some(child_node_name) {
                continue;
            }
            match &node_type {
                None if child.get_default_primary_type_name().is_some() => return Ok(true),
                None => {}
                Some(node_type) => {
                    for required in child.get_required_primary_type_names().unwrap_or_default() {
                        if node_type.is_node_type(&required)? {
                            return Ok(true);
                        }
                    }
                }
            }
        }
        refuse(throw, || {
            Ok(ConstraintViolationException::thrown(format!(
                "Can't add the child node '{child_node_name}' for node type '{type_text}' because there is no definition for a child with that name."
            )))
        })
    }

    /// Whether the child node can be removed.
    ///
    /// With `throw`, the reason for `false` is an error.
    pub fn check_remove_node(&self, node_name: &str, throw: bool) -> Result<bool, Thrown> {
        for child in self.get_child_node_definitions()? {
            if child.get_name().as_deref() == Some(node_name)
                && (child.is_mandatory() || child.is_protected())
            {
                return refuse(throw, || {
                    Ok(ConstraintViolationException::thrown(format!(
                        "Can't remove the {} childnode: {node_name}",
                        reason(child.is_mandatory())
                    )))
                });
            }
        }
        Ok(true)
    }

    /// Whether the property can be removed.
    ///
    /// With `throw`, the reason for `false` is an error.
    pub fn check_remove_property(&self, property_name: &str, throw: bool) -> Result<bool, Thrown> {
        for property in self.get_property_definitions()? {
            if property.get_name().as_deref() == Some(property_name)
                && (property.is_mandatory() || property.is_protected())
            {
                return refuse(throw, || {
                    Ok(ConstraintViolationException::thrown(format!(
                        "Can't remove the {} property: {property_name}",
                        reason(property.is_mandatory())
                    )))
                });
            }
        }
        Ok(true)
    }
}

const fn reason(is_mandatory: bool) -> &'static str {
    if is_mandatory {
        "mandatory"
    } else {
        "protected"
    }
}

/// The answer `false`, or its reason as an error.
fn refuse(throw: bool, error: impl FnOnce() -> Result<Thrown, Thrown>) -> Result<bool, Thrown> {
    if throw { Err(error()?) } else { Ok(false) }
}

/// Why the value cannot have the type of the definition, `None` when it
/// can.
fn conversion_error(
    definition: &dyn PropertyDefinitionInterface,
    value: &Value,
    r#type: i64,
) -> Result<Option<Thrown>, Thrown> {
    let required = definition.get_required_type();
    if required == PropertyType::UNDEFINED || required == r#type {
        return Ok(None);
    }
    match ValueConverter.convert_type(value, required, r#type) {
        Ok(_) => Ok(None),
        Err(error) if ValueFormatException::is_class_of(&error) => Ok(Some(error)),
        Err(error) => Err(error),
    }
}

fn value_as_string(value: &Value) -> String {
    match value {
        Value::Object(_) => value.debug_type(),
        Value::Array(array) => format!("array of length {}", array.len()),
        Value::Null | Value::Resource(_) => value.gettype().to_string(),
        scalar => scalar
            .to_php_string()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned(),
    }
}

impl NodeTypeInterface for NodeType {
    fn get_supertypes(&self) -> Result<NodeTypes, Thrown> {
        if let Some(types) = self.super_types.get() {
            return Ok(types.clone());
        }
        let mut types = Vec::new();
        for super_type in self.get_declared_supertypes()? {
            let inherited = super_type.get_supertypes()?;
            types.push(super_type);
            types.extend(inherited);
        }
        Ok(self.super_types.get_or_init(|| types).clone())
    }

    fn get_supertype_names(&self) -> Result<Vec<String>, Thrown> {
        let types = self.get_supertypes()?;
        Ok(types
            .iter()
            .map(|node_type| node_type.get_name().unwrap_or_default())
            .collect())
    }

    fn get_declared_supertypes(&self) -> Result<NodeTypes, Thrown> {
        if let Some(types) = self.declared_supertypes.get() {
            return Ok(types.clone());
        }
        let manager = self.manager()?;
        let types = self
            .get_declared_supertype_names()
            .iter()
            .map(|name| manager.get_node_type(name))
            .collect::<Result<NodeTypes, _>>()?;
        Ok(self.declared_supertypes.get_or_init(|| types).clone())
    }

    fn get_subtypes(&self) -> Result<NamedIter<Arc<dyn NodeTypeInterface>>, Thrown> {
        self.manager()?.get_subtypes(&self.name()).map(named_items)
    }

    fn get_declared_subtypes(&self) -> Result<NamedIter<Arc<dyn NodeTypeInterface>>, Thrown> {
        self.manager()?
            .get_declared_subtypes(&self.name())
            .map(named_items)
    }

    fn is_node_type(&self, node_type_name: &str) -> Result<bool, Thrown> {
        Ok(self.get_name().as_deref() == Some(node_type_name)
            || self
                .get_supertype_names()?
                .iter()
                .any(|name| name == node_type_name))
    }

    fn get_property_definitions(
        &self,
    ) -> Result<Vec<Arc<dyn PropertyDefinitionInterface>>, Thrown> {
        let mut definitions = self.get_declared_property_definitions().unwrap_or_default();
        for node_type in self.get_supertypes()? {
            definitions.extend(
                node_type
                    .get_declared_property_definitions()
                    .unwrap_or_default(),
            );
        }
        Ok(definitions)
    }

    fn get_child_node_definitions(&self) -> Result<Vec<Arc<dyn NodeDefinitionInterface>>, Thrown> {
        let mut definitions = self
            .get_declared_child_node_definitions()
            .unwrap_or_default();
        for node_type in self.get_supertypes()? {
            definitions.extend(
                node_type
                    .get_declared_child_node_definitions()
                    .unwrap_or_default(),
            );
        }
        Ok(definitions)
    }

    fn can_set_property(&self, property_name: &str, value: &Value) -> Result<bool, Thrown> {
        self.check_set_property(property_name, value, false)
    }

    fn can_add_child_node(
        &self,
        child_node_name: &str,
        node_type_name: Option<&str>,
    ) -> Result<bool, Thrown> {
        self.check_add_child_node(child_node_name, node_type_name, false)
    }

    fn can_remove_node(&self, node_name: &str) -> Result<bool, Thrown> {
        self.check_remove_node(node_name, false)
    }

    fn can_remove_property(&self, property_name: &str) -> Result<bool, Thrown> {
        self.check_remove_property(property_name, false)
    }
}

/// `$nodeType->canSetProperty($name, $value, true)`.
///
/// A class that is not [`NodeType`] has no parameter for the errors, so its
/// answer is not used, as upstream does not use the answer.
pub fn assert_can_set_property(
    node_type: &dyn NodeTypeInterface,
    property_name: &str,
    value: &Value,
) -> Result<(), Thrown> {
    own(node_type).map_or_else(
        || node_type.can_set_property(property_name, value).map(drop),
        |node_type| {
            node_type
                .check_set_property(property_name, value, true)
                .map(drop)
        },
    )
}

/// `$nodeType->canAddChildNode($name, $type, true)`.
pub fn assert_can_add_child_node(
    node_type: &dyn NodeTypeInterface,
    child_node_name: &str,
    node_type_name: Option<&str>,
) -> Result<(), Thrown> {
    own(node_type).map_or_else(
        || {
            node_type
                .can_add_child_node(child_node_name, node_type_name)
                .map(drop)
        },
        |node_type| {
            node_type
                .check_add_child_node(child_node_name, node_type_name, true)
                .map(drop)
        },
    )
}

/// `$nodeType->canRemoveNode($name, true)`.
pub fn assert_can_remove_node(
    node_type: &dyn NodeTypeInterface,
    node_name: &str,
) -> Result<(), Thrown> {
    own(node_type).map_or_else(
        || node_type.can_remove_node(node_name).map(drop),
        |node_type| node_type.check_remove_node(node_name, true).map(drop),
    )
}

/// `$nodeType->canRemoveProperty($name, true)`.
pub fn assert_can_remove_property(
    node_type: &dyn NodeTypeInterface,
    property_name: &str,
) -> Result<(), Thrown> {
    own(node_type).map_or_else(
        || node_type.can_remove_property(property_name).map(drop),
        |node_type| {
            node_type
                .check_remove_property(property_name, true)
                .map(drop)
        },
    )
}

fn own(node_type: &dyn NodeTypeInterface) -> Option<&NodeType> {
    let node_type: &dyn Any = node_type;
    node_type.downcast_ref()
}
