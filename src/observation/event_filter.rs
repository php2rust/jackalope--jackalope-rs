//! Upstream: jackalope/jackalope src/Jackalope/Observation/EventFilter.php

use std::fmt;
use std::sync::{Arc, Mutex, MutexGuard, Weak};

use php2rs_compatibility_tools::value::Thrown;
use php2rs_phpcr_phpcr::observation::{EventFilterInterface, EventInterface};
use php2rs_phpcr_phpcr::poison::IgnorePoison;
use php2rs_phpcr_phpcr::{
    ExceptionClass, Item as PhpcrItem, PathNotFoundException, SessionInterface,
};

use crate::NotImplementedException;
use crate::support::alive;

/// Tells which events of a journal are of interest.
pub struct EventFilter {
    session: Weak<dyn SessionInterface>,
    data: Mutex<Data>,
}

#[expect(clippy::struct_excessive_bools, reason = "the settings of the filter")]
#[derive(Debug, Clone, Default)]
struct Data {
    /// The sum of the types.
    event_types: Option<i64>,
    abs_path: Option<String>,
    is_deep: bool,
    identifiers: Option<Vec<String>>,
    node_types: Option<Vec<String>>,
    no_local: bool,
}

impl fmt::Debug for EventFilter {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("EventFilter")
            .field("data", &*self.data())
            .finish_non_exhaustive()
    }
}

impl EventFilter {
    /// Makes a filter that lets all events pass.
    #[must_use]
    pub fn new(session: &Arc<dyn SessionInterface>) -> Self {
        Self {
            session: Arc::downgrade(session),
            data: Mutex::default(),
        }
    }

    fn data(&self) -> MutexGuard<'_, Data> {
        self.data.lock().ignore_poison()
    }

    /// Whether the event passes the filter.
    ///
    /// # Errors
    ///
    /// `NotImplementedException` when only the events of other sessions can
    /// pass. Upstream also gives this error from `setNoLocal()`, but
    /// [`EventFilterInterface::set_no_local`] cannot give one.
    pub fn r#match(&self, event: &dyn EventInterface) -> Result<bool, Thrown> {
        let data = self.data().clone();
        if let Some(event_types) = data.event_types
            && event.get_type()? & event_types == 0
        {
            return Ok(false);
        }
        if let Some(abs_path) = &data.abs_path
            && !matches_path(event.get_path()?.as_deref(), abs_path, data.is_deep)
        {
            return Ok(false);
        }
        if let Some(identifiers) = &data.identifiers {
            // Some events, such as PERSIST, have no identifier.
            match event.get_identifier()? {
                Some(identifier) if is_truthy(&identifier) && identifiers.contains(&identifier) => {
                }
                _ => return Ok(false),
            }
        }
        if let Some(node_types) = &data.node_types
            && !self.matches_node_types(event, node_types)?
        {
            return Ok(false);
        }
        if data.no_local {
            return Err(NotImplementedException::thrown(""));
        }
        Ok(true)
    }

    fn matches_node_types(
        &self,
        event: &dyn EventInterface,
        node_types: &[String],
    ) -> Result<bool, Thrown> {
        // Some events, such as PERSIST, have no path.
        let Some(path) = event.get_path()?.filter(|path| is_truthy(path)) else {
            return Ok(false);
        };
        let node = match alive(&self.session)?.get_item(&path) {
            Err(error) if PathNotFoundException::is_class_of(&error) => return Ok(false),
            item => match item? {
                PhpcrItem::Node(node) => node,
                PhpcrItem::Property(property) => property.get_parent()?,
            },
        };
        for name in node_types {
            if node.is_node_type(name)? {
                return Ok(true);
            }
        }
        Ok(false)
    }
}

/// Whether PHP takes the text for true.
fn is_truthy(text: &str) -> bool {
    !matches!(text, "" | "0")
}

/// A deep filter lets all paths pass that start with the text of its path.
fn matches_path(event_path: Option<&str>, abs_path: &str, is_deep: bool) -> bool {
    event_path.is_some_and(|path| path == abs_path || is_deep && path.starts_with(abs_path))
}

impl EventFilterInterface for EventFilter {
    fn set_event_types(&self, event_types: i64) {
        self.data().event_types = Some(event_types);
    }

    fn get_event_types(&self) -> Option<i64> {
        self.data().event_types
    }

    fn set_abs_path(&self, abs_path: &str) {
        self.data().abs_path = Some(abs_path.to_owned());
    }

    fn get_abs_path(&self) -> Option<String> {
        self.data().abs_path.clone()
    }

    fn set_is_deep(&self, is_deep: bool) {
        self.data().is_deep = is_deep;
    }

    fn get_is_deep(&self) -> bool {
        self.data().is_deep
    }

    fn set_identifiers(&self, identifiers: &[String]) {
        self.data().identifiers = Some(identifiers.to_vec());
    }

    fn get_identifiers(&self) -> Option<Vec<String>> {
        self.data().identifiers.clone()
    }

    fn set_node_types(&self, node_types: &[String]) {
        self.data().node_types = Some(node_types.to_vec());
    }

    fn get_node_types(&self) -> Option<Vec<String>> {
        self.data().node_types.clone()
    }

    fn set_no_local(&self, no_local: bool) {
        self.data().no_local = no_local;
    }

    fn get_no_local(&self) -> bool {
        self.data().no_local
    }
}
