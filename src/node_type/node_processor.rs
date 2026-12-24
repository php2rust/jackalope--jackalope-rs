//! Upstream: jackalope/jackalope src/Jackalope/NodeType/NodeProcessor.php

use std::sync::{Arc, LazyLock};

use php2rs_compatibility_tools::regex::Pcre;
use php2rs_compatibility_tools::value::datetime::{
    DateTime, DateTimeImmutable, date_default_timezone_get,
};
use php2rs_compatibility_tools::value::json::{self, JsonFlags};
use php2rs_compatibility_tools::value::{Key, Thrown, Value};
use php2rs_phpcr_phpcr::node_type::{
    NodeDefinitionInterface, NodeTypeInterface, PropertyDefinitionInterface,
};
use php2rs_phpcr_phpcr::{
    ExceptionClass, NamespaceException, NodeInterface, PropertyInterface, PropertyType,
    RepositoryException, ValueFormatException,
};
use php2rs_phpcr_phpcr_utils::{PathHelper, UUIDHelper};

use crate::support::{text, values};
use crate::transport::AddNodeOperation;

static URI: LazyLock<Option<Pcre>> =
    LazyLock::new(|| Pcre::new(NodeProcessor::VALIDATE_URI_RFC3986.trim_start().as_bytes()).ok());

/// Examines a node before it is saved, and adds what its node types make
/// automatically.
///
/// A transport can use it when its backend does not do this.
#[derive(Debug, Clone)]
pub struct NodeProcessor {
    user_id: Option<String>,
    auto_last_modified: bool,
    /// The URIs of the namespaces by prefix.
    namespaces: Vec<(String, String)>,
}

impl NodeProcessor {
    /// The regular expression for a URI. It is the one of Symfony, with
    /// more characters.
    pub const VALIDATE_URI_RFC3986: &str = r"
/^
([a-z][a-z0-9\*\-\.]*):\/\/
(?:
  (?:(?:[\w\.\-\+!$&'\(\)*\+,;=]|%[0-9a-f]{2})+:)*
  (?:[\w\.\-\+%!$&'\(\)*\+,;=]|%[0-9a-f]{2})+@
)?
(?:
  (?:[a-z0-9\-\.]|%[0-9a-f]{2})+
  |(?:\[(?:[0-9a-f]{0,4}:)*(?:[0-9a-f]{0,4})\])
)
(?::[0-9]+)?
(?:[\/|\?]
  (?:[\w#!:\.\?\+=&@!$'~*,;\/\(\)\[\]\-]|%[0-9a-f]{2})
*)?
$/xi";

    /// The regular expression for characters that XML does not permit.
    pub const VALIDATE_STRING: &str =
        r"/[^\x{9}\x{a}\x{d}\x{20}-\x{D7FF}\x{E000}-\x{FFFD}\x{10000}-\x{10FFFF}]+/u";

    /// Makes the processor.
    #[must_use]
    pub const fn new(
        user_id: Option<String>,
        namespaces: Vec<(String, String)>,
        auto_last_modified: bool,
    ) -> Self {
        Self {
            user_id,
            auto_last_modified,
            namespaces,
        }
    }

    fn has_namespace(&self, prefix: &str) -> bool {
        self.namespaces.iter().any(|(own, _)| own == prefix)
    }

    /// Examines a node, and gives the operations that add its automatic
    /// child nodes.
    ///
    /// # Errors
    ///
    /// `RepositoryException` when something mandatory is not there,
    /// `ValueFormatException` for a value that does not match its type, and
    /// `NamespaceException` for an unknown prefix in the name.
    pub fn process(
        &self,
        node: &Arc<dyn NodeInterface>,
    ) -> Result<Vec<Arc<AddNodeOperation>>, Thrown> {
        self.validate_namespace(&node.get_name()?)?;
        let mut node_types = vec![node.get_primary_node_type()?];
        node_types.extend(node.get_mixin_node_types()?);
        let mut operations = Vec::new();
        for node_type in &node_types {
            operations.extend(self.process_node_with_type(node.as_ref(), node_type.as_ref())?);
        }
        Ok(operations)
    }

    fn process_node_with_type(
        &self,
        node: &dyn NodeInterface,
        node_type: &dyn NodeTypeInterface,
    ) -> Result<Vec<Arc<AddNodeOperation>>, Thrown> {
        let mut operations = Vec::new();
        for definition in node_type
            .get_declared_child_node_definitions()
            .unwrap_or_default()
        {
            operations.extend(process_child_node(node, node_type, definition.as_ref())?);
        }
        for definition in node_type
            .get_declared_property_definitions()
            .unwrap_or_default()
        {
            self.process_property(node, node_type, definition.as_ref())?;
        }
        for super_type in node_type.get_declared_supertypes()? {
            // Upstream does not use the operations of the supertypes.
            self.process_node_with_type(node, super_type.as_ref())?;
        }
        for property in node.get_properties(None)? {
            self.assert_valid_property(property?.1.as_ref())?;
        }
        Ok(operations)
    }

    fn process_property(
        &self,
        node: &dyn NodeInterface,
        node_type: &dyn NodeTypeInterface,
        definition: &dyn PropertyDefinitionInterface,
    ) -> Result<(), Thrown> {
        let name = definition.get_name().unwrap_or_default();
        if name == "*" {
            return Ok(());
        }
        if node.has_property(&name)? {
            if definition.is_auto_created() {
                self.update_property(node, &name)?;
            }
            return Ok(());
        }
        if !definition.is_auto_created() {
            if definition.is_mandatory() {
                return Err(RepositoryException::thrown(format!(
                    "Property \"{name}\" is mandatory, but is not present while saving \"{}\" at \"{}\"",
                    node_type.get_name().unwrap_or_default(),
                    node.get_path()?
                )));
            }
            return Ok(());
        }
        let value = match name.as_str() {
            "jcr:uuid" => Value::string(UUIDHelper::generate_uuid()),
            "jcr:createdBy" | "jcr:lastModifiedBy" => match &self.user_id {
                None => return Ok(()),
                Some(user_id) => Value::string(user_id.as_str()),
            },
            "jcr:created" | "jcr:lastModified" => now(),
            // Upstream has the same text and no better value.
            "jcr:etag" => Value::string("TODO: generate from binary properties of this node"),
            _ => default_value(node, &name, definition)?,
        };
        node.set_property(&name, &value, Some(definition.get_required_type()))?;
        Ok(())
    }

    /// Changes the time and the user of the last change, when the user did
    /// not set them.
    fn update_property(&self, node: &dyn NodeInterface, name: &str) -> Result<(), Thrown> {
        let property = node.get_property(name)?;
        if !self.auto_last_modified || property.is_modified()? || property.is_new()? {
            return Ok(());
        }
        match (name, &self.user_id) {
            ("jcr:lastModified", _) => property.set_value(&now(), None),
            ("jcr:lastModifiedBy", Some(user_id)) => {
                property.set_value(&Value::string(user_id.as_str()), None)
            }
            // The user is not known.
            ("jcr:lastModifiedBy", None) => node.set_property(name, &Value::Null, None).map(drop),
            _ => Ok(()),
        }
    }

    fn assert_valid_property(&self, property: &dyn PropertyInterface) -> Result<(), Thrown> {
        match property.get_type()? {
            PropertyType::NAME => {
                for value in values(&property.get_value()?) {
                    if let Some((prefix, _)) = text(&value)?.split_once(':')
                        && !self.has_namespace(prefix)
                    {
                        return Err(ValueFormatException::thrown(format!(
                            "Invalid value for NAME property type at \"{}\", the namespace prefix \"{prefix}\" does not exist.\");",
                            property.get_path()?
                        )));
                    }
                }
            }
            PropertyType::PATH => {
                for value in values(&property.get_value()?) {
                    let value = text(&value)?;
                    // An absolute path that is not valid gives an error.
                    let result =
                        PathHelper::absolutize_path(&value, &property.get_path()?, false, true);
                    match result {
                        Err(error) if RepositoryException::is_class_of(&error) => {
                            return Err(ValueFormatException::thrown_from(
                                format!(
                                    "Value \"{value}\" for PATH property at \"{}\" is invalid",
                                    property.get_path()?
                                ),
                                0,
                                Some(error),
                            ));
                        }
                        result => result.map(drop)?,
                    }
                }
            }
            PropertyType::URI => {
                for value in values(&property.get_value()?) {
                    let value = text(&value)?;
                    let is_uri = URI
                        .as_ref()
                        .is_some_and(|uri| uri.is_match(value.as_bytes()).unwrap_or(false));
                    if !is_uri {
                        return Err(ValueFormatException::thrown(format!(
                            "Invalid value \"{value}\" for URI property at \"{}\". Value has to comply with RFC 3986.",
                            property.get_path()?
                        )));
                    }
                }
            }
            PropertyType::DECIMAL | PropertyType::STRING => {
                for value in values(&property.get_value()?) {
                    assert_valid_text(property, &value)?;
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn validate_namespace(&self, name: &str) -> Result<(), Thrown> {
        let Some((alias, _)) = name.split_once(':') else {
            return Ok(());
        };
        if self.has_namespace(alias) {
            return Ok(());
        }
        let aliases: Vec<&str> = self
            .namespaces
            .iter()
            .map(|(prefix, _)| prefix.as_str())
            .collect();
        Err(NamespaceException::thrown(format!(
            "Namespace alias '{alias}' is not known for name '{name}', known namespace aliases are: '{}'",
            aliases.join("', '")
        )))
    }
}

/// `new \DateTime()`
fn now() -> Value {
    DateTime::object(DateTimeImmutable::now(date_default_timezone_get()))
}

fn process_child_node(
    node: &dyn NodeInterface,
    node_type: &dyn NodeTypeInterface,
    definition: &dyn NodeDefinitionInterface,
) -> Result<Option<Arc<AddNodeOperation>>, Thrown> {
    let name = definition.get_name().unwrap_or_default();
    if node.has_node(&name)? || name == "*" {
        return Ok(None);
    }
    if !definition.is_auto_created() {
        if definition.is_mandatory() {
            return Err(RepositoryException::thrown(format!(
                "Child \"{name}\" is mandatory, but is not present while saving \"{}\" at path \"{}\"",
                node_type.get_name().unwrap_or_default(),
                node.get_path()?
            )));
        }
        return Ok(None);
    }
    let types = definition
        .get_required_primary_type_names()
        .unwrap_or_default();
    let child = node.add_node(&name, types.first().map(String::as_str))?;
    let path = format!("{}/{name}", node.get_path()?);
    Ok(Some(Arc::new(AddNodeOperation::new(path, child))))
}

fn default_value(
    node: &dyn NodeInterface,
    name: &str,
    definition: &dyn PropertyDefinitionInterface,
) -> Result<Value, Thrown> {
    let default_values = definition.get_default_values();
    if definition.is_multiple() {
        return Ok(default_values.map_or(Value::Null, |values| {
            Value::Array(values.into_iter().enumerate().map(numbered).collect())
        }));
    }
    default_values
        .and_then(|values| values.into_iter().next())
        .filter(|value| !value.is_null())
        .map_or_else(
            || {
                Err(RepositoryException::thrown(format!(
                    "No default value for autocreated property \"{name}\" at \"{}\"",
                    node.get_path()?
                )))
            },
            Ok,
        )
}

fn numbered((number, value): (usize, Value)) -> (Key, Value) {
    (Key::Int(i64::try_from(number).unwrap_or(i64::MAX)), value)
}

/// Whether XML permits the character.
const fn is_valid_character(character: char) -> bool {
    matches!(
        character,
        '\t' | '\n' | '\r' | '\u{20}'..='\u{D7FF}' | '\u{E000}'..='\u{FFFD}' | '\u{10000}'..='\u{10FFFF}'
    )
}

fn assert_valid_text(property: &dyn PropertyInterface, value: &Value) -> Result<(), Thrown> {
    let bytes = match value.to_php_string() {
        Some(text) => text.as_bytes().to_owned(),
        None => text(value)?.into_bytes(),
    };
    // PHP finds no match in a text that is not UTF-8, which is also an
    // error.
    if str::from_utf8(&bytes).is_ok_and(|text| text.chars().all(is_valid_character)) {
        return Ok(());
    }
    Err(ValueFormatException::thrown(format!(
        "Invalid character detected in value {} for STRING property at \"{}\".",
        json::encode_string(&bytes, JsonFlags::default()).unwrap_or_default(),
        property.get_path()?
    )))
}
