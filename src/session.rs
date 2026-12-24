//! Upstream: jackalope/jackalope src/Jackalope/Session.php

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, LazyLock, Mutex, Weak};

use php2rs_compatibility_tools::value::numeric::int_cast;
use php2rs_compatibility_tools::value::stream::Resource;
use php2rs_compatibility_tools::value::{Thrown, Value};
use php2rs_phpcr_phpcr::poison::IgnorePoison;
use php2rs_phpcr_phpcr::repository_interface::OPTION_LOCKING_SUPPORTED;
use php2rs_phpcr_phpcr::retention::RetentionManagerInterface;
use php2rs_phpcr_phpcr::security::{AccessControlException, AccessControlManagerInterface};
use php2rs_phpcr_phpcr::{
    CredentialsInterface, ExceptionClass, Item, ItemExistsException, ItemNotFoundException,
    NamedIter, NamespaceRegistryInterface, NodeInterface, PathNotFoundException, PropertyInterface,
    RepositoryInterface, SessionInterface, SimpleCredentials,
    UnsupportedRepositoryOperationException, WorkspaceInterface, named_items,
};
use php2rs_phpcr_phpcr_utils::PathHelper;

use crate::import_export::ImportExport;
use crate::support::{is_exception, rethrow};
use crate::transport::TransportInterface;
use crate::{FactoryInterface, NodeClass, NotImplementedException, ObjectManager, Workspace};

/// The option for the number of levels that the transport reads at once.
pub const OPTION_FETCH_DEPTH: &str = "jackalope.fetch_depth";
/// The option for changing `jcr:lastModified` at each save.
pub const OPTION_AUTO_LASTMODIFIED: &str = "jackalope.auto_lastmodified";

/// The live sessions by their keys. The stream wrapper finds a session here.
static REGISTRY: LazyLock<Mutex<HashMap<String, Weak<Session>>>> = LazyLock::new(Mutex::default);

/// The connection of a user to a workspace.
///
/// The user must keep the session: its nodes and properties do not keep it.
#[derive(Debug)]
pub struct Session {
    repository: Arc<dyn RepositoryInterface>,
    workspace: Arc<Workspace>,
    object_manager: Arc<ObjectManager>,
    credentials: Option<Arc<SimpleCredentials>>,
    logout: AtomicBool,
    registry_key: String,
}

impl Session {
    /// Makes a session. Use [`RepositoryInterface::login`] to get one.
    pub fn new(
        factory: &Arc<dyn FactoryInterface>,
        repository: Arc<dyn RepositoryInterface>,
        workspace_name: &str,
        credentials: Option<Arc<SimpleCredentials>>,
        transport: Arc<dyn TransportInterface>,
    ) -> Arc<Self> {
        static NEXT_KEY: AtomicU64 = AtomicU64::new(1);
        let session = Arc::new_cyclic(|this: &Weak<Self>| {
            let object_manager =
                ObjectManager::new(Arc::clone(factory), transport, Weak::clone(this) as _);
            let workspace = Arc::new(Workspace::new(
                Arc::clone(factory),
                Weak::clone(this) as _,
                Arc::clone(&object_manager),
                workspace_name,
            ));
            Self {
                repository,
                workspace,
                object_manager,
                credentials,
                logout: AtomicBool::new(false),
                registry_key: format!("{:032x}", NEXT_KEY.fetch_add(1, Ordering::Relaxed)),
            }
        });
        REGISTRY
            .lock()
            .ignore_poison()
            .insert(session.registry_key.clone(), Arc::downgrade(&session));
        session
            .get_transport()
            .set_node_type_manager(Arc::downgrade(session.workspace.own_node_type_manager()));
        session
    }

    /// Forgets all nodes and changes in memory.
    pub fn clear(&self) {
        self.object_manager.clear();
    }

    /// The object manager.
    #[must_use]
    pub const fn get_object_manager(&self) -> &Arc<ObjectManager> {
        &self.object_manager
    }

    /// The transport.
    #[must_use]
    pub fn get_transport(&self) -> &Arc<dyn TransportInterface> {
        self.object_manager.get_transport()
    }

    /// The workspace with the methods that the interface does not have.
    #[must_use]
    pub const fn get_own_workspace(&self) -> &Arc<Workspace> {
        &self.workspace
    }

    /// The key of the session for [`Self::get_session_from_registry`].
    #[must_use]
    pub fn get_registry_key(&self) -> &str {
        &self.registry_key
    }

    /// The session with this key. There is none after the logout, or when
    /// the user does not keep the session any more.
    #[must_use]
    pub fn get_session_from_registry(key: &str) -> Option<Arc<Self>> {
        REGISTRY.lock().ignore_poison().get(key)?.upgrade()
    }

    /// Sets an option: [`OPTION_FETCH_DEPTH`] or
    /// [`OPTION_AUTO_LASTMODIFIED`].
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for another key.
    pub fn set_session_option(&self, key: &str, value: &Value) -> Result<(), Thrown> {
        match key {
            OPTION_FETCH_DEPTH => self.get_transport().set_fetch_depth(int_cast(value)),
            OPTION_AUTO_LASTMODIFIED => self
                .get_transport()
                .set_auto_last_modified(value.is_truthy()),
            _ => return Err(unknown_option(key)),
        }
        Ok(())
    }

    /// Whether an option is set.
    ///
    /// Upstream declares the result as a boolean, so this does not tell the
    /// number for [`OPTION_FETCH_DEPTH`].
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for another key.
    pub fn get_session_option(&self, key: &str) -> Result<bool, Thrown> {
        match key {
            OPTION_FETCH_DEPTH => Ok(self.get_transport().get_fetch_depth() != 0),
            OPTION_AUTO_LASTMODIFIED => Ok(self.get_transport().get_auto_last_modified()),
            _ => Err(unknown_option(key)),
        }
    }

    /// Whether there is an item: an error of this class tells that there is
    /// none.
    fn exists<T, NotFound: ExceptionClass>(result: Result<T, Thrown>) -> Result<bool, Thrown> {
        match result {
            Ok(_) => Ok(true),
            Err(error) if NotFound::is_class_of(&error) => Ok(false),
            Err(error) => Err(error),
        }
    }
}

fn unknown_option(key: &str) -> Thrown {
    Thrown::new(
        "InvalidArgumentException",
        format!("Unknown option: {key}"),
        0,
    )
}

impl Drop for Session {
    fn drop(&mut self) {
        REGISTRY.lock().ignore_poison().remove(&self.registry_key);
    }
}

impl SessionInterface for Session {
    fn get_repository(&self) -> Result<Arc<dyn RepositoryInterface>, Thrown> {
        Ok(Arc::clone(&self.repository))
    }

    fn get_user_id(&self) -> Result<Option<String>, Thrown> {
        Ok(self
            .credentials
            .as_ref()
            .map(|credentials| credentials.get_user_id().to_owned()))
    }

    fn get_attribute_names(&self) -> Result<Vec<String>, Thrown> {
        Ok(self
            .credentials
            .as_ref()
            .map_or_default(|credentials| credentials.get_attribute_names()))
    }

    fn get_attribute(&self, name: &str) -> Result<Value, Thrown> {
        Ok(self
            .credentials
            .as_ref()
            .map_or_default(|credentials| credentials.get_attribute(name)))
    }

    fn get_workspace(&self) -> Result<Arc<dyn WorkspaceInterface>, Thrown> {
        Ok(Arc::clone(&self.workspace) as _)
    }

    fn get_root_node(&self) -> Result<Arc<dyn NodeInterface>, Thrown> {
        self.get_node("/", -1)
    }

    fn impersonate(
        &self,
        _credentials: &Arc<dyn CredentialsInterface>,
    ) -> Result<Arc<dyn SessionInterface>, Thrown> {
        Err(UnsupportedRepositoryOperationException::thrown(
            "Not supported",
        ))
    }

    fn get_node_by_identifier(&self, id: &str) -> Result<Arc<dyn NodeInterface>, Thrown> {
        self.object_manager
            .get_node_by_identifier(id, NodeClass::Node)
            .map(|node| node as _)
    }

    fn get_nodes_by_identifier(
        &self,
        ids: &[String],
    ) -> Result<NamedIter<Arc<dyn NodeInterface>>, Thrown> {
        let nodes = self
            .object_manager
            .get_nodes_by_identifier(ids, NodeClass::Node)?;
        Ok(named_items(
            nodes
                .into_iter()
                .map(|(id, node)| (id, node as _))
                .collect(),
        ))
    }

    fn get_item(&self, abs_path: &str) -> Result<Item, Thrown> {
        if !abs_path.starts_with('/') {
            return Err(PathNotFoundException::thrown(
                "It is forbidden to call getItem on session with a relative path",
            ));
        }
        if self.node_exists(abs_path)? {
            return self.get_node(abs_path, -1).map(Item::Node);
        }
        self.get_property(abs_path).map(Item::Property)
    }

    fn get_node(&self, abs_path: &str, depth_hint: i64) -> Result<Arc<dyn NodeInterface>, Thrown> {
        let depth = if depth_hint == -1 {
            None
        } else {
            let depth = self.get_session_option(OPTION_FETCH_DEPTH)?;
            self.set_session_option(OPTION_FETCH_DEPTH, &Value::Int(depth_hint))?;
            Some(depth)
        };
        let node = self
            .object_manager
            .get_node_by_path(abs_path, NodeClass::Node);
        let is_restored = match &node {
            Ok(_) => true,
            Err(error) => ItemNotFoundException::is_class_of(error),
        };
        if let Some(depth) = depth.filter(|_| is_restored) {
            self.set_session_option(OPTION_FETCH_DEPTH, &Value::Bool(depth))?;
        }
        Ok(rethrow::<_, ItemNotFoundException, PathNotFoundException>(
            node,
        )?)
    }

    fn get_nodes(&self, abs_paths: &[String]) -> Result<NamedIter<Arc<dyn NodeInterface>>, Thrown> {
        Ok(Box::new(self.object_manager.get_nodes_by_path(
            abs_paths.to_vec(),
            NodeClass::Node,
            Vec::new(),
        )?))
    }

    fn get_property(&self, abs_path: &str) -> Result<Arc<dyn PropertyInterface>, Thrown> {
        rethrow::<_, ItemNotFoundException, PathNotFoundException>(
            self.object_manager.get_property_by_path(abs_path),
        )
    }

    fn get_properties(
        &self,
        abs_paths: &[String],
    ) -> Result<NamedIter<Arc<dyn PropertyInterface>>, Thrown> {
        self.object_manager
            .get_properties_by_path(abs_paths)
            .map(named_items)
    }

    fn item_exists(&self, abs_path: &str) -> Result<bool, Thrown> {
        Ok(abs_path == "/" || self.node_exists(abs_path)? || self.property_exists(abs_path)?)
    }

    fn node_exists(&self, abs_path: &str) -> Result<bool, Thrown> {
        if abs_path == "/" {
            return Ok(true);
        }
        Self::exists::<_, ItemNotFoundException>(
            self.object_manager
                .get_node_by_path(abs_path, NodeClass::Node),
        )
    }

    fn property_exists(&self, abs_path: &str) -> Result<bool, Thrown> {
        Self::exists::<_, PathNotFoundException>(self.get_property(abs_path))
    }

    fn r#move(&self, src_abs_path: &str, dest_abs_path: &str) -> Result<(), Thrown> {
        let parent = self
            .object_manager
            .get_node_by_path(
                &PathHelper::get_parent_path(dest_abs_path)?,
                NodeClass::Node,
            )
            .map_err(|error| {
                if ItemNotFoundException::is_class_of(&error) {
                    PathNotFoundException::thrown_from(
                        format!("Target path can not be found: {dest_abs_path}"),
                        error.code,
                        Some(error),
                    )
                } else {
                    error
                }
            })?;
        let name = PathHelper::get_node_name(dest_abs_path)?;
        if parent.has_node(&name)? {
            return Err(ItemExistsException::thrown(format!(
                "Target node already exists at {dest_abs_path}"
            )));
        }
        if parent.has_property(&name)? {
            return Err(ItemExistsException::thrown(format!(
                "Target property already exists at {dest_abs_path}"
            )));
        }
        self.object_manager.move_node(src_abs_path, dest_abs_path)
    }

    fn remove_item(&self, abs_path: &str) -> Result<(), Thrown> {
        self.get_item(abs_path)?.as_item().remove()
    }

    fn save(&self) -> Result<(), Thrown> {
        let transaction = if self.get_transport().as_transaction().is_some() {
            match self.workspace.get_transaction_manager() {
                Ok(transaction) => Some(transaction),
                // The transactions are off for this session.
                Err(error) if UnsupportedRepositoryOperationException::is_class_of(&error) => None,
                Err(error) => return Err(error),
            }
        } else {
            None
        };
        let Some(transaction) = transaction else {
            return self.object_manager.save();
        };
        if transaction.in_transaction()? {
            return self.object_manager.save();
        }
        // The save has a short transaction of its own.
        transaction.begin()?;
        let saved = self
            .object_manager
            .save()
            .and_then(|()| transaction.commit());
        if let Err(error) = &saved
            && is_exception(error)
            && let Err(rollback_error) = transaction.rollback()
            && !is_exception(&rollback_error)
        {
            return Err(rollback_error);
        }
        saved
    }

    fn refresh(&self, keep_changes: bool) -> Result<(), Thrown> {
        self.object_manager.refresh(keep_changes)
    }

    fn has_pending_changes(&self) -> Result<bool, Thrown> {
        Ok(self.object_manager.has_pending_changes())
    }

    fn has_permission(&self, abs_path: &str, actions: &str) -> Result<bool, Thrown> {
        let permissions = self.object_manager.get_permissions(abs_path)?;
        Ok(actions.split(',').all(|action| {
            let action = action
                .trim_matches([' ', '\n', '\r', '\t', '\x0b', '\0'])
                .to_ascii_lowercase();
            permissions.contains(&action)
        }))
    }

    fn check_permission(&self, abs_path: &str, actions: &str) -> Result<(), Thrown> {
        if self.has_permission(abs_path, actions)? {
            return Ok(());
        }
        Err(AccessControlException::thrown(abs_path))
    }

    /// This always gives true, as PHPCR permits.
    fn has_capability(
        &self,
        _method_name: &str,
        _target: &Value,
        _arguments: &[Value],
    ) -> Result<bool, Thrown> {
        Ok(true)
    }

    fn import_xml(
        &self,
        parent_abs_path: &str,
        uri: &str,
        uuid_behavior: i64,
    ) -> Result<(), Thrown> {
        ImportExport::import_xml(
            &self.get_node(parent_abs_path, -1)?,
            self.workspace.own_namespace_registry().as_ref(),
            uri,
            uuid_behavior,
        )
    }

    fn export_system_view(
        &self,
        abs_path: &str,
        stream: &Resource,
        skip_binary: bool,
        no_recurse: bool,
    ) -> Result<(), Thrown> {
        ImportExport::export_system_view(
            &self.get_node(abs_path, -1)?,
            self.workspace.own_namespace_registry().as_ref(),
            stream,
            skip_binary,
            no_recurse,
        )
    }

    fn export_document_view(
        &self,
        abs_path: &str,
        stream: &Resource,
        skip_binary: bool,
        no_recurse: bool,
    ) -> Result<(), Thrown> {
        ImportExport::export_document_view(
            &self.get_node(abs_path, -1)?,
            self.workspace.own_namespace_registry().as_ref(),
            stream,
            skip_binary,
            no_recurse,
        )
    }

    fn set_namespace_prefix(&self, prefix: &str, _uri: &str) -> Result<(), Thrown> {
        self.workspace
            .own_namespace_registry()
            .check_prefix(prefix)?;
        Err(NotImplementedException::thrown(
            "TODO: implement session scope remapping of namespaces",
        ))
    }

    fn get_namespace_prefixes(&self) -> Result<Vec<String>, Thrown> {
        self.workspace.own_namespace_registry().get_prefixes()
    }

    fn get_namespace_uri(&self, prefix: &str) -> Result<String, Thrown> {
        self.workspace.own_namespace_registry().get_uri(prefix)
    }

    fn get_namespace_prefix(&self, uri: &str) -> Result<String, Thrown> {
        self.workspace.own_namespace_registry().get_prefix(uri)
    }

    fn logout(&self) -> Result<(), Thrown> {
        self.logout.store(true, Ordering::SeqCst);
        if self
            .repository
            .get_descriptor(OPTION_LOCKING_SUPPORTED)?
            .is_truthy()
        {
            self.workspace.own_lock_manager()?.logout()?;
        }
        REGISTRY.lock().ignore_poison().remove(&self.registry_key);
        self.get_transport().logout()
    }

    fn is_live(&self) -> Result<bool, Thrown> {
        Ok(!self.logout.load(Ordering::SeqCst))
    }

    fn get_access_control_manager(&self) -> Result<Arc<dyn AccessControlManagerInterface>, Thrown> {
        Err(UnsupportedRepositoryOperationException::thrown(""))
    }

    fn get_retention_manager(&self) -> Result<Arc<dyn RetentionManagerInterface>, Thrown> {
        Err(UnsupportedRepositoryOperationException::thrown(""))
    }
}
