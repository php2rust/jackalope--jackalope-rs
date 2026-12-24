//! Upstream: jackalope/jackalope src/Jackalope/Property.php

use std::any::Any;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, Weak};

use php2rs_compatibility_tools::value::stream::{
    self, Resource, fopen, fread, fseek, fstat, ftell, is_resource, temp_stream,
};
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Thrown, Value};
use php2rs_phpcr_phpcr::node_type::{
    ConstraintViolationException, NodeTypeInterface, PropertyDefinitionInterface,
};
use php2rs_phpcr_phpcr::poison::IgnorePoison;
use php2rs_phpcr_phpcr::{
    ExceptionClass, InvalidItemStateException, Item as PhpcrItem, ItemInterface,
    ItemNotFoundException, ItemVisitorInterface, Iter, NodeInterface, OneOrMany, PropertyInterface,
    PropertyType, RepositoryException, SessionInterface, ValueFormatException, items, node_value,
};
use php2rs_phpcr_phpcr_utils::{PathHelper, UUIDHelper, ValueConverter};

use crate::item::{self, ItemCore, forward_item};
use crate::node::NodeClass;
use crate::repository::JACKALOPE_OPTION_STREAM_WRAPPER;
use crate::support::{alive, identical, is_exception, path, text, values};
use crate::{FactoryInterface, Item, Node, ObjectManager, Session, node_type};

/// A property of a node.
#[derive(Debug)]
pub struct Property {
    this: Weak<Self>,
    core: ItemCore,
    /// Whether a binary value is read when the user reads its stream.
    wrap_binary_streams: bool,
    /// The streams that the property opened.
    streams: Mutex<Vec<Resource>>,
    data: Mutex<PropertyData>,
    definition: OnceLock<Arc<dyn PropertyDefinitionInterface>>,
}

#[derive(Debug, Clone)]
struct PropertyData {
    value: Value,
    /// The length of a binary value: a number, or a list of numbers.
    length: Value,
    is_multiple: bool,
    r#type: i64,
}

impl Property {
    /// Makes a property.
    ///
    /// `data` is the type and the value. For a binary property of the
    /// backend the value is its length, or the list of the lengths. A `new`
    /// property can be made without data.
    pub fn new(
        factory: &Arc<dyn FactoryInterface>,
        data: Option<(i64, &Value)>,
        path: &str,
        session: &Arc<dyn SessionInterface>,
        object_manager: &Arc<ObjectManager>,
        new: bool,
    ) -> Result<Arc<Self>, Thrown> {
        let core = ItemCore::new(factory, path, session, object_manager, new)?;
        let wrap_binary_streams = session
            .get_repository()?
            .get_descriptor(JACKALOPE_OPTION_STREAM_WRAPPER)?
            .is_truthy();
        let property = Arc::new_cyclic(|this| Self {
            this: Weak::clone(this),
            core,
            wrap_binary_streams,
            streams: Mutex::default(),
            data: Mutex::new(PropertyData {
                value: Value::Null,
                length: Value::Null,
                is_multiple: false,
                r#type: PropertyType::UNDEFINED,
            }),
            definition: OnceLock::new(),
        });
        match data {
            Some((r#type, value)) if !matches!(value, Value::Null) => {
                property.store_value(value.clone(), r#type, true)?;
            }
            None if new => {}
            _ => {
                return Err(Thrown::new(
                    "InvalidArgumentException",
                    format!("Can't create property at {path} without any data"),
                    0,
                ));
            }
        }
        Ok(property)
    }

    fn data(&self) -> MutexGuard<'_, PropertyData> {
        self.data.lock().ignore_poison()
    }

    /// The type and the value after a check of the state.
    fn checked(&self) -> Result<PropertyData, Thrown> {
        self.check_state()?;
        Ok(self.data().clone())
    }

    /// The value in this type.
    fn converted(&self, r#type: i64) -> Result<Value, Thrown> {
        let data = self.checked()?;
        if data.r#type == r#type {
            return Ok(data.value);
        }
        ValueConverter.convert_type(&data.value, r#type, data.r#type)
    }

    /// The value for the transport that saves the property.
    ///
    /// A binary value is forgotten: from now on the property reads it from
    /// the backend.
    pub fn get_value_for_storage(&self) -> Result<Value, Thrown> {
        let data = self.checked()?;
        if data.r#type == PropertyType::BINARY {
            self.data().value = Value::Null;
        }
        Ok(data.value)
    }

    /// Sets the value without a check of the definition and without a change
    /// of the state.
    ///
    /// This is upstream's `_setValue()`, which only the package itself
    /// calls. `constructor` tells that the property is just made.
    pub(crate) fn store_value(
        &self,
        mut value: Value,
        r#type: i64,
        constructor: bool,
    ) -> Result<(), Thrown> {
        if matches!(value, Value::Null) {
            return self.remove();
        }
        // The type must exist.
        PropertyType::name_from_value(r#type)?;

        let is_new = item::is_new(self);
        let is_list = matches!(value, Value::Array(_));
        let mut data = self.data().clone();
        if constructor || is_new {
            data.is_multiple = is_list;
            self.data().is_multiple = is_list;
        }
        if is_list && !data.is_multiple {
            return Err(ValueFormatException::thrown(format!(
                "Can not set a single value property ({}) with an array of values",
                self.core.name()
            )));
        }
        let is_scalar = matches!(
            value,
            Value::Bool(_) | Value::Int(_) | Value::Float(_) | Value::String(_)
        );
        if data.is_multiple && is_scalar {
            return Err(ValueFormatException::thrown(format!(
                "Can not set a multivalue property ({}) with a scalar value",
                self.core.name()
            )));
        }
        if let Value::Array(list) = &mut value {
            let nulls: Vec<Key> = list
                .iter()
                .filter(|(_, value)| matches!(value, Value::Null))
                .map(|(key, _)| key.clone())
                .collect();
            for key in nulls {
                list.remove(&key);
            }
        }

        let mut r#type = r#type;
        if r#type == PropertyType::UNDEFINED {
            // An empty list does not change the type.
            let is_empty = matches!(&value, Value::Array(list) if list.is_empty());
            r#type = if data.is_multiple && is_empty && data.r#type != PropertyType::UNDEFINED {
                data.r#type
            } else {
                ValueConverter.determine_type(&value, false)?
            };
        }

        // A new binary value can have another type than its name tells, and
        // a property that becomes binary needs a conversion.
        if r#type != PropertyType::BINARY
            || constructor && is_new
            || !is_new && data.r#type != PropertyType::UNDEFINED && data.r#type != r#type
        {
            let source = if constructor {
                PropertyType::UNDEFINED
            } else {
                r#type
            };
            value = ValueConverter.convert_type(&value, r#type, source)?;
        }

        let length = if r#type == PropertyType::BINARY {
            if constructor && !is_new {
                // The backend gives only the size.
                let mut data = self.data();
                data.is_multiple |= is_list;
                data.r#type = PropertyType::BINARY;
                data.length = value;
                data.value = Value::Null;
                drop(data);
                return Ok(());
            }
            match &value {
                Value::Array(list) => Value::Array(PhpArray::list(
                    list.values().map(size).collect::<Result<Vec<_>, _>>()?,
                )),
                value => size(value)?,
            }
        } else {
            data.length
        };
        let mut data = self.data();
        data.length = length;
        data.r#type = r#type;
        data.value = value;
        drop(data);
        Ok(())
    }

    /// Sets the length of a binary value, and forgets the value itself.
    ///
    /// This is upstream's `_setLength()`, which only the package itself
    /// calls.
    pub(crate) fn store_length(&self, length: Value) {
        let mut data = self.data();
        data.length = length;
        data.value = Value::Null;
    }

    /// The nodes with these identifiers.
    fn referenced_nodes(&self, ids: &[Value], weak: bool) -> Result<Vec<Arc<Node>>, Thrown> {
        let ids = ids.iter().map(text).collect::<Result<Vec<_>, _>>()?;
        let nodes = self
            .core
            .object_manager()?
            .get_nodes_by_identifier(&ids, NodeClass::Node)?;
        let mut missing: Vec<&str> = Vec::new();
        let mut results = Vec::new();
        for id in &ids {
            match nodes.get(id) {
                Some(node) => results.push(Arc::clone(node)),
                None if missing.contains(&id.as_str()) => {}
                None => missing.push(id),
            }
        }
        if missing.is_empty() {
            return Ok(results);
        }
        let missing = missing.join("\", \"");
        Err(if weak {
            ItemNotFoundException::thrown(format!(
                "One or more weak reference targets have not been found: \"{missing}\"."
            ))
        } else {
            RepositoryException::thrown(format!(
                "Internal Error: Could not find one or more referenced nodes: \"{missing}\". If the referencing node is a frozen version, this can happen, otherwise it would be a bug."
            ))
        })
    }

    /// Opens the stream that reads the value from the backend.
    fn open_stream(&self, address: &str) -> Result<Resource, Thrown> {
        let url = format!("jackalope://{address}{}", self.core.path());
        let stream = fopen(url.as_bytes(), b"rwb+")
            .map_err(|unsupported| Thrown::new("Unsupported", unsupported.0, 0))?
            .ok_or_else(|| {
                Thrown::new(
                    "LogicException",
                    format!("Failed to open the stream {url}"),
                    0,
                )
            })?;
        self.streams.lock().ignore_poison().push(stream.clone());
        Ok(stream)
    }
}

/// The size of a stream, -1 for another value.
fn size(value: &Value) -> Result<Value, Thrown> {
    let Value::Resource(resource) = value else {
        return Ok(Value::Int(-1));
    };
    if !is_resource(value) {
        return Ok(Value::Int(-1));
    }
    let stat = fstat(resource)?;
    Ok(stat
        .and_then(|stat| stat.get(&Key::from("size")).cloned())
        .unwrap_or(Value::Null))
}

/// A copy of the rest of a stream. The stream itself keeps its position.
fn copy_stream(source: &Resource) -> Result<Resource, Thrown> {
    const CHUNK: i64 = 8192;
    let position = ftell(source)?.unwrap_or_default();
    let mut bytes = Vec::new();
    while let Some(chunk) = fread(source, CHUNK)? {
        if chunk.is_empty() {
            break;
        }
        bytes.extend_from_slice(chunk.as_bytes());
    }
    fseek(source, position, 0)?;
    Ok(temp_stream(&bytes))
}

/// One value, or a list of them, in a type of Rust.
fn typed<T>(value: &Value, read: impl Fn(&Value) -> Option<T>) -> Result<OneOrMany<T>, Thrown> {
    let read = |value: &Value| {
        read(value).ok_or_else(|| {
            Thrown::new(
                "TypeError",
                format!("Unexpected value of type {}", value.debug_type()),
                0,
            )
        })
    };
    match value {
        Value::Array(list) => list
            .values()
            .map(read)
            .collect::<Result<_, _>>()
            .map(OneOrMany::Many),
        value => read(value).map(OneOrMany::One),
    }
}

fn string(value: &Value) -> Option<PhpString> {
    match value {
        Value::String(text) => Some(text.clone()),
        _ => None,
    }
}

/// The results, or the only one for a property with one value.
fn results<T>(is_multiple: bool, mut results: Vec<T>) -> OneOrMany<T> {
    if !is_multiple && results.len() == 1 {
        OneOrMany::One(results.remove(0))
    } else {
        OneOrMany::Many(results)
    }
}

impl Drop for Property {
    fn drop(&mut self) {
        for stream in self.streams.lock().ignore_poison().drain(..) {
            // The user can have closed the stream.
            if stream.is_open() {
                let _ = stream::fclose(&stream);
            }
        }
    }
}

impl Item for Property {
    fn core(&self) -> &ItemCore {
        &self.core
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn to_item(&self) -> Result<PhpcrItem, Thrown> {
        Ok(PhpcrItem::Property(alive(&self.this)?))
    }

    /// The node reads its properties, so this asks the node.
    fn refresh(&self, keep_changes: bool, internal: bool) -> Result<(), Thrown> {
        if self.is_deleted() {
            if internal {
                return Ok(());
            }
            return Err(InvalidItemStateException::thrown(
                "This property is deleted",
            ));
        }
        let parent_path = self.core.parent_path().unwrap_or_default();
        // `get_parent()` would check the state, which is a loop without end.
        let refreshed = self
            .core
            .object_manager()?
            .get_node_by_path(&parent_path, NodeClass::Node)
            .and_then(|node| node.refresh(keep_changes, false));
        match refreshed {
            Err(error) if ItemNotFoundException::is_class_of(&error) => {
                self.set_deleted();
                Ok(())
            }
            result => result,
        }
    }

    /// The node has changes too.
    fn set_modified(&self) -> Result<(), Thrown> {
        item::set_modified(self);
        item::get_parent(self)?.set_modified()
    }
}

impl ItemInterface for Property {
    forward_item!();

    fn is_node(&self) -> bool {
        false
    }

    fn remove(&self) -> Result<(), Thrown> {
        self.check_state()?;
        let parent = item::get_parent(self)?;
        let node_type = parent.get_primary_node_type()?;
        node_type::assert_can_remove_property(node_type.as_ref(), &item::get_name(self)?)?;
        item::get_parent(self)?.unset_property(&self.core.name())?;
        item::remove(self)
    }

    fn class(&self) -> &'static str {
        "Jackalope\\Property"
    }
}

impl PropertyInterface for Property {
    fn set_value(&self, value: &Value, r#type: Option<i64>) -> Result<(), Thrown> {
        let data = self.checked()?;
        let mut r#type = r#type.unwrap_or(PropertyType::UNDEFINED);
        let is_same_value = identical(&data.value, value);
        // Another value needs no type to see that it is changed.
        if r#type == PropertyType::UNDEFINED && is_same_value {
            r#type = ValueConverter.determine_type(value, false)?;
        }
        if !is_same_value || data.r#type != r#type {
            let definition = self.get_definition()?;
            if definition.is_protected() {
                let violation = if definition.get_name().as_deref() == Some("jcr:mixinTypes") {
                    // It must have the same types as the node.
                    let own = values(&data.value)
                        .iter()
                        .map(text)
                        .collect::<Result<Vec<_>, _>>()?;
                    item::get_parent(self)?
                        .get_mixin_node_types()?
                        .iter()
                        .any(|mixin| !own.contains(&mixin.get_name().unwrap_or_default()))
                } else {
                    true
                };
                if violation {
                    let declaring = definition.get_declaring_node_type()?;
                    return Err(ConstraintViolationException::thrown(format!(
                        "Property '{}' of node type '{}' is protected and cannot be modified",
                        self.core.name(),
                        declaring
                            .and_then(|node_type| node_type.get_name())
                            .unwrap_or_default()
                    )));
                }
            }
            self.set_modified()?;
        }
        self.store_value(value.clone(), r#type, false)
    }

    fn add_value(&self, value: &Value) -> Result<(), Thrown> {
        let data = self.checked()?;
        if !data.is_multiple {
            return Err(ValueFormatException::thrown(
                "You can not add values to non-multiple properties",
            ));
        }
        let value = ValueConverter.convert_type(value, data.r#type, PropertyType::UNDEFINED)?;
        if let Value::Array(list) = &mut self.data().value {
            list.push(value).map_err(|_| {
                Thrown::new(
                    "Error",
                    "Cannot add element to the array as the next element is already occupied",
                    0,
                )
            })?;
        }
        self.set_modified()
    }

    fn get_value(&self) -> Result<Value, Thrown> {
        let data = self.checked()?;
        match data.r#type {
            PropertyType::REFERENCE | PropertyType::WEAKREFERENCE => {
                Ok(to_value(self.get_node()?.map(node_value)))
            }
            PropertyType::BINARY => Ok(to_value(self.get_binary()?.map(Value::Resource))),
            _ => Ok(data.value),
        }
    }

    fn get_string(&self) -> Result<OneOrMany<PhpString>, Thrown> {
        let data = self.checked()?;
        let is_empty = match &data.value {
            Value::Array(list) => list.is_empty(),
            value => !value.is_truthy(),
        };
        let value = if data.r#type == PropertyType::BINARY && is_empty {
            let streams = to_value(self.get_binary()?.map(Value::Resource));
            ValueConverter.convert_type(&streams, PropertyType::STRING, data.r#type)?
        } else {
            self.converted(PropertyType::STRING)?
        };
        typed(&value, string)
    }

    fn get_binary(&self) -> Result<OneOrMany<Resource>, Thrown> {
        let stream = |value: &Value| match value {
            Value::Resource(stream) => Some(stream.clone()),
            _ => None,
        };
        let mut data = self.checked()?;
        if data.r#type != PropertyType::BINARY {
            return typed(&self.converted(PropertyType::BINARY)?, stream);
        }
        if !self.wrap_binary_streams && matches!(data.value, Value::Null) {
            let fetched = self
                .core
                .object_manager()?
                .get_binary_stream(&self.core.path())?;
            data.value = to_value(fetched.map(Value::Resource));
            self.data().value = data.value.clone();
        }
        if !matches!(data.value, Value::Null) {
            // The property keeps its stream to save it, or to give it again.
            return match typed(&data.value, stream)? {
                OneOrMany::One(stream) => copy_stream(&stream).map(OneOrMany::One),
                OneOrMany::Many(streams) => streams
                    .iter()
                    .map(copy_stream)
                    .collect::<Result<_, _>>()
                    .map(OneOrMany::Many),
            };
        }
        let session = self.core.session()?;
        let session: &dyn Any = session.as_ref();
        let key = session.downcast_ref::<Session>().map_or_else(
            || {
                Err(Thrown::new(
                    "Error",
                    "Call to undefined method getRegistryKey(): the session is no Jackalope\\Session",
                    0,
                ))
            },
            |session| Ok(session.get_registry_key()),
        )?;
        if !data.is_multiple {
            return self.open_stream(key).map(OneOrMany::One);
        }
        // The token tells which streams one call to the backend gives.
        let token = UUIDHelper::generate_uuid().replace('-', "");
        // The number of the part starts with 1: a URL cannot have port 0.
        (1..=values(&data.length).len())
            .map(|part| self.open_stream(&format!("{token}@{key}:{part}")))
            .collect::<Result<_, _>>()
            .map(OneOrMany::Many)
    }

    fn get_long(&self) -> Result<OneOrMany<i64>, Thrown> {
        typed(&self.converted(PropertyType::LONG)?, |value| match value {
            Value::Int(number) => Some(*number),
            _ => None,
        })
    }

    fn get_double(&self) -> Result<OneOrMany<f64>, Thrown> {
        typed(
            &self.converted(PropertyType::DOUBLE)?,
            |value| match value {
                Value::Float(number) => Some(*number),
                _ => None,
            },
        )
    }

    fn get_decimal(&self) -> Result<OneOrMany<PhpString>, Thrown> {
        typed(&self.converted(PropertyType::DECIMAL)?, string)
    }

    fn get_date(&self) -> Result<OneOrMany<Value>, Thrown> {
        typed(&self.converted(PropertyType::DATE)?, |value| {
            Some(value.clone())
        })
    }

    fn get_boolean(&self) -> Result<OneOrMany<bool>, Thrown> {
        typed(
            &self.converted(PropertyType::BOOLEAN)?,
            |value| match value {
                Value::Bool(value) => Some(*value),
                _ => None,
            },
        )
    }

    fn get_node(&self) -> Result<OneOrMany<Arc<dyn NodeInterface>>, Thrown> {
        let data = self.checked()?;
        let values = values(&data.value);
        let nodes = match data.r#type {
            PropertyType::REFERENCE => self.referenced_nodes(&values, false)?,
            PropertyType::WEAKREFERENCE => self.referenced_nodes(&values, true)?,
            PropertyType::STRING | PropertyType::PATH | PropertyType::NAME => {
                let object_manager = self.core.object_manager()?;
                let parent_path = self.core.parent_path().unwrap_or_default();
                let mut nodes = Vec::new();
                for value in &values {
                    let value = text(value)?;
                    nodes.push(
                        if data.r#type == PropertyType::STRING && UUIDHelper::is_uuid(&value) {
                            object_manager.get_node_by_identifier(&value, NodeClass::Node)?
                        } else {
                            object_manager.get_node(&value, &parent_path, NodeClass::Node)?
                        },
                    );
                }
                nodes
            }
            _ => {
                return Err(ValueFormatException::thrown(
                    "Property is not a REFERENCE, WEAKREFERENCE or PATH (or convertible to PATH)",
                ));
            }
        };
        Ok(results(data.is_multiple, nodes).map(|node| node as _))
    }

    fn get_property(&self) -> Result<OneOrMany<Arc<dyn PropertyInterface>>, Thrown> {
        let data = self.checked()?;
        if !matches!(
            data.r#type,
            PropertyType::PATH | PropertyType::STRING | PropertyType::NAME
        ) {
            return Err(ValueFormatException::thrown(
                "Property is not a PATH (or convertible to PATH)",
            ));
        }
        let object_manager = self.core.object_manager()?;
        let parent_path = self.core.parent_path().unwrap_or_default();
        let mut properties = Vec::new();
        for value in values(&data.value) {
            let target = PathHelper::absolutize_path(&text(&value)?, &parent_path, false, true);
            properties.push(object_manager.get_property_by_path(&path(target)?)?);
        }
        Ok(results(data.is_multiple, properties).map(|property| property as _))
    }

    fn get_length(&self) -> Result<OneOrMany<i64>, Thrown> {
        let data = self.checked()?;
        if data.r#type == PropertyType::BINARY {
            return typed(&data.length, |value| match value {
                Value::Int(length) => Some(*length),
                _ => None,
            });
        }
        let mut lengths = Vec::new();
        for value in values(&data.value) {
            let converted = ValueConverter
                .convert_type(&value, PropertyType::STRING, data.r#type)
                .and_then(|value| text(&value));
            lengths.push(match converted {
                Ok(text) => i64::try_from(text.len()).unwrap_or(i64::MAX),
                Err(error) if is_exception(&error) => -1,
                Err(error) => return Err(error),
            });
        }
        Ok(results(data.is_multiple, lengths))
    }

    fn get_definition(&self) -> Result<Arc<dyn PropertyDefinitionInterface>, Thrown> {
        self.check_state()?;
        if let Some(definition) = self.definition.get() {
            return Ok(Arc::clone(definition));
        }
        let definition =
            item::find_item_definition(self, NodeTypeInterface::get_property_definitions)?;
        Ok(Arc::clone(self.definition.get_or_init(|| definition)))
    }

    fn get_type(&self) -> Result<i64, Thrown> {
        Ok(self.checked()?.r#type)
    }

    fn is_multiple(&self) -> Result<bool, Thrown> {
        Ok(self.checked()?.is_multiple)
    }

    fn get_iterator(&self) -> Result<Iter<Value>, Thrown> {
        Ok(items(values(&self.get_value()?)))
    }
}

/// One value, or the list of the values.
pub fn to_value(values: OneOrMany<Value>) -> Value {
    match values {
        OneOrMany::One(value) => value,
        OneOrMany::Many(values) => Value::Array(PhpArray::list(values)),
    }
}
