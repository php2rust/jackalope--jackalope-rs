//! The data of one node as a transport gives it.
//!
//! Upstream: none

use indexmap::IndexMap;
use php2rs_compatibility_tools::value::Value;

/// The data of a node, for which PHP uses a `\stdClass`.
///
/// The keys are in the order of the backend:
///
/// - a child node has its name as key, and a [`RawValue::Node`]. The data of
///   the child is empty, or complete when the transport also fetched it.
/// - a property has its name as key, and its value
/// - `:` and the name of a property is the key of its type: the name of the
///   type or its number. For a binary property it is the key of the length
///   (a list of lengths for many values), and there is no value.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RawNode(IndexMap<String, RawValue>);

/// One entry of a [`RawNode`].
#[derive(Debug, Clone, PartialEq)]
pub enum RawValue {
    /// A child node.
    Node(RawNode),
    /// The value of a property, or information about one.
    Value(Value),
}

impl RawNode {
    /// A node without data.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets a property or information about one.
    pub fn set(&mut self, name: impl Into<String>, value: impl Into<Value>) {
        self.0.insert(name.into(), RawValue::Value(value.into()));
    }

    /// Sets a child node.
    pub fn set_node(&mut self, name: impl Into<String>, node: Self) {
        self.0.insert(name.into(), RawValue::Node(node));
    }

    /// The entry with this key.
    #[must_use]
    pub fn get(&self, name: &str) -> Option<&RawValue> {
        self.0.get(name)
    }

    /// The value with this key. `None` for null, a child node or an unknown
    /// key, as `isset()` tells.
    #[must_use]
    pub fn value(&self, name: &str) -> Option<&Value> {
        match self.0.get(name) {
            Some(RawValue::Value(value)) if !matches!(value, Value::Null) => Some(value),
            _ => None,
        }
    }

    /// Removes the entry with this key and gives it back.
    pub fn remove(&mut self, name: &str) -> Option<RawValue> {
        self.0.shift_remove(name)
    }

    /// The number of entries.
    #[must_use]
    pub fn len(&self) -> usize {
        self.0.len()
    }

    /// Whether there are no entries.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// The entries in the order of the backend.
    pub fn iter(&self) -> impl Iterator<Item = (&str, &RawValue)> {
        self.0.iter().map(|(name, value)| (name.as_str(), value))
    }
}
