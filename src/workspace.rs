//! Upstream: jackalope/jackalope src/Jackalope/Workspace.php

use std::sync::{Arc, Mutex, OnceLock, Weak};

use php2rs_compatibility_tools::value::Thrown;
use php2rs_phpcr_phpcr::lock::LockManagerInterface;
use php2rs_phpcr_phpcr::node_type::NodeTypeManagerInterface;
use php2rs_phpcr_phpcr::observation::ObservationManagerInterface;
use php2rs_phpcr_phpcr::poison::IgnorePoison;
use php2rs_phpcr_phpcr::query::QueryManagerInterface;
use php2rs_phpcr_phpcr::transaction::UserTransactionInterface;
use php2rs_phpcr_phpcr::version::VersionManagerInterface;
use php2rs_phpcr_phpcr::{
    ExceptionClass, NamespaceRegistryInterface, RepositoryManagerInterface, SessionInterface,
    UnsupportedRepositoryOperationException, WorkspaceInterface,
};

use crate::import_export::ImportExport;
use crate::lock::LockManager;
use crate::node_type::NodeTypeManager;
use crate::support::alive;
use crate::transport::{TransportInterface, WorkspaceManagementInterface};
use crate::{FactoryInterface, NamespaceRegistry, ObjectManager};

/// The workspace of a session.
#[derive(Debug)]
pub struct Workspace {
    factory: Arc<dyn FactoryInterface>,
    session: Weak<dyn SessionInterface>,
    object_manager: Arc<ObjectManager>,
    node_type_manager: Arc<NodeTypeManager>,
    user_transaction_manager: Mutex<Option<Arc<dyn UserTransactionInterface>>>,
    name: String,
    namespace_registry: Arc<NamespaceRegistry>,
    lock_manager: OnceLock<Arc<LockManager>>,
    observation_manager: OnceLock<Arc<dyn ObservationManagerInterface>>,
}

fn unsupported(message: &str) -> Thrown {
    UnsupportedRepositoryOperationException::thrown(message)
}

impl Workspace {
    /// Makes the workspace of a session.
    #[must_use]
    pub fn new(
        factory: Arc<dyn FactoryInterface>,
        session: Weak<dyn SessionInterface>,
        object_manager: Arc<ObjectManager>,
        name: &str,
    ) -> Self {
        let namespace_registry = Arc::new(NamespaceRegistry::new(Arc::clone(
            object_manager.get_transport(),
        )));
        let node_type_manager = NodeTypeManager::new(
            Arc::clone(&factory),
            Arc::downgrade(&object_manager),
            Arc::clone(&namespace_registry) as _,
        );
        Self {
            factory,
            session,
            object_manager,
            node_type_manager,
            user_transaction_manager: Mutex::default(),
            name: name.to_owned(),
            namespace_registry,
            lock_manager: OnceLock::new(),
            observation_manager: OnceLock::new(),
        }
    }

    fn transport(&self) -> &Arc<dyn TransportInterface> {
        self.object_manager.get_transport()
    }

    fn workspace_management(&self) -> Result<&dyn WorkspaceManagementInterface, Thrown> {
        self.transport()
            .as_workspace_management()
            .ok_or_else(|| unsupported("Transport does not support workspace management"))
    }

    /// The registry with the methods that the interface does not have.
    pub(crate) const fn own_namespace_registry(&self) -> &Arc<NamespaceRegistry> {
        &self.namespace_registry
    }

    /// The node type manager with the methods that the interface does not
    /// have.
    pub(crate) const fn own_node_type_manager(&self) -> &Arc<NodeTypeManager> {
        &self.node_type_manager
    }

    /// The lock manager with the methods that the interface does not have.
    pub(crate) fn own_lock_manager(&self) -> Result<&Arc<LockManager>, Thrown> {
        if self.transport().as_locking().is_none() {
            return Err(unsupported("Transport does not support locking"));
        }
        Ok(self.lock_manager.get_or_init(|| {
            LockManager::new(Weak::clone(&self.session), Arc::clone(self.transport()))
        }))
    }

    /// Sets the object that controls the transactions.
    ///
    /// # Errors
    ///
    /// `UnsupportedRepositoryOperationException` when the transport has no
    /// transactions.
    pub fn set_transaction_manager(
        &self,
        user_transaction_manager: Arc<dyn UserTransactionInterface>,
    ) -> Result<(), Thrown> {
        self.assert_transactions()?;
        *self.user_transaction_manager.lock().ignore_poison() = Some(user_transaction_manager);
        Ok(())
    }

    fn assert_transactions(&self) -> Result<(), Thrown> {
        if self.transport().as_transaction().is_none() {
            return Err(unsupported("Transport does not support transactions"));
        }
        Ok(())
    }
}

impl WorkspaceInterface for Workspace {
    fn get_session(&self) -> Result<Arc<dyn SessionInterface>, Thrown> {
        alive(&self.session)
    }

    fn get_name(&self) -> Result<String, Thrown> {
        Ok(self.name.clone())
    }

    fn copy(
        &self,
        src_abs_path: &str,
        dest_abs_path: &str,
        src_workspace: Option<&str>,
    ) -> Result<(), Thrown> {
        self.object_manager
            .copy_node_immediately(src_abs_path, dest_abs_path, src_workspace)
    }

    fn clone_from(
        &self,
        src_workspace: &str,
        src_abs_path: &str,
        dest_abs_path: &str,
        remove_existing: bool,
    ) -> Result<(), Thrown> {
        self.object_manager.clone_from_immediately(
            src_workspace,
            src_abs_path,
            dest_abs_path,
            remove_existing,
        )
    }

    fn r#move(&self, src_abs_path: &str, dest_abs_path: &str) -> Result<(), Thrown> {
        self.object_manager
            .move_node_immediately(src_abs_path, dest_abs_path)
    }

    fn remove_item(&self, abs_path: &str) -> Result<(), Thrown> {
        self.object_manager.remove_item_immediately(abs_path)
    }

    fn get_lock_manager(&self) -> Result<Arc<dyn LockManagerInterface>, Thrown> {
        self.own_lock_manager()
            .map(|lock_manager| Arc::clone(lock_manager) as _)
    }

    fn get_query_manager(&self) -> Result<Arc<dyn QueryManagerInterface>, Thrown> {
        if self.transport().as_query().is_none() {
            return Err(unsupported("Transport does not support queries"));
        }
        Ok(self
            .factory
            .query_manager(&self.factory, Arc::clone(&self.object_manager)))
    }

    fn get_transaction_manager(&self) -> Result<Arc<dyn UserTransactionInterface>, Thrown> {
        self.assert_transactions()?;
        self.user_transaction_manager
            .lock()
            .ignore_poison()
            .clone()
            .ok_or_else(|| unsupported("Transactions are currently disabled"))
    }

    fn get_namespace_registry(&self) -> Result<Arc<dyn NamespaceRegistryInterface>, Thrown> {
        Ok(Arc::clone(&self.namespace_registry) as _)
    }

    fn get_node_type_manager(&self) -> Result<Arc<dyn NodeTypeManagerInterface>, Thrown> {
        Ok(Arc::clone(&self.node_type_manager) as _)
    }

    fn get_observation_manager(&self) -> Result<Arc<dyn ObservationManagerInterface>, Thrown> {
        if self.transport().as_observation().is_none() {
            return Err(unsupported("Transport does not support observation"));
        }
        let manager = self.observation_manager.get_or_init(|| {
            self.factory.observation_manager(
                &self.factory,
                Weak::clone(&self.session),
                Arc::clone(self.transport()),
            )
        });
        Ok(Arc::clone(manager))
    }

    fn get_repository_manager(&self) -> Result<Arc<dyn RepositoryManagerInterface>, Thrown> {
        Err(unsupported(""))
    }

    fn get_version_manager(&self) -> Result<Arc<dyn VersionManagerInterface>, Thrown> {
        if self.transport().as_versioning().is_none() {
            return Err(unsupported("Transport does not support versioning"));
        }
        Ok(self
            .factory
            .version_manager(Arc::clone(&self.object_manager)))
    }

    fn get_accessible_workspace_names(&self) -> Result<Vec<String>, Thrown> {
        self.transport().get_accessible_workspace_names()
    }

    fn import_xml(
        &self,
        parent_abs_path: &str,
        uri: &str,
        uuid_behavior: i64,
    ) -> Result<(), Thrown> {
        ImportExport::import_xml(
            &self.get_session()?.get_node(parent_abs_path, -1)?,
            self.namespace_registry.as_ref(),
            uri,
            uuid_behavior,
        )
    }

    fn create_workspace(&self, name: &str, src_workspace: Option<&str>) -> Result<(), Thrown> {
        self.workspace_management()?
            .create_workspace(name, src_workspace)
    }

    fn delete_workspace(&self, name: &str) -> Result<(), Thrown> {
        self.workspace_management()?.delete_workspace(name)
    }
}
