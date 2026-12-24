//! Helpers of the tests: the mocks and the fixtures of upstream's test case.
//!
//! Upstream: jackalope/jackalope tests/Jackalope/TestCase.php

use std::any::type_name;
use std::collections::HashMap;
use std::fmt::Debug;
use std::ops::Deref;
use std::sync::{Arc, Mutex, Weak};

use php2rs_compatibility_tools::dom::{Document, LoadOptions, load_xml};
use php2rs_compatibility_tools::value::stream::Resource;
use php2rs_compatibility_tools::value::{PhpArray, Thrown, Value};
use php2rs_jackalope_jackalope::node_type::{NodeTypeData, NodeTypeManager, NodeTypeXmlConverter};
use php2rs_jackalope_jackalope::query::{Query, RawRow};
use php2rs_jackalope_jackalope::transport::{
    ObservationInterface, OptionalInterfaces, QueryInterface, TransportInterface, WritingInterface,
};
use php2rs_jackalope_jackalope::{Factory, FactoryInterface, ObjectManager, RawNode, repository};
use php2rs_phpcr_phpcr::mocks::{
    MockNamespaceRegistry, MockNodeType, MockNodeTypeManager, MockRepository, MockSession,
    MockUserTransaction, MockWorkspace,
};
use php2rs_phpcr_phpcr::observation::{EventFilterInterface, EventInterface};
use php2rs_phpcr_phpcr::{
    CredentialsInterface, ExceptionClass, Iter, OneOrMany, SessionInterface, items,
    repository_interface,
};

use crate::memory_transport::MemoryTransport;

const NODE_TYPES: &str = include_str!("data/nodetypes.xml");

/// PHP's list of strings.
pub fn strings(values: &[&str]) -> Vec<String> {
    values.iter().map(|value| (*value).to_owned()).collect()
}

/// `expectException(E::class)`: the exception, which must be an `E`.
#[track_caller]
pub fn throws<E: ExceptionClass>(result: Result<impl Debug, Thrown>) -> Thrown {
    let thrown = result.unwrap_err();
    assert!(
        E::is_class_of(&thrown),
        "{} expected, got {thrown:?}",
        type_name::<E>()
    );
    thrown
}

/// `expectExceptionMessage()`: the message has this text.
#[track_caller]
pub fn assert_message(thrown: &Thrown, text: &str) {
    let message = thrown.message.to_string_lossy();
    assert!(message.contains(text), "{message}");
}

/// `new Factory()`.
pub fn factory() -> Arc<dyn FactoryInterface> {
    Factory::new()
}

/// Whether both are the same object, `assertSame()`.
pub fn same<A: ?Sized, B: ?Sized>(a: &Arc<A>, b: &Arc<B>) -> bool {
    Arc::as_ptr(a).cast::<()>() == Arc::as_ptr(b).cast::<()>()
}

/// `DOMDocument::loadXML()`.
pub fn xml(source: &str) -> Document {
    load_xml(source.as_bytes(), LoadOptions::default())
        .unwrap()
        .document
        .unwrap()
}

/// The root node of `TestCase::$JSON`.
pub fn root_node() -> RawNode {
    let mut node = RawNode::new();
    node.set(":jcr:primaryType", "Name");
    node.set("jcr:primaryType", "rep:root");
    node.set_node("jcr:system", RawNode::new());
    node.set_node("tests_level1_access_base", RawNode::new());
    node
}

/// The filter and the session of a question for events.
type EventQuestion = (Arc<dyn EventFilterInterface>, Arc<dyn SessionInterface>);

/// `getTransportStub()`: gives the same data for each question, and counts
/// the calls.
#[derive(Debug, Default)]
pub struct StubTransport {
    pub namespaces: Vec<(String, String)>,
    pub descriptors: PhpArray,
    pub rows: Vec<RawRow>,
    /// Other data than [`root_node`] for some paths.
    pub nodes: HashMap<String, RawNode>,
    pub events: Mutex<Vec<Arc<dyn EventInterface>>>,
    /// The filter and the session of the last question for events.
    pub events_for: Mutex<Option<EventQuestion>>,
    pub calls: Mutex<Vec<String>>,
    /// For a test that needs `WritingInterface`.
    pub writing: MemoryTransport,
}

impl StubTransport {
    /// The calls of a method, with the arguments that a test asks for.
    pub fn calls(&self, method: &str) -> Vec<String> {
        let calls = self.calls.lock().unwrap();
        let start = format!("{method}(");
        calls
            .iter()
            .filter(|call| call.starts_with(&start))
            .cloned()
            .collect()
    }

    fn call(&self, method: &str, arguments: &str) {
        let call = format!("{method}({arguments})");
        self.calls.lock().unwrap().push(call);
    }
}

fn not_expected<T>(method: &str) -> Result<T, Thrown> {
    panic!("the stub has no answer for {method}()")
}

impl OptionalInterfaces for StubTransport {
    fn as_writing(&self) -> Option<&dyn WritingInterface> {
        Some(&self.writing)
    }

    fn as_query(&self) -> Option<&dyn QueryInterface> {
        Some(self)
    }

    fn as_observation(&self) -> Option<&dyn ObservationInterface> {
        Some(self)
    }
}

impl TransportInterface for StubTransport {
    fn get_repository_descriptors(&self) -> Result<PhpArray, Thrown> {
        self.call("getRepositoryDescriptors", "");
        Ok(self.descriptors.clone())
    }

    fn get_accessible_workspace_names(&self) -> Result<Vec<String>, Thrown> {
        Ok(Vec::new())
    }

    fn login(
        &self,
        credentials: Option<&Arc<dyn CredentialsInterface>>,
        workspace_name: Option<&str>,
    ) -> Result<String, Thrown> {
        let user = credentials.map(|credentials| format!("{credentials:?}"));
        self.call("login", &format!("{user:?}, {workspace_name:?}"));
        Ok("default".to_owned())
    }

    fn logout(&self) -> Result<(), Thrown> {
        self.call("logout", "");
        Ok(())
    }

    fn get_namespaces(&self) -> Result<Vec<(String, String)>, Thrown> {
        self.call("getNamespaces", "");
        Ok(self.namespaces.clone())
    }

    fn get_node(&self, path: &str) -> Result<RawNode, Thrown> {
        self.call("getNode", path);
        Ok(self.nodes.get(path).cloned().unwrap_or_else(root_node))
    }

    fn get_nodes(&self, _paths: &[String]) -> Result<Vec<(String, RawNode)>, Thrown> {
        // PHP gives empty data here. That is false for the object manager,
        // which then asks for the data of the node.
        Ok(vec![
            (
                "/jcr:root/tests_level1_access_base".to_owned(),
                self.get_node("/jcr:root/tests_level1_access_base")?,
            ),
            (
                "/jcr:root/jcr:system".to_owned(),
                self.get_node("/jcr:root/jcr:system")?,
            ),
        ])
    }

    fn get_nodes_by_identifier(
        &self,
        identifiers: &[String],
    ) -> Result<Vec<(String, RawNode)>, Thrown> {
        self.call("getNodesByIdentifier", &identifiers.join(","));
        Ok(identifiers
            .iter()
            .filter_map(|uuid| Some((format!("/{uuid}"), self.nodes.get(uuid)?.clone())))
            .collect())
    }

    fn get_property(&self, _path: &str) -> Result<RawNode, Thrown> {
        not_expected("getProperty")
    }

    fn get_node_by_identifier(&self, _uuid: &str) -> Result<RawNode, Thrown> {
        not_expected("getNodeByIdentifier")
    }

    fn get_node_path_for_identifier(
        &self,
        _uuid: &str,
        _workspace: Option<&str>,
    ) -> Result<String, Thrown> {
        Ok("/jcr:root/uuid/to/path".to_owned())
    }

    fn get_binary_stream(&self, _path: &str) -> Result<OneOrMany<Resource>, Thrown> {
        not_expected("getBinaryStream")
    }

    fn get_references(&self, _path: &str, _name: Option<&str>) -> Result<Vec<String>, Thrown> {
        Ok(Vec::new())
    }

    fn get_weak_references(&self, _path: &str, _name: Option<&str>) -> Result<Vec<String>, Thrown> {
        Ok(Vec::new())
    }

    fn set_node_type_manager(&self, _node_type_manager: Weak<NodeTypeManager>) {}

    fn get_node_types(&self, _node_types: &[String]) -> Result<Vec<NodeTypeData>, Thrown> {
        NodeTypeXmlConverter.get_node_types_from_xml(&xml(NODE_TYPES))
    }

    fn set_fetch_depth(&self, _depth: i64) {}

    fn get_fetch_depth(&self) -> i64 {
        0
    }

    fn set_auto_last_modified(&self, _auto_last_modified: bool) {}

    fn get_auto_last_modified(&self) -> bool {
        false
    }
}

impl QueryInterface for StubTransport {
    fn query(&self, query: &dyn Query) -> Result<Vec<RawRow>, Thrown> {
        self.call("query", &query.get_statement()?);
        Ok(self.rows.clone())
    }

    fn get_supported_query_languages(&self) -> Result<Vec<String>, Thrown> {
        Ok(Vec::new())
    }
}

impl ObservationInterface for StubTransport {
    fn get_events(
        &self,
        date: i64,
        filter: &Arc<dyn EventFilterInterface>,
        session: &Arc<dyn SessionInterface>,
    ) -> Result<Iter<Arc<dyn EventInterface>>, Thrown> {
        *self.events_for.lock().unwrap() = Some((Arc::clone(filter), Arc::clone(session)));
        self.call("getEvents", &date.to_string());
        Ok(items(self.events.lock().unwrap().clone()))
    }

    fn set_user_data(&self, _user_data: Option<&str>) -> Result<(), Thrown> {
        Ok(())
    }
}

/// `getRepositoryMock()`.
pub fn repository_mock() -> MockRepository {
    let mut mock = MockRepository::new();
    mock.expect_get_descriptor().returning(|key| match key {
        repository_interface::OPTION_TRANSACTIONS_SUPPORTED
        | repository::JACKALOPE_OPTION_STREAM_WRAPPER => Ok(Value::Bool(true)),
        repository_interface::OPTION_LOCKING_SUPPORTED => Ok(Value::Bool(false)),
        _ => Err(Thrown::new("Exception", format!("todo: {key}"), 0)),
    });
    mock
}

/// `getWorkspaceMock()`.
pub fn workspace_mock() -> MockWorkspace {
    let mut mock = MockWorkspace::new();
    mock.expect_get_transaction_manager().returning(|| {
        let mut transaction = MockUserTransaction::new();
        transaction.expect_in_transaction().returning(|| Ok(false));
        Ok(Arc::new(transaction))
    });
    mock
}

/// `getSessionMock()` with this workspace.
pub fn session_with(workspace: MockWorkspace) -> MockSession {
    let mut mock = MockSession::new();
    let workspace = Arc::new(workspace);
    mock.expect_get_workspace()
        .returning(move || Ok(Arc::clone(&workspace) as _));
    let repository = Arc::new(repository_mock());
    mock.expect_get_repository()
        .returning(move || Ok(Arc::clone(&repository) as _));
    mock.expect_get_namespace_uri()
        .returning(|_| Ok(String::new()));
    mock
}

/// `getSessionMock()`.
pub fn session_mock() -> MockSession {
    session_with(workspace_mock())
}

/// A workspace whose node types accept everything.
pub fn workspace_with_node_types() -> MockWorkspace {
    let mut workspace = workspace_mock();
    let manager = Arc::new(node_type_manager_mock());
    workspace
        .expect_get_node_type_manager()
        .returning(move || Ok(Arc::clone(&manager) as _));
    workspace
}

/// `getNodeTypeManagerMock(['getNodeType' => $ntMock])` with
/// `isNodeType => true`.
fn node_type_manager_mock() -> MockNodeTypeManager {
    let mut manager = MockNodeTypeManager::new();
    manager.expect_get_node_type().returning(|_| {
        let mut node_type = MockNodeType::new();
        node_type.expect_is_node_type().returning(|_| Ok(true));
        node_type
            .expect_can_set_property()
            .returning(|_, _| Ok(true));
        Ok(Arc::new(node_type))
    });
    manager
}

/// A session, an object manager and its transport, which a test must keep.
#[derive(Debug)]
pub struct Fixture {
    pub factory: Arc<dyn FactoryInterface>,
    pub session: Arc<dyn SessionInterface>,
    pub transport: Arc<StubTransport>,
    pub object_manager: Arc<ObjectManager>,
}

impl Fixture {
    pub fn new() -> Self {
        Self::with(StubTransport::default())
    }

    pub fn with(transport: StubTransport) -> Self {
        let factory = factory();
        let session: Arc<dyn SessionInterface> =
            Arc::new(session_with(workspace_with_node_types()));
        let transport = Arc::new(transport);
        let object_manager = ObjectManager::new(
            Arc::clone(&factory),
            Arc::clone(&transport) as _,
            Arc::downgrade(&session),
        );
        Self {
            factory,
            session,
            transport,
            object_manager,
        }
    }
}

/// A node type manager with the object manager that it needs.
#[derive(Debug)]
pub struct NodeTypes {
    pub manager: Arc<NodeTypeManager>,
    _fixture: Fixture,
}

impl Deref for NodeTypes {
    type Target = Arc<NodeTypeManager>;

    fn deref(&self) -> &Self::Target {
        &self.manager
    }
}

/// `getNodeTypeManager()`: the real manager with the node types of the
/// fixture.
pub fn node_type_manager() -> NodeTypes {
    let fixture = Fixture::new();
    let manager = NodeTypeManager::new(
        Arc::clone(&fixture.factory),
        Arc::downgrade(&fixture.object_manager),
        Arc::new(MockNamespaceRegistry::new()),
    );
    NodeTypes {
        manager,
        _fixture: fixture,
    }
}
