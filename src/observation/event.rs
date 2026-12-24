//! Upstream: jackalope/jackalope src/Jackalope/Observation/Event.php

use std::sync::{Arc, Mutex, MutexGuard};

use indexmap::IndexSet;
use php2rs_compatibility_tools::value::url::urldecode;
use php2rs_compatibility_tools::value::{Key, PhpArray, Thrown, Value};
use php2rs_phpcr_phpcr::node_type::{NodeTypeInterface, NodeTypeManagerInterface};
use php2rs_phpcr_phpcr::observation::EventInterface;
use php2rs_phpcr_phpcr::observation::event_interface::{
    NODE_ADDED, NODE_MOVED, NODE_REMOVED, PROPERTY_ADDED, PROPERTY_CHANGED, PROPERTY_REMOVED,
};
use php2rs_phpcr_phpcr::poison::IgnorePoison;
use php2rs_phpcr_phpcr::{ExceptionClass, RepositoryException};

use crate::NotImplementedException;
use crate::support::uninitialized;

/// One change in the workspace.
///
/// A transport makes it and sets its data. To read a type or a date that is
/// not set is an error, as in PHP. The same is true for the name of the
/// primary type.
#[derive(Debug)]
pub struct Event {
    node_type_manager: Arc<dyn NodeTypeManagerInterface>,
    data: Mutex<Data>,
}

#[derive(Debug, Default)]
struct Data {
    r#type: Option<i64>,
    path: Option<String>,
    user_id: Option<String>,
    identifier: Option<String>,
    info: PhpArray,
    #[expect(clippy::struct_field_names, reason = "the name of upstream")]
    user_data: Option<String>,
    date: Option<i64>,
    primary_node_type_name: Option<String>,
    mixin_node_type_names: Vec<String>,
}

fn unset(property: &str) -> Thrown {
    uninitialized(&format!("Jackalope\\Observation\\Event::${property}"))
}

impl Event {
    /// Makes an event without data.
    #[must_use]
    pub fn new(node_type_manager: Arc<dyn NodeTypeManagerInterface>) -> Self {
        Self {
            node_type_manager,
            data: Mutex::default(),
        }
    }

    fn data(&self) -> MutexGuard<'_, Data> {
        self.data.lock().ignore_poison()
    }

    fn r#type(&self) -> Result<i64, Thrown> {
        self.data().r#type.ok_or_else(|| unset("type"))
    }

    /// Sets the type: one of the numbers of
    /// [`event_interface`](php2rs_phpcr_phpcr::observation::event_interface).
    pub fn set_type(&self, r#type: i64) {
        self.data().r#type = Some(r#type);
    }

    /// Sets the path of the changed item.
    pub fn set_path(&self, path: &str) {
        self.data().path = Some(path.to_owned());
    }

    /// Sets the user who made the change.
    pub fn set_user_id(&self, user_id: &str) {
        self.data().user_id = Some(user_id.to_owned());
    }

    /// Sets the identifier of the node.
    pub fn set_identifier(&self, identifier: Option<&str>) {
        self.data().identifier = identifier.map(str::to_owned);
    }

    /// Adds information about the change.
    pub fn add_info(&self, key: &str, value: &str) {
        self.data()
            .info
            .insert(Key::from(key), Value::string(value));
    }

    /// Sets the user data, which is encoded as in a URL.
    pub fn set_user_data(&self, data: Option<&str>) {
        self.data().user_data =
            data.map(|data| String::from_utf8_lossy(&urldecode(data.as_bytes())).into_owned());
    }

    /// Sets the time of the change.
    pub fn set_date(&self, date: i64) {
        self.data().date = Some(date);
    }

    /// Sets the name of the primary type of the node.
    pub fn set_primary_node_type_name(&self, name: &str) {
        self.data().primary_node_type_name = Some(name.to_owned());
    }

    /// Sets the names of the mixin types of the node.
    pub fn set_mixin_node_type_names(&self, names: &[String]) {
        self.data().mixin_node_type_names = names.to_vec();
    }

    /// Adds the name of a mixin type of the node.
    pub fn add_mixin_node_type_name(&self, name: &str) {
        self.data().mixin_node_type_names.push(name.to_owned());
    }

    fn check_node_type_event(&self) -> Result<(), Thrown> {
        let r#type = self.r#type()?;
        if matches!(
            r#type,
            NODE_ADDED
                | NODE_REMOVED
                | NODE_MOVED
                | PROPERTY_ADDED
                | PROPERTY_REMOVED
                | PROPERTY_CHANGED
        ) {
            return Ok(());
        }
        Err(RepositoryException::thrown(format!(
            "Event of type {type} does not have node type information"
        )))
    }
}

impl EventInterface for Event {
    fn get_type(&self) -> Result<i64, Thrown> {
        self.r#type()
    }

    fn get_path(&self) -> Result<Option<String>, Thrown> {
        Ok(self.data().path.clone())
    }

    fn get_user_id(&self) -> Result<Option<String>, Thrown> {
        let user_id = self.data().user_id.clone();
        user_id.map(Some).ok_or_else(|| unset("userId"))
    }

    fn get_identifier(&self) -> Result<Option<String>, Thrown> {
        Ok(self.data().identifier.clone())
    }

    fn get_info(&self) -> Result<PhpArray, Thrown> {
        Ok(self.data().info.clone())
    }

    fn get_user_data(&self) -> Result<Option<String>, Thrown> {
        Ok(self.data().user_data.clone())
    }

    fn get_date(&self) -> Result<i64, Thrown> {
        self.data().date.ok_or_else(|| unset("date"))
    }

    fn get_property_type(&self) -> Result<i64, Thrown> {
        let r#type = self.r#type()?;
        if !matches!(r#type, PROPERTY_ADDED | PROPERTY_REMOVED | PROPERTY_CHANGED) {
            return Err(RepositoryException::thrown(format!(
                "Event of type {type} does not have property type information"
            )));
        }
        // The property could tell its type, but not when it is removed since
        // then.
        Err(NotImplementedException::thrown(
            "TODO: implement once jackrabbit provides the information.",
        ))
    }

    fn get_primary_node_type(&self) -> Result<Arc<dyn NodeTypeInterface>, Thrown> {
        self.check_node_type_event()?;
        let name = self
            .data()
            .primary_node_type_name
            .clone()
            .ok_or_else(|| unset("primaryNodeTypeName"))?;
        self.node_type_manager.get_node_type(&name)
    }

    fn get_mixin_node_types(&self) -> Result<Vec<Arc<dyn NodeTypeInterface>>, Thrown> {
        self.check_node_type_event()?;
        // Upstream uses the names as keys.
        let names: IndexSet<String> = self.data().mixin_node_type_names.iter().cloned().collect();
        names
            .iter()
            .map(|name| self.node_type_manager.get_node_type(name))
            .collect()
    }
}
