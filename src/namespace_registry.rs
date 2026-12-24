//! Upstream: jackalope/jackalope src/Jackalope/NamespaceRegistry.php

use std::sync::{Arc, Mutex};

use indexmap::IndexMap;
use php2rs_compatibility_tools::value::Thrown;
use php2rs_phpcr_phpcr::namespace_registry_interface::{
    NAMESPACE_EMPTY, NAMESPACE_JCR, NAMESPACE_MIX, NAMESPACE_NT, NAMESPACE_SV, NAMESPACE_XML,
    PREFIX_EMPTY, PREFIX_JCR, PREFIX_MIX, PREFIX_NT, PREFIX_SV, PREFIX_XML,
};
use php2rs_phpcr_phpcr::poison::IgnorePoison;
use php2rs_phpcr_phpcr::{
    ExceptionClass, NamedIter, NamespaceException, NamespaceRegistryInterface,
    UnsupportedRepositoryOperationException, named_items,
};

use crate::transport::{TransportInterface, WritingInterface};

/// The namespaces that each repository has. They cannot be changed.
const DEFAULT_NAMESPACES: [(&str, &str); 6] = [
    (PREFIX_JCR, NAMESPACE_JCR),
    (PREFIX_SV, NAMESPACE_SV),
    (PREFIX_NT, NAMESPACE_NT),
    (PREFIX_MIX, NAMESPACE_MIX),
    (PREFIX_XML, NAMESPACE_XML),
    (PREFIX_EMPTY, NAMESPACE_EMPTY),
];

/// The prefixes of the namespaces in names.
#[derive(Debug)]
pub struct NamespaceRegistry {
    transport: Arc<dyn TransportInterface>,
    /// The namespaces of the user by prefix, `None` before they are read.
    user_namespaces: Mutex<Option<IndexMap<String, String>>>,
}

fn default_uri(prefix: &str) -> Option<&'static str> {
    DEFAULT_NAMESPACES
        .iter()
        .find(|(own, _)| *own == prefix)
        .map(|(_, uri)| *uri)
}

fn default_prefix(uri: &str) -> Option<&'static str> {
    DEFAULT_NAMESPACES
        .iter()
        .find(|(_, own)| *own == uri)
        .map(|(prefix, _)| *prefix)
}

fn prefix_of(namespaces: &IndexMap<String, String>, uri: &str) -> Option<String> {
    namespaces
        .iter()
        .find(|(_, own)| *own == uri)
        .map(|(prefix, _)| prefix.clone())
}

impl NamespaceRegistry {
    /// Makes the registry of a session.
    #[must_use]
    pub fn new(transport: Arc<dyn TransportInterface>) -> Self {
        Self {
            transport,
            user_namespaces: Mutex::default(),
        }
    }

    /// The namespaces of the user, which are read at the first use.
    fn user_namespaces(&self) -> Result<IndexMap<String, String>, Thrown> {
        let loaded = self.user_namespaces.lock().ignore_poison().clone();
        if let Some(namespaces) = loaded {
            return Ok(namespaces);
        }
        let namespaces: IndexMap<String, String> = self
            .transport
            .get_namespaces()?
            .into_iter()
            .filter(|(prefix, _)| default_uri(prefix).is_none())
            .collect();
        *self.user_namespaces.lock().ignore_poison() = Some(namespaces.clone());
        Ok(namespaces)
    }

    fn writing(&self) -> Result<&dyn WritingInterface, Thrown> {
        self.transport.as_writing().ok_or_else(|| {
            UnsupportedRepositoryOperationException::thrown("Transport does not support writing")
        })
    }

    /// Examines whether a prefix can be used for a new namespace.
    ///
    /// # Errors
    ///
    /// `NamespaceException` when it cannot.
    #[expect(
        clippy::unused_self,
        reason = "upstream has it as a method of the object"
    )]
    pub fn check_prefix(&self, prefix: &str) -> Result<(), Thrown> {
        let start = prefix.as_bytes().get(..3);
        if start.is_some_and(|start| start.eq_ignore_ascii_case(b"xml")) {
            return Err(NamespaceException::thrown(format!(
                "Do not use xml in prefixes for namespace changes: '{prefix}'"
            )));
        }
        if default_uri(prefix).is_some() {
            return Err(NamespaceException::thrown(format!(
                "Do not change the predefined prefixes: '{prefix}'"
            )));
        }
        if prefix.contains([' ', ':']) {
            return Err(NamespaceException::thrown(format!(
                "Not a valid namespace prefix '{prefix}'"
            )));
        }
        Ok(())
    }
}

impl NamespaceRegistryInterface for NamespaceRegistry {
    fn register_namespace(&self, prefix: &str, uri: &str) -> Result<(), Thrown> {
        let transport = self.writing()?;
        self.check_prefix(prefix)?;
        if default_prefix(uri).is_some() {
            return Err(NamespaceException::thrown(format!(
                "Can not change default namespace {prefix} = {uri}"
            )));
        }
        let mut namespaces = self.user_namespaces()?;
        // The backend comes first. This has no effect on other sessions.
        transport.register_namespace(prefix, uri)?;
        if let Some(old_prefix) = prefix_of(&namespaces, uri) {
            namespaces.shift_remove(&old_prefix);
        }
        namespaces.insert(prefix.to_owned(), uri.to_owned());
        *self.user_namespaces.lock().ignore_poison() = Some(namespaces);
        Ok(())
    }

    fn unregister_namespace_by_uri(&self, uri: &str) -> Result<(), Thrown> {
        let transport = self.writing()?;
        let mut namespaces = self.user_namespaces()?;
        let prefix = prefix_of(&namespaces, uri).ok_or_else(|| {
            NamespaceException::thrown(format!("Namespace '{uri}' is not currently registered"))
        })?;
        self.check_prefix(&prefix)?;
        transport.unregister_namespace(&prefix)?;
        namespaces.shift_remove(&prefix);
        *self.user_namespaces.lock().ignore_poison() = Some(namespaces);
        Ok(())
    }

    fn get_namespaces(&self) -> Result<Vec<(String, String)>, Thrown> {
        Ok(DEFAULT_NAMESPACES
            .iter()
            .map(|(prefix, uri)| ((*prefix).to_owned(), (*uri).to_owned()))
            .chain(self.user_namespaces()?)
            .collect())
    }

    fn get_prefixes(&self) -> Result<Vec<String>, Thrown> {
        Ok(self
            .get_namespaces()?
            .into_iter()
            .map(|(prefix, _)| prefix)
            .collect())
    }

    fn get_uris(&self) -> Result<Vec<String>, Thrown> {
        Ok(self
            .get_namespaces()?
            .into_iter()
            .map(|(_, uri)| uri)
            .collect())
    }

    fn get_uri(&self, prefix: &str) -> Result<String, Thrown> {
        let namespaces = self.user_namespaces()?;
        default_uri(prefix)
            .map(str::to_owned)
            .or_else(|| namespaces.get(prefix).cloned())
            .ok_or_else(|| {
                NamespaceException::thrown(format!("Mapping for '{prefix}' is not defined"))
            })
    }

    fn get_prefix(&self, uri: &str) -> Result<String, Thrown> {
        if let Some(prefix) = default_prefix(uri) {
            return Ok(prefix.to_owned());
        }
        prefix_of(&self.user_namespaces()?, uri).ok_or_else(|| {
            NamespaceException::thrown(format!("URI '{uri}' is not defined in registry"))
        })
    }

    fn get_iterator(&self) -> Result<NamedIter<String>, Thrown> {
        self.get_namespaces().map(named_items)
    }
}
