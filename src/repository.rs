//! Upstream: jackalope/jackalope src/Jackalope/Repository.php

use std::any::Any;
use std::sync::{Arc, Mutex, OnceLock, Weak};

use php2rs_compatibility_tools::value::{Key, PhpArray, Thrown, Value};
use php2rs_phpcr_phpcr::poison::IgnorePoison;
use php2rs_phpcr_phpcr::{
    CredentialsInterface, ExceptionClass, RepositoryException, RepositoryInterface,
    SessionInterface, SimpleCredentials, repository_interface,
};

use crate::session::OPTION_AUTO_LASTMODIFIED;
use crate::support::alive;
use crate::transport::TransportInterface;
use crate::{Factory, FactoryInterface, Session, binary_stream_wrapper};

/// The descriptor that tells whether a binary value is read from the backend
/// when the user reads its stream.
pub const JACKALOPE_OPTION_STREAM_WRAPPER: &str = "jackalope.option.stream_wrapper";

/// What Jackalope does not have. Each one is a descriptor with the value
/// true.
const NOT_IMPLEMENTED: [&str; 13] = [
    "jackalope.not_implemented.node.definition",
    "jackalope.not_implemented.node.set_primary_type",
    "jackalope.not_implemented.node.can_add_mixin",
    "jackalope.not_implemented.node_type.unregister",
    "jackalope.not_implemented.session.impersonate",
    "jackalope.not_implemented.session.set_namespace_prefix",
    "jackalope.not_implemented.version.version_labels",
    "jackalope.not_implemented.version.merge",
    "jackalope.not_implemented.version.configuration",
    "jackalope.not_implemented.version.activity",
    "jackalope.not_implemented.lock_token",
    "jackalope.not_implemented.get_lock",
    "jackalope.not_implemented.non_session_scoped_lock",
];

/// The descriptors that PHPCR specifies.
const STANDARD_DESCRIPTORS: &[&str] = &[
    repository_interface::SPEC_VERSION_DESC,
    repository_interface::SPEC_NAME_DESC,
    repository_interface::REP_VENDOR_DESC,
    repository_interface::REP_VENDOR_URL_DESC,
    repository_interface::REP_NAME_DESC,
    repository_interface::REP_VERSION_DESC,
    repository_interface::WRITE_SUPPORTED,
    repository_interface::IDENTIFIER_STABILITY,
    repository_interface::IDENTIFIER_STABILITY_METHOD_DURATION,
    repository_interface::IDENTIFIER_STABILITY_SAVE_DURATION,
    repository_interface::IDENTIFIER_STABILITY_SESSION_DURATION,
    repository_interface::IDENTIFIER_STABILITY_INDEFINITE_DURATION,
    repository_interface::OPTION_XML_EXPORT_SUPPORTED,
    repository_interface::OPTION_XML_IMPORT_SUPPORTED,
    repository_interface::OPTION_UNFILED_CONTENT_SUPPORTED,
    repository_interface::OPTION_VERSIONING_SUPPORTED,
    repository_interface::OPTION_SIMPLE_VERSIONING_SUPPORTED,
    repository_interface::OPTION_ACTIVITIES_SUPPORTED,
    repository_interface::OPTION_BASELINES_SUPPORTED,
    repository_interface::OPTION_ACCESS_CONTROL_SUPPORTED,
    repository_interface::OPTION_LOCKING_SUPPORTED,
    repository_interface::OPTION_OBSERVATION_SUPPORTED,
    repository_interface::OPTION_JOURNALED_OBSERVATION_SUPPORTED,
    repository_interface::OPTION_RETENTION_SUPPORTED,
    repository_interface::OPTION_LIFECYCLE_SUPPORTED,
    repository_interface::OPTION_TRANSACTIONS_SUPPORTED,
    repository_interface::OPTION_WORKSPACE_MANAGEMENT_SUPPORTED,
    repository_interface::OPTION_UPDATE_PRIMARY_NODETYPE_SUPPORTED,
    repository_interface::OPTION_UPDATE_MIXIN_NODETYPES_SUPPORTED,
    repository_interface::OPTION_SHAREABLE_NODES_SUPPORTED,
    repository_interface::OPTION_NODE_TYPE_MANAGEMENT_SUPPORTED,
    repository_interface::OPTION_NODE_AND_PROPERTY_WITH_SAME_NAME_SUPPORTED,
    repository_interface::NODE_TYPE_MANAGEMENT_INHERITANCE,
    repository_interface::NODE_TYPE_MANAGEMENT_INHERITANCE_MINIMAL,
    repository_interface::NODE_TYPE_MANAGEMENT_INHERITANCE_SINGLE,
    repository_interface::NODE_TYPE_MANAGEMENT_INHERITANCE_MULTIPLE,
    repository_interface::NODE_TYPE_MANAGEMENT_OVERRIDES_SUPPORTED,
    repository_interface::NODE_TYPE_MANAGEMENT_PRIMARY_ITEM_NAME_SUPPORTED,
    repository_interface::NODE_TYPE_MANAGEMENT_ORDERABLE_CHILD_NODES_SUPPORTED,
    repository_interface::NODE_TYPE_MANAGEMENT_RESIDUAL_DEFINITIONS_SUPPORTED,
    repository_interface::NODE_TYPE_MANAGEMENT_AUTOCREATED_DEFINITIONS_SUPPORTED,
    repository_interface::NODE_TYPE_MANAGEMENT_SAME_NAME_SIBLINGS_SUPPORTED,
    repository_interface::NODE_TYPE_MANAGEMENT_PROPERTY_TYPES,
    repository_interface::NODE_TYPE_MANAGEMENT_MULTIVALUED_PROPERTIES_SUPPORTED,
    repository_interface::NODE_TYPE_MANAGEMENT_MULTIPLE_BINARY_PROPERTIES_SUPPORTED,
    repository_interface::NODE_TYPE_MANAGEMENT_VALUE_CONSTRAINTS_SUPPORTED,
    repository_interface::NODE_TYPE_MANAGEMENT_UPDATE_IN_USE_SUPPORTED,
    repository_interface::QUERY_LANGUAGES,
    repository_interface::QUERY_STORED_QUERIES_SUPPORTED,
    repository_interface::QUERY_FULL_TEXT_SEARCH_SUPPORTED,
    repository_interface::QUERY_JOINS,
    repository_interface::QUERY_JOINS_NONE,
    repository_interface::QUERY_JOINS_INNER,
    repository_interface::QUERY_JOINS_INNER_OUTER,
    repository_interface::QUERY_CANCEL_SUPPORTED,
];

/// The options of a [`Repository`].
#[expect(clippy::struct_excessive_bools, reason = "the options of upstream")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RepositoryOptions {
    /// Whether to use the transactions of the transport.
    pub transactions: bool,
    /// Whether a binary value is read when the user reads its stream.
    pub stream_wrapper: bool,
    /// Whether each save changes `jcr:lastModified`.
    pub auto_last_modified: bool,
}

impl Default for RepositoryOptions {
    fn default() -> Self {
        Self {
            transactions: true,
            stream_wrapper: true,
            auto_last_modified: true,
        }
    }
}

/// The start of the work with a backend: it makes the sessions.
#[derive(Debug)]
pub struct Repository {
    this: Weak<Self>,
    factory: Arc<dyn FactoryInterface>,
    transport: Arc<dyn TransportInterface>,
    options: RepositoryOptions,
    descriptors: Mutex<Option<PhpArray>>,
}

impl Repository {
    /// Makes a repository. Without a factory it uses a [`Factory`].
    ///
    /// The first repository of the program decides whether the `jackalope`
    /// streams exist.
    pub fn new(
        factory: Option<Arc<dyn FactoryInterface>>,
        transport: Arc<dyn TransportInterface>,
        mut options: RepositoryOptions,
    ) -> Arc<Self> {
        static STREAM_WRAPPER: OnceLock<bool> = OnceLock::new();
        options.transactions = options.transactions && transport.as_transaction().is_some();
        STREAM_WRAPPER.get_or_init(|| {
            if options.stream_wrapper {
                binary_stream_wrapper::register();
            }
            options.stream_wrapper
        });
        let factory = factory.unwrap_or_else(|| Factory::new());
        Arc::new_cyclic(|this| Self {
            this: Weak::clone(this),
            factory,
            transport,
            options,
            descriptors: Mutex::default(),
        })
    }

    fn descriptors(&self) -> Result<PhpArray, Thrown> {
        let loaded = self.descriptors.lock().ignore_poison().clone();
        if let Some(descriptors) = loaded {
            return Ok(descriptors);
        }
        let own: PhpArray = NOT_IMPLEMENTED
            .iter()
            .map(|name| (Key::from(*name), Value::Bool(true)))
            .collect();
        let descriptors = PhpArray::merge(&[&own, &self.transport.get_repository_descriptors()?]);
        *self.descriptors.lock().ignore_poison() = Some(descriptors.clone());
        Ok(descriptors)
    }
}

impl RepositoryInterface for Repository {
    fn login(
        &self,
        credentials: Option<&Arc<dyn CredentialsInterface>>,
        workspace_name: Option<&str>,
    ) -> Result<Arc<dyn SessionInterface>, Thrown> {
        let workspace_name = self.transport.login(credentials, workspace_name)?;
        if matches!(workspace_name.as_str(), "" | "0") {
            return Err(RepositoryException::thrown(
                "Transport failed to login without telling why",
            ));
        }
        let credentials = credentials
            .map(|credentials| {
                let credentials: Arc<dyn Any + Send + Sync> = Arc::clone(credentials) as _;
                credentials.downcast::<SimpleCredentials>().map_err(|_| {
                    Thrown::new(
                        "TypeError",
                        "Jackalope\\Session::__construct(): Argument #4 ($credentials) must be of type ?PHPCR\\SimpleCredentials",
                        0,
                    )
                })
            })
            .transpose()?;
        let session = Session::new(
            &self.factory,
            alive(&self.this)?,
            &workspace_name,
            credentials,
            Arc::clone(&self.transport),
        );
        session.set_session_option(
            OPTION_AUTO_LASTMODIFIED,
            &Value::Bool(self.options.auto_last_modified),
        )?;
        if self.options.transactions {
            let transaction = self.factory.user_transaction(
                Arc::clone(&self.transport),
                Arc::clone(session.get_object_manager()),
            );
            session
                .get_own_workspace()
                .set_transaction_manager(transaction)?;
        }
        Ok(session)
    }

    fn get_descriptor_keys(&self) -> Result<Vec<String>, Thrown> {
        Ok(self
            .descriptors()?
            .keys()
            .map(|key| String::from_utf8_lossy(&key.bytes()).into_owned())
            .collect())
    }

    fn is_standard_descriptor(&self, key: &str) -> Result<bool, Thrown> {
        Ok(STANDARD_DESCRIPTORS.contains(&key))
    }

    fn get_descriptor(&self, key: &str) -> Result<Value, Thrown> {
        Ok(match key {
            JACKALOPE_OPTION_STREAM_WRAPPER => Value::Bool(self.options.stream_wrapper),
            repository_interface::OPTION_TRANSACTIONS_SUPPORTED => {
                Value::Bool(self.options.transactions)
            }
            repository_interface::OPTION_LIFECYCLE_SUPPORTED
            | repository_interface::OPTION_SHAREABLE_NODES_SUPPORTED
            | repository_interface::OPTION_RETENTION_SUPPORTED
            | repository_interface::OPTION_ACCESS_CONTROL_SUPPORTED => Value::Bool(false),
            key => self
                .descriptors()?
                .get(&Key::from(key))
                .cloned()
                .unwrap_or_default(),
        })
    }
}
