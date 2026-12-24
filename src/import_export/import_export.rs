//! Upstream: jackalope/jackalope src/Jackalope/ImportExport/ImportExport.php

use std::any::Any;
use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::sync::{Arc, LazyLock};

use indexmap::IndexMap;
use php2rs_compatibility_tools::value::stream::{Resource, fwrite};
use php2rs_compatibility_tools::value::{Key, Thrown, Value, base64, html};
use php2rs_phpcr_phpcr::import_uuid_behavior_interface::{
    IMPORT_UUID_COLLISION_REMOVE_EXISTING, IMPORT_UUID_COLLISION_REPLACE_EXISTING,
    IMPORT_UUID_COLLISION_THROW, IMPORT_UUID_CREATE_NEW,
};
use php2rs_phpcr_phpcr::namespace_registry_interface::{NAMESPACE_SV, PREFIX_JCR, PREFIX_NT};
use php2rs_phpcr_phpcr::node_type::ConstraintViolationException;
use php2rs_phpcr_phpcr::{
    ExceptionClass, InvalidSerializedDataException, ItemExistsException, ItemNotFoundException,
    NamespaceException, NamespaceRegistryInterface, NodeInterface, PropertyInterface, PropertyType,
    RepositoryException,
};
use php2rs_phpcr_phpcr_utils::NodeHelper;

use crate::Node;
use crate::import_export::{FilteredXmlReader, XmlNodeType};
use crate::support::{text, values};

/// The start of each file.
const DECLARATION: &[u8] = b"<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n";

/// The characters that a name in XML cannot have, with their escape texts.
const ESCAPING: [(&str, &str); 5] = [
    (" ", "_x0020_"),
    ("<", "_x003c_"),
    (">", "_x003e_"),
    ("\"", "_x0022_"),
    ("'", "_x0027_"),
];

/// The escape text of an underscore, without its last character.
const UNDERSCORE: &str = "_x005f";

/// The entities of `htmlentities()`, recorded from PHP 8.4.27.
static ENTITIES: LazyLock<HashMap<&str, &str>> = LazyLock::new(|| {
    include_str!("entities.tsv")
        .lines()
        .filter_map(|line| line.split_once('\t'))
        .collect()
});

/// The properties of a new node: the value and the type.
type Properties = IndexMap<String, (Value, Option<i64>)>;

/// The prefixes in the repository by the prefixes in the document.
type NamespaceMap = IndexMap<String, String>;

/// Reads nodes from XML and writes them as XML.
///
/// JCR 2.0 has the "system view", with one element for each property, and
/// the "document view", with one attribute for each property.
#[derive(Debug, Clone, Copy)]
pub struct ImportExport;

impl ImportExport {
    /// Writes a node in the system view.
    ///
    /// # Errors
    ///
    /// The errors of the node and of the stream.
    #[expect(
        clippy::fn_params_excessive_bools,
        reason = "the parameters of upstream"
    )]
    pub fn export_system_view(
        node: &Arc<dyn NodeInterface>,
        ns: &dyn NamespaceRegistryInterface,
        stream: &Resource,
        skip_binary: bool,
        no_recurse: bool,
    ) -> Result<(), Thrown> {
        fwrite(stream, DECLARATION)?;
        Export {
            stream,
            skip_binary,
            no_recurse,
        }
        .system_view(node.as_ref(), Some(ns))
    }

    /// Writes a node in the document view.
    ///
    /// # Errors
    ///
    /// The errors of the node and of the stream.
    #[expect(
        clippy::fn_params_excessive_bools,
        reason = "the parameters of upstream"
    )]
    pub fn export_document_view(
        node: &Arc<dyn NodeInterface>,
        ns: &dyn NamespaceRegistryInterface,
        stream: &Resource,
        skip_binary: bool,
        no_recurse: bool,
    ) -> Result<(), Thrown> {
        fwrite(stream, DECLARATION)?;
        Export {
            stream,
            skip_binary,
            no_recurse,
        }
        .document_view(node.as_ref(), Some(ns))
    }

    /// Reads a file with one of the two views, and adds its nodes below a
    /// node.
    ///
    /// `uuid_behavior` is a number from
    /// [`import_uuid_behavior_interface`](php2rs_phpcr_phpcr::import_uuid_behavior_interface).
    ///
    /// # Errors
    ///
    /// `RuntimeException` when there is no such file, and
    /// `InvalidSerializedDataException` when it is not one of the views.
    pub fn import_xml(
        parent_node: &Arc<dyn NodeInterface>,
        ns: &dyn NamespaceRegistryInterface,
        uri: &str,
        uuid_behavior: i64,
    ) -> Result<(), Thrown> {
        let path = Path::new(uri.strip_prefix("file://").unwrap_or(uri));
        if !path.exists() {
            return Err(Thrown::new(
                "RuntimeException",
                format!("File {uri} does not exist or is not readable"),
                0,
            ));
        }
        let source = fs::read(path)
            .map_err(|_| Thrown::new("Error", "Data must be loaded before reading", 0))?;
        let mut xml = FilteredXmlReader::new(&source)?;
        xml.read();
        let mut import = Import {
            ns,
            xml,
            uuid_behavior,
        };
        let namespace_map = NamespaceMap::new();
        if import.xml.local_name() == "node" && import.xml.namespace_uri() == NAMESPACE_SV {
            import.system_view(parent_node, namespace_map)
        } else {
            import.document_view(parent_node, namespace_map)
        }
    }

    /// Makes a name of JCR a correct name in XML.
    #[must_use]
    pub fn escape_xml_name(name: &str) -> String {
        let mut escaped = String::with_capacity(name.len());
        let mut rest = name;
        while let Some(start) = rest.find("_x") {
            let digits = rest.as_bytes().get(start + 2..start + 6);
            let (before, after) = rest.split_at(start);
            escaped.push_str(before);
            if digits.is_some_and(|digits| digits.iter().all(u8::is_ascii_hexdigit)) {
                escaped.push_str(UNDERSCORE);
            }
            escaped.push_str("_x");
            rest = &after[2..];
        }
        escaped.push_str(rest);
        for (raw, escape) in ESCAPING {
            escaped = escaped.replace(raw, escape);
        }
        escaped
    }

    /// Makes a name of JCR from a name in XML.
    ///
    /// Upstream also has the prefixes of the namespaces as an argument, but
    /// does not use the name that it makes with them.
    #[must_use]
    pub fn unescape_xml_name(name: &str) -> String {
        let mut name = name.to_owned();
        for (raw, escape) in ESCAPING {
            name = unescape(&name, raw, escape);
        }
        // The rest of the escape texts are for an underscore.
        let mut unescaped = String::with_capacity(name.len());
        let mut rest = name.as_str();
        while let Some(start) = rest.find("_x005f_x") {
            let (before, after) = rest.split_at(start);
            unescaped.push_str(before);
            let is_escape = after
                .as_bytes()
                .get(8)
                .is_some_and(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'z' | b'A'..=b'F'));
            if is_escape {
                unescaped.push_str("_x");
                unescaped.push_str(&after[8..9]);
                rest = &after[9..];
            } else {
                unescaped.push('_');
                rest = &after[1..];
            }
        }
        unescaped.push_str(rest);
        unescaped
    }
}

/// Replaces an escape text, but not after the escape text of an underscore.
fn unescape(name: &str, raw: &str, escape: &str) -> String {
    let mut unescaped = String::with_capacity(name.len());
    let mut copied = 0;
    let mut from = 0;
    while let Some(found) = name[from..].find(escape) {
        let start = from + found;
        if name[..start].ends_with(UNDERSCORE) {
            from = start + 1;
            continue;
        }
        unescaped.push_str(&name[copied..start]);
        unescaped.push_str(raw);
        copied = start + escape.len();
        from = copied;
    }
    unescaped.push_str(&name[copied..]);
    unescaped
}

/// `filter_var($value, FILTER_VALIDATE_BOOLEAN)`
fn is_true(value: &str) -> bool {
    let value = value.trim_matches([' ', '\n', '\r', '\t', '\x0b', '\0']);
    ["1", "true", "on", "yes"]
        .iter()
        .any(|text| value.eq_ignore_ascii_case(text))
}

/// `htmlentities($text)`
fn html_entities(text: &str) -> String {
    let mut encoded = String::with_capacity(text.len());
    for character in text.chars() {
        let mut buffer = [0; 4];
        let character: &str = character.encode_utf8(&mut buffer);
        encoded.push_str(ENTITIES.get(character).copied().unwrap_or(character));
    }
    encoded
}

/// `htmlspecialchars($value)`
fn special_chars(value: &Value) -> Result<Vec<u8>, Thrown> {
    match value.to_php_string() {
        Some(text) => Ok(html::htmlspecialchars(text.as_bytes())),
        None => Ok(html::htmlspecialchars(text(value)?.as_bytes())),
    }
}

/// Whether the child is one of the system nodes at the top, which are not
/// exported.
fn is_system_node(child: &dyn NodeInterface) -> Result<bool, Thrown> {
    Ok(child.get_depth()? == 1 && NodeHelper::is_system_item(child)?)
}

#[expect(
    clippy::struct_excessive_bools,
    reason = "the options of the export of upstream"
)]
struct Export<'a> {
    stream: &'a Resource,
    skip_binary: bool,
    no_recurse: bool,
}

impl Export<'_> {
    fn write(&self, parts: &[&[u8]]) -> Result<(), Thrown> {
        fwrite(self.stream, &parts.concat()).map(drop)
    }

    fn namespace_declarations(&self, ns: &dyn NamespaceRegistryInterface) -> Result<(), Thrown> {
        for (prefix, uri) in ns.get_namespaces()? {
            if !matches!(prefix.as_str(), "" | "0") {
                self.write(&[format!(" xmlns:{prefix}=\"{uri}\"").as_bytes()])?;
            }
        }
        Ok(())
    }

    /// The text of a value in XML.
    fn value(r#type: i64, value: &[u8]) -> Vec<u8> {
        match r#type {
            PropertyType::BINARY => base64::encode(value).into_bytes(),
            PropertyType::BOOLEAN => is_true(&String::from_utf8_lossy(value))
                .to_string()
                .into_bytes(),
            _ => html::htmlspecialchars(value),
        }
    }

    /// Writes a node. The first node has the namespaces.
    fn system_view(
        &self,
        node: &dyn NodeInterface,
        ns: Option<&dyn NamespaceRegistryInterface>,
    ) -> Result<(), Thrown> {
        self.write(&[b"<sv:node"])?;
        if let Some(ns) = ns {
            self.namespace_declarations(ns)?;
        }
        let name = if node.get_depth()? == 0 {
            b"jcr:root".to_vec()
        } else {
            html::htmlspecialchars(node.get_name()?.as_bytes())
        };
        self.write(&[b" sv:name=\"", &name, b"\">"])?;
        // The order must be: the primary type, the mixin types, and the
        // identifier of a referenceable node.
        self.write(&[
            b"<sv:property sv:name=\"jcr:primaryType\" sv:type=\"Name\"><sv:value>",
            &special_chars(&node.get_property_value("jcr:primaryType", None)?)?,
            b"</sv:value></sv:property>",
        ])?;
        if node.has_property("jcr:mixinTypes")? {
            self.write(&[
                b"<sv:property sv:name=\"jcr:mixinTypes\" sv:type=\"Name\" sv:multiple=\"true\">",
            ])?;
            for mixin in values(&node.get_property_value("jcr:mixinTypes", None)?) {
                self.write(&[b"<sv:value>", &special_chars(&mixin)?, b"</sv:value>"])?;
            }
            self.write(&[b"</sv:property>"])?;
        }
        if node.is_node_type("mix:referenceable")? {
            self.write(&[
                b"<sv:property sv:name=\"jcr:uuid\" sv:type=\"String\"><sv:value>",
                node.get_identifier()?.as_bytes(),
                b"</sv:value></sv:property>",
            ])?;
        }
        for entry in node.get_properties(None)? {
            let (name, property) = entry?;
            if !matches!(
                name.as_str(),
                "jcr:primaryType" | "jcr:mixinTypes" | "jcr:uuid"
            ) {
                self.system_view_property(&name, property.as_ref())?;
            }
        }
        if !self.no_recurse {
            for child in node.get_iterator()? {
                let (_, child) = child?;
                if !is_system_node(child.as_ref())? {
                    self.system_view(child.as_ref(), None)?;
                }
            }
        }
        self.write(&[b"</sv:node>"])
    }

    fn system_view_property(
        &self,
        name: &str,
        property: &dyn PropertyInterface,
    ) -> Result<(), Thrown> {
        let r#type = property.get_type()?;
        if self.skip_binary && r#type == PropertyType::BINARY {
            return Ok(());
        }
        let multiple = if property.is_multiple()? {
            " sv:multiple=\"true\""
        } else {
            ""
        };
        self.write(&[format!(
            "<sv:property sv:name=\"{}\" sv:type=\"{}\"{multiple}>",
            html_entities(name),
            PropertyType::name_from_value(r#type)?,
        )
        .as_bytes()])?;
        for value in property.get_string()?.into_vec() {
            self.write(&[
                b"<sv:value>",
                &Self::value(r#type, value.as_bytes()),
                b"</sv:value>",
            ])?;
        }
        self.write(&[b"</sv:property>"])
    }

    /// Writes a node. The first node has the namespaces.
    fn document_view(
        &self,
        node: &dyn NodeInterface,
        ns: Option<&dyn NamespaceRegistryInterface>,
    ) -> Result<(), Thrown> {
        let node_name = ImportExport::escape_xml_name(&node.get_name()?);
        self.write(&[b"<", node_name.as_bytes()])?;
        if let Some(ns) = ns {
            self.namespace_declarations(ns)?;
        }
        for entry in node.get_properties(None)? {
            let (name, property) = entry?;
            let r#type = property.get_type()?;
            // Jackrabbit also leaves out the properties with many values. The
            // system view is the one for a complete export.
            if property.is_multiple()? || self.skip_binary && r#type == PropertyType::BINARY {
                continue;
            }
            let value = property
                .get_string()?
                .one()
                .map_or_default(|value| Self::value(r#type, value.as_bytes()));
            self.write(&[
                b" ",
                ImportExport::escape_xml_name(&name).as_bytes(),
                b"=\"",
                &value,
                b"\"",
            ])?;
        }
        if self.no_recurse || !node.has_nodes()? {
            return self.write(&[b"/>"]);
        }
        self.write(&[b">"])?;
        for child in node.get_iterator()? {
            let (_, child) = child?;
            if !is_system_node(child.as_ref())? {
                self.document_view(child.as_ref(), None)?;
            }
        }
        self.write(&[b"</", node_name.as_bytes(), b">"])
    }
}

struct Import<'a> {
    ns: &'a dyn NamespaceRegistryInterface,
    xml: FilteredXmlReader,
    uuid_behavior: i64,
}

fn invalid_data(message: impl Into<String>) -> Thrown {
    InvalidSerializedDataException::thrown(message.into())
}

fn not_mapped(uri: &str, prefix: &str) -> Thrown {
    RepositoryException::thrown(format!(
        "Can not handle a document where the {{{uri}}} namespace is not mapped to {prefix}"
    ))
}

fn jcr_not_mapped() -> Thrown {
    not_mapped("http://www.jcp.org/jcr/1.0", PREFIX_JCR)
}

fn nt_not_mapped() -> Thrown {
    not_mapped("http://www.jcp.org/jcr/nt/1.0", PREFIX_NT)
}

/// Adds the default prefix when the document does not declare it. It gives
/// false when the document uses it for something else.
fn add_default_prefix(namespace_map: &mut NamespaceMap, prefix: &str) -> bool {
    let own = namespace_map
        .iter()
        .find(|(_, mapped)| *mapped == prefix)
        .map(|(own, _)| own == prefix);
    own.unwrap_or_else(|| {
        namespace_map.insert(prefix.to_owned(), prefix.to_owned());
        true
    })
}

impl Import<'_> {
    /// The prefix in the repository for the namespace declaration at the
    /// present place. An unknown namespace is registered.
    fn repository_prefix(&self) -> Result<String, Thrown> {
        match self.ns.get_prefix(self.xml.value()) {
            Err(error) if NamespaceException::is_class_of(&error) => {
                let prefix = self.xml.local_name().to_owned();
                self.ns.register_namespace(&prefix, self.xml.value())?;
                Ok(prefix)
            }
            prefix => prefix,
        }
    }

    /// The present place for the text of an error.
    fn found(&self) -> String {
        format!(
            "{{{}}}{}=\"{}",
            self.xml.namespace_uri(),
            self.xml.local_name(),
            self.xml.value()
        )
    }

    fn system_view(
        &mut self,
        parent_node: &Arc<dyn NodeInterface>,
        mut namespace_map: NamespaceMap,
    ) -> Result<(), Thrown> {
        let mut node_name = None;
        while self.xml.move_to_next_attribute() {
            if self.xml.prefix() == "xmlns" {
                let prefix = self.repository_prefix()?;
                let local_name = self.xml.local_name();
                if prefix == PREFIX_JCR && local_name != PREFIX_JCR {
                    return Err(jcr_not_mapped());
                }
                if prefix == PREFIX_NT && local_name != PREFIX_NT {
                    return Err(nt_not_mapped());
                }
                namespace_map.insert(local_name.to_owned(), prefix);
            } else if self.xml.namespace_uri() == NAMESPACE_SV && self.xml.local_name() == "name" {
                node_name = Some(self.xml.value().to_owned());
            }
        }
        let node_name = node_name
            .ok_or_else(|| invalid_data("there was no sv:name attribute in an element"))?;
        let node_type = self.primary_type()?;
        let properties = self.system_view_properties()?;
        let node = self.add_node(parent_node, &node_name, &node_type, properties)?;
        // The child nodes come after the properties.
        while self.xml.node_type() != XmlNodeType::EndElement && self.xml.local_name() == "node" {
            self.system_view(&node, namespace_map.clone())?;
        }
        if self.xml.node_type() != XmlNodeType::EndElement {
            return Err(invalid_data(format!(
                "Unexpected element \"{}\" type \"{}\" with content \"{}\" after {}",
                self.xml.local_name(),
                self.xml.node_type() as i64,
                self.xml.value(),
                node.get_path()?
            )));
        }
        self.xml.read(); // </node>
        Ok(())
    }

    /// The primary type, which must be the first property.
    fn primary_type(&mut self) -> Result<String, Thrown> {
        if !self.xml.read() {
            return Err(invalid_data("missing information to create node"));
        }
        if self.xml.local_name() != "property" || self.xml.namespace_uri() != NAMESPACE_SV {
            return Err(invalid_data(format!(
                "first child of node must be sv:property for jcr:primaryType. Found {}\"{}",
                self.found(),
                self.xml.node_type() as i64
            )));
        }
        if !self.xml.move_to_attribute_ns("name", NAMESPACE_SV) {
            return Err(invalid_data(
                "first child of node must have a sv:name property",
            ));
        }
        if self.xml.value() != "jcr:primaryType" {
            return Err(invalid_data(format!(
                "first child of node must be the sv:property node with a jcr:primaryType. Found {}",
                self.found()
            )));
        }
        self.xml.read(); // <value>
        self.xml.read(); // the text
        let node_type = self.xml.value().to_owned();
        self.xml.read(); // </value>
        self.xml.read(); // </property>
        self.xml.read();
        Ok(node_type)
    }

    /// The other properties, which come before the child nodes.
    fn system_view_properties(&mut self) -> Result<Properties, Thrown> {
        let mut properties = Properties::new();
        while self.xml.node_type() != XmlNodeType::EndElement && self.xml.local_name() == "property"
        {
            self.xml.move_to_attribute_ns("name", NAMESPACE_SV);
            let name = self.xml.value().to_owned();
            self.xml.move_to_attribute_ns("type", NAMESPACE_SV);
            let r#type = PropertyType::value_from_name(self.xml.value())?;
            let is_multiple = self.xml.move_to_attribute_ns("multiple", NAMESPACE_SV)
                && self.xml.value().eq_ignore_ascii_case("true");
            // This goes to the first value. For a property without values it
            // goes to the end tag, or, for `<sv:property/>`, to the next
            // element.
            self.xml.read();
            let mut values = self.system_view_values(r#type);
            let value = if !is_multiple && values.len() == 1 {
                values.pop().unwrap_or_default()
            } else {
                Value::Array(
                    (0..)
                        .zip(values)
                        .map(|(number, value)| (Key::Int(number), value))
                        .collect(),
                )
            };
            properties.insert(name, (value, Some(r#type)));
            if self.xml.node_type() == XmlNodeType::EndElement
                && self.xml.local_name() == "property"
            {
                self.xml.read();
            }
        }
        Ok(properties)
    }

    fn system_view_values(&mut self, r#type: i64) -> Vec<Value> {
        let mut values = Vec::new();
        while self.xml.local_name() == "value" {
            if self.xml.is_empty_element() {
                values.push(Value::string(""));
            } else {
                self.xml.read();
                if self.xml.node_type() == XmlNodeType::EndElement {
                    values.push(Value::string(""));
                } else {
                    let text = self.xml.value();
                    values.push(match r#type {
                        PropertyType::BINARY => Value::string(base64::decode(text.as_bytes())),
                        PropertyType::BOOLEAN => Value::Bool(is_true(text)),
                        _ => Value::string(text),
                    });
                    self.xml.read();
                }
            }
            self.xml.read(); // </value>
        }
        values
    }

    fn document_view(
        &mut self,
        parent_node: &Arc<dyn NodeInterface>,
        mut namespace_map: NamespaceMap,
    ) -> Result<(), Thrown> {
        let node_name = ImportExport::unescape_xml_name(self.xml.name());
        let mut properties = Properties::new();
        let mut has_attributes = false;
        while self.xml.move_to_next_attribute() {
            has_attributes = true;
            if self.xml.prefix() == "xmlns" {
                let prefix = self.repository_prefix()?;
                namespace_map.insert(self.xml.local_name().to_owned(), prefix);
            } else {
                properties.insert(
                    ImportExport::unescape_xml_name(self.xml.name()),
                    (Value::string(self.xml.value()), None),
                );
            }
        }
        if !add_default_prefix(&mut namespace_map, PREFIX_JCR) {
            return Err(jcr_not_mapped());
        }
        if !add_default_prefix(&mut namespace_map, PREFIX_NT) {
            return Err(nt_not_mapped());
        }
        let node_type = match properties.shift_remove("jcr:primaryType") {
            Some((node_type, _)) => text(&node_type)?,
            None => "nt:unstructured".to_owned(),
        };
        let node = self.add_node(parent_node, &node_name, &node_type, properties)?;
        // There is no end for `<a/>`, so the depth tells which elements are
        // child nodes. An attribute has the depth of a child.
        let depth = self.xml.depth() + usize::from(!has_attributes);
        self.xml.read();
        while self.xml.node_type() == XmlNodeType::Element && self.xml.depth() == depth {
            self.document_view(&node, namespace_map.clone())?;
        }
        let is_end = self.xml.node_type() == XmlNodeType::EndElement;
        if !is_end && self.xml.depth() + 1 != depth {
            return Err(invalid_data(format!(
                "Unexpected element in stream: {}=\"{}\"",
                self.xml.name(),
                self.xml.value()
            )));
        }
        if is_end {
            self.xml.read();
        }
        Ok(())
    }

    /// Does what the behaviour says about a node that has the same
    /// identifier.
    fn resolve_collision(
        &self,
        collision: &mut Collision,
        node_name: &str,
        uuid: &Value,
    ) -> Result<(), Thrown> {
        let uuid = text(uuid)?;
        let session = collision.parent_node.get_session()?;
        let existing = session.get_node_by_identifier(&uuid)?;
        collision.existing = Some(Arc::clone(&existing));
        match self.uuid_behavior {
            IMPORT_UUID_CREATE_NEW => collision.creates_uuid = true,
            IMPORT_UUID_COLLISION_THROW => {
                return Err(ItemExistsException::thrown(format!(
                    "There already is a node with uuid {uuid} in this workspace."
                )));
            }
            IMPORT_UUID_COLLISION_REMOVE_EXISTING | IMPORT_UUID_COLLISION_REPLACE_EXISTING => {
                let replaces = self.uuid_behavior == IMPORT_UUID_COLLISION_REPLACE_EXISTING;
                if replaces && node_name == "jcr:root" && existing.get_depth()? == 0 {
                    return Ok(());
                }
                let path = existing.get_path()?;
                let new_path = format!("{}/{node_name}", collision.parent_node.get_path()?);
                if new_path.starts_with(&format!("{path}/")) {
                    return Err(ConstraintViolationException::thrown(format!(
                        "Trying to remove/replace parent of the path we are adding to. {} at {path}",
                        existing.get_identifier()?
                    )));
                }
                if replaces {
                    collision.parent_node = existing.get_parent()?;
                }
                existing.remove()?;
            }
            behavior => {
                return Err(RepositoryException::thrown(format!(
                    "Unexpected type {behavior}"
                )));
            }
        }
        Ok(())
    }

    fn add_node(
        &self,
        parent_node: &Arc<dyn NodeInterface>,
        node_name: &str,
        r#type: &str,
        mut properties: Properties,
    ) -> Result<Arc<dyn NodeInterface>, Thrown> {
        let mut collision = Collision {
            parent_node: Arc::clone(parent_node),
            existing: None,
            creates_uuid: false,
        };
        if let Some((uuid, _)) = properties.get("jcr:uuid") {
            match self.resolve_collision(&mut collision, node_name, uuid) {
                // There is no node with this identifier.
                Err(error) if ItemNotFoundException::is_class_of(&error) => {}
                result => result?,
            }
        }
        if collision.creates_uuid {
            properties.shift_remove("jcr:uuid");
        }
        // The new node is not the root node, also when it has its name.
        let r#type = if node_name == "jcr:root" && r#type == "rep:root" {
            "nt:unstructured"
        } else {
            r#type
        };
        let replaced_root = if node_name == "jcr:root"
            && self.uuid_behavior == IMPORT_UUID_COLLISION_REPLACE_EXISTING
            && let Some(existing) = collision.existing
            && existing.get_depth()? == 0
        {
            Some(existing)
        } else {
            None
        };
        let node = if let Some(root) = replaced_root {
            // JCR 2.0, 11.9: this changes the root node.
            NodeHelper::purge_workspace(collision.parent_node.get_session()?.as_ref())?;
            root
        } else {
            collision.parent_node.add_node(node_name, Some(r#type))?
        };
        for (name, (value, r#type)) in &properties {
            set_property(&node, name, value, *r#type)?;
        }
        if collision.creates_uuid && !node.is_node_type("mix:referenceable")? {
            node.add_mixin("mix:referenceable")?;
        }
        Ok(node)
    }
}

/// What is known about a node with the same identifier.
struct Collision {
    parent_node: Arc<dyn NodeInterface>,
    existing: Option<Arc<dyn NodeInterface>>,
    creates_uuid: bool,
}

fn set_property(
    node: &Arc<dyn NodeInterface>,
    name: &str,
    value: &Value,
    r#type: Option<i64>,
) -> Result<(), Thrown> {
    match name {
        // The node has its type since it was made. The user cannot set the
        // other two.
        "jcr:primaryType" | "jcr:created" | "jcr:createdBy" => {}
        "jcr:mixinTypes" => {
            for mixin in values(value) {
                node.add_mixin(&text(&mixin)?)?;
            }
        }
        // The root node stays, with its identifier.
        "jcr:uuid" if node.get_depth()? == 0 => {}
        "jcr:uuid" => {
            let any: &dyn Any = node.as_ref();
            if let Some(node) = any.downcast_ref::<Node>() {
                // Without validation, because the user cannot set it.
                node.set_property_validated(name, value, r#type.unwrap_or_default(), false)?;
            } else {
                node.set_property(name, value, r#type)?;
            }
        }
        _ => {
            node.set_property(name, value, r#type)?;
        }
    }
    Ok(())
}
