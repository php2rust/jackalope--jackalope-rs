//! Upstream: jackalope/jackalope src/Jackalope/ImportExport/FilteredXMLReader.php

use std::vec;

use php2rs_compatibility_tools::dom::{
    Document, LoadError, LoadOptions, NodeId, NodeType, load_xml,
};
use php2rs_compatibility_tools::value::Thrown;
use quick_xml::events::{BytesStart, Event};

/// The namespace of the attributes that declare a namespace.
const XMLNS: &str = "http://www.w3.org/2000/xmlns/";

/// The place of a [`FilteredXmlReader`], with the numbers of the constants of
/// PHP's `XMLReader`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum XmlNodeType {
    /// Before the first and after the last part.
    #[default]
    None = 0,
    /// The start of an element.
    Element = 1,
    /// An attribute.
    Attribute = 2,
    /// Text.
    Text = 3,
    /// A CDATA section.
    CData = 4,
    /// A reference to an entity.
    EntityReference = 5,
    /// A processing instruction.
    ProcessingInstruction = 7,
    /// A comment.
    Comment = 8,
    /// The document type.
    DocumentType = 10,
    /// Text of spaces and line ends only.
    SignificantWhitespace = 14,
    /// The end of an element.
    EndElement = 15,
}

/// One part of the document.
#[derive(Debug, Clone, Default)]
struct Part {
    node_type: XmlNodeType,
    name: String,
    local_name: String,
    prefix: String,
    namespace_uri: String,
    value: String,
    depth: usize,
    is_empty_element: bool,
    attributes: Vec<Self>,
}

/// Reads an XML document from its start to its end, without the comments and
/// the space between the elements.
///
/// PHP reads the file in steps, and this reads all of it at the start. A
/// document with an error in its syntax has no parts.
#[derive(Debug, Default)]
pub struct FilteredXmlReader {
    /// The parts, with one without data at the start and one at the end.
    parts: Vec<Part>,
    position: usize,
    attribute: Option<usize>,
    none: Part,
}

/// What the document tree does not tell about an element.
struct Tag {
    /// The prefixes of the namespaces that it declares.
    prefixes: Vec<Option<String>>,
    is_empty: bool,
}

impl Tag {
    fn new(element: &BytesStart<'_>, is_empty: bool) -> Self {
        let prefixes = element
            .attributes()
            .with_checks(false)
            .flatten()
            .filter_map(|attribute| {
                let name = attribute.key.into_inner();
                if name == "xmlns" {
                    return Some(None);
                }
                name.strip_prefix("xmlns:")
                    .map(|prefix| Some(prefix.to_owned()))
            })
            .collect();
        Self { prefixes, is_empty }
    }
}

fn unsupported(message: String) -> Thrown {
    Thrown::new("Unsupported", message, 0)
}

/// The tags of all elements in document order.
fn tags(source: &[u8]) -> Result<Vec<Tag>, Thrown> {
    let mut reader = quick_xml::Reader::from_reader(source);
    let mut tags = Vec::new();
    loop {
        match reader.read_event() {
            Ok(Event::Start(element)) => tags.push(Tag::new(&element, false)),
            Ok(Event::Empty(element)) => tags.push(Tag::new(&element, true)),
            Ok(Event::Eof) => return Ok(tags),
            Ok(_) => {}
            Err(error) => return Err(unsupported(error.to_string())),
        }
    }
}

/// Makes the parts from the tree of the document.
struct Builder<'a> {
    document: &'a Document,
    tags: vec::IntoIter<Tag>,
    parts: Vec<Part>,
}

impl Builder<'_> {
    fn add(&mut self, id: NodeId, depth: usize) -> Result<(), Thrown> {
        let document = self.document;
        let node_type = document.node_type(id);
        if node_type == NodeType::Element {
            return self.add_element(id, depth);
        }
        let value = document.node_value(id).unwrap_or_default().to_owned();
        let node_type = match node_type {
            NodeType::Text if is_space(&value) => XmlNodeType::SignificantWhitespace,
            NodeType::Text => XmlNodeType::Text,
            NodeType::CData => XmlNodeType::CData,
            NodeType::Comment => XmlNodeType::Comment,
            NodeType::ProcessingInstruction => XmlNodeType::ProcessingInstruction,
            NodeType::DocumentType => XmlNodeType::DocumentType,
            _ => XmlNodeType::EntityReference,
        };
        let name = document.node_name(id).to_owned();
        self.parts.push(Part {
            node_type,
            local_name: name.clone(),
            name,
            value,
            depth,
            ..Part::default()
        });
        Ok(())
    }

    fn add_element(&mut self, id: NodeId, depth: usize) -> Result<(), Thrown> {
        let document = self.document;
        let tag = self.tags.next().ok_or_else(|| {
            unsupported("The elements of this XML document cannot be read".to_owned())
        })?;
        let part = Part {
            name: document.node_name(id).to_owned(),
            local_name: document.local_name(id).unwrap_or_default().to_owned(),
            prefix: document.prefix(id).unwrap_or_default().to_owned(),
            namespace_uri: document.namespace_uri(id).unwrap_or_default().to_owned(),
            depth,
            ..Part::default()
        };
        // The declarations of namespaces come first.
        let declarations = tag.prefixes.iter().map(|prefix| Part {
            node_type: XmlNodeType::Attribute,
            name: prefix
                .as_ref()
                .map_or_else(|| "xmlns".to_owned(), |prefix| format!("xmlns:{prefix}")),
            local_name: prefix.clone().unwrap_or_else(|| "xmlns".to_owned()),
            prefix: prefix
                .as_ref()
                .map_or_else(String::new, |_| "xmlns".to_owned()),
            namespace_uri: XMLNS.to_owned(),
            value: document
                .lookup_namespace_uri(id, prefix.as_deref())
                .unwrap_or_default()
                .to_owned(),
            depth: depth + 1,
            ..Part::default()
        });
        let attributes = document.attributes(id).iter().map(|attribute| Part {
            node_type: XmlNodeType::Attribute,
            name: attribute.name.clone(),
            local_name: attribute.local_name.clone(),
            prefix: attribute.prefix.clone().unwrap_or_default(),
            namespace_uri: attribute.namespace_uri.clone().unwrap_or_default(),
            value: attribute.value.clone(),
            depth: depth + 1,
            ..Part::default()
        });
        self.parts.push(Part {
            node_type: XmlNodeType::Element,
            is_empty_element: tag.is_empty,
            attributes: declarations.chain(attributes).collect(),
            ..part.clone()
        });
        for child in document.children(id) {
            self.add(*child, depth + 1)?;
        }
        if !tag.is_empty {
            self.parts.push(Part {
                node_type: XmlNodeType::EndElement,
                ..part
            });
        }
        Ok(())
    }
}

/// Whether `trim()` of PHP leaves nothing.
fn is_space(text: &str) -> bool {
    text.trim_matches([' ', '\n', '\r', '\t', '\x0b', '\0'])
        .is_empty()
}

impl FilteredXmlReader {
    /// Makes a reader of a document.
    ///
    /// # Errors
    ///
    /// An error of the class `Unsupported` for a document that this package
    /// cannot read, but PHP can.
    pub fn new(source: &[u8]) -> Result<Self, Thrown> {
        let mut parts = vec![Part::default()];
        let document = match load_xml(source, LoadOptions::default()) {
            Ok(loaded) => loaded.document,
            Err(LoadError::Empty) => None,
            Err(error) => return Err(unsupported(error.to_string())),
        };
        if let Some(document) = &document {
            let mut builder = Builder {
                document,
                tags: tags(source)?.into_iter(),
                parts,
            };
            for child in document.children(document.root()) {
                builder.add(*child, 0)?;
            }
            parts = builder.parts;
        }
        Ok(Self {
            parts,
            ..Self::default()
        })
    }

    fn element(&self) -> &Part {
        self.parts.get(self.position).unwrap_or(&self.none)
    }

    fn current(&self) -> &Part {
        let element = self.element();
        self.attribute
            .and_then(|number| element.attributes.get(number))
            .unwrap_or(element)
    }

    /// Goes to the next part, of all parts.
    fn read_any(&mut self) -> bool {
        self.attribute = None;
        self.position = (self.position + 1).min(self.parts.len());
        self.position < self.parts.len()
    }

    /// Goes to the next part. It gives false at the end.
    pub fn read(&mut self) -> bool {
        while self.read_any() {
            if !matches!(
                self.node_type(),
                XmlNodeType::Comment | XmlNodeType::SignificantWhitespace
            ) {
                return true;
            }
        }
        false
    }

    /// Goes to the next start of an element. It gives false at the end.
    pub fn move_to_next_element(&mut self) -> bool {
        while self.read_any() {
            if self.node_type() == XmlNodeType::Element {
                return true;
            }
        }
        false
    }

    /// Goes to the next attribute of the element. It gives false after the
    /// last one.
    pub fn move_to_next_attribute(&mut self) -> bool {
        let next = self.attribute.map_or(0, |number| number + 1);
        let is_there = next < self.element().attributes.len();
        if is_there {
            self.attribute = Some(next);
        }
        is_there
    }

    /// Goes to an attribute of the element. It gives false when there is
    /// none.
    pub fn move_to_attribute_ns(&mut self, name: &str, namespace_uri: &str) -> bool {
        let number = self.element().attributes.iter().position(|attribute| {
            attribute.local_name == name && attribute.namespace_uri == namespace_uri
        });
        if number.is_some() {
            self.attribute = number;
        }
        number.is_some()
    }

    /// The type of the present part.
    #[must_use]
    pub fn node_type(&self) -> XmlNodeType {
        self.current().node_type
    }

    /// The name with its prefix.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.current().name
    }

    /// The name without its prefix.
    #[must_use]
    pub fn local_name(&self) -> &str {
        &self.current().local_name
    }

    /// The prefix, or an empty text.
    #[must_use]
    pub fn prefix(&self) -> &str {
        &self.current().prefix
    }

    /// The namespace, or an empty text.
    #[must_use]
    pub fn namespace_uri(&self) -> &str {
        &self.current().namespace_uri
    }

    /// The text of the present part.
    #[must_use]
    pub fn value(&self) -> &str {
        &self.current().value
    }

    /// The number of elements around the present part.
    #[must_use]
    pub fn depth(&self) -> usize {
        self.current().depth
    }

    /// Whether the present part is an element without an end tag, such as
    /// `<a/>`.
    #[must_use]
    pub fn is_empty_element(&self) -> bool {
        self.current().is_empty_element
    }
}
