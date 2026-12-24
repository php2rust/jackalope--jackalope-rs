//! The values of the scenarios: how they look as text, as `show()` of
//! `oracle/recorders/jackalope.php` writes them, and the calls of their
//! methods.
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::datetime::DateTime;
use php2rs_compatibility_tools::value::numeric::var_export_float;
use php2rs_compatibility_tools::value::stream::{Resource, stream_get_contents};
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Thrown, Value};
use php2rs_jackalope_jackalope::{Repository, Session};
use php2rs_phpcr_phpcr::lock::{LockInfoInterface, LockInterface, LockManagerInterface};
use php2rs_phpcr_phpcr::node_type::{
    ItemDefinitionInterface, NodeTypeDefinitionInterface, NodeTypeInterface,
    NodeTypeManagerInterface, NodeTypeTemplateInterface,
};
use php2rs_phpcr_phpcr::observation::{
    EventFilterInterface, EventInterface, EventJournalInterface, ObservationManagerInterface,
};
use php2rs_phpcr_phpcr::query::{
    Prefetch, QueryInterface, QueryManagerInterface, QueryResultInterface, RowInterface,
};
use php2rs_phpcr_phpcr::transaction::UserTransactionInterface;
use php2rs_phpcr_phpcr::version::{
    MergeSource, VersionHistoryInterface, VersionInterface, VersionManagerInterface,
    VersionSelector,
};
use php2rs_phpcr_phpcr::{
    Filter, Item, ItemInterface, ItemVisitorInterface, Iter, NamespaceRegistryInterface,
    NodeInterface, OneOrMany, PropertyInterface, RepositoryInterface, SessionInterface,
    WorkspaceInterface, node_of, node_value, property_of,
};

/// The text of a value.
pub trait Show {
    fn show(&self) -> String;

    /// The text of a list of these values.
    fn show_list(list: &[Self]) -> String
    where
        Self: Sized,
    {
        let texts: Vec<_> = list.iter().map(Show::show).collect();
        format!("[{}]", texts.join(", "))
    }
}

/// The texts of arguments.
pub fn show_all(values: &[&dyn Show]) -> String {
    let texts: Vec<_> = values.iter().map(Show::show).collect();
    texts.join(", ")
}

impl<T: Show + ?Sized> Show for &T {
    fn show(&self) -> String {
        (**self).show()
    }
}

impl<T: Show> Show for [T] {
    fn show(&self) -> String {
        T::show_list(self)
    }
}

impl<T: Show> Show for Vec<T> {
    fn show(&self) -> String {
        T::show_list(self)
    }
}

/// An entry of an array with names as keys.
impl<T: Show> Show for (String, T) {
    fn show(&self) -> String {
        format!("{}: {}", self.0, self.1.show())
    }

    fn show_list(list: &[Self]) -> String {
        if list.is_empty() {
            return "[]".to_owned();
        }
        let texts: Vec<_> = list.iter().map(Show::show).collect();
        format!("{{{}}}", texts.join(", "))
    }
}

impl<T: Show> Show for Option<T> {
    fn show(&self) -> String {
        self.as_ref().map_or_else(|| "null".to_owned(), T::show)
    }
}

impl<T: Show> Show for OneOrMany<T> {
    fn show(&self) -> String {
        match self {
            Self::One(value) => value.show(),
            Self::Many(values) => values.show(),
        }
    }
}

impl Show for () {
    fn show(&self) -> String {
        "null".to_owned()
    }
}

impl Show for bool {
    fn show(&self) -> String {
        self.to_string()
    }
}

impl Show for i64 {
    fn show(&self) -> String {
        self.to_string()
    }
}

impl Show for f64 {
    fn show(&self) -> String {
        var_export_float(*self)
    }
}

impl Show for str {
    fn show(&self) -> String {
        serde_json::to_string(self).unwrap()
    }
}

impl Show for String {
    fn show(&self) -> String {
        self.as_str().show()
    }
}

impl Show for PhpString {
    fn show(&self) -> String {
        self.to_string_lossy().show()
    }
}

impl Show for Resource {
    fn show(&self) -> String {
        let bytes = stream_get_contents(self, None, 0).unwrap().unwrap();
        format!("Stream({})", bytes.show())
    }
}

fn key_text(key: &Key) -> String {
    match key {
        Key::Int(key) => key.to_string(),
        Key::Str(key) => key.to_string_lossy().into_owned(),
    }
}

impl Show for PhpArray {
    fn show(&self) -> String {
        if self.keys().all(|key| matches!(key, Key::Int(_))) {
            return self.values().cloned().collect::<Vec<_>>().show();
        }
        let entries = self.iter();
        entries
            .map(|(key, value)| (key_text(key), value.clone()))
            .collect::<Vec<_>>()
            .show()
    }
}

impl Show for Value {
    fn show(&self) -> String {
        if let Some(node) = node_of(self) {
            return node.show();
        }
        if let Some(property) = property_of(self) {
            return property.show();
        }
        match self {
            Self::Null => "null".to_owned(),
            Self::Bool(value) => value.show(),
            Self::Int(value) => value.show(),
            Self::Float(value) => value.show(),
            Self::String(value) => value.show(),
            Self::Array(value) => value.show(),
            Self::Resource(value) => value.show(),
            Self::Object(date) => {
                let date = date.downcast_ref::<DateTime>().unwrap();
                format!("Date({})", date.format("Y-m-d\\TH:i:s.vP"))
            }
        }
    }
}

fn item(class: &str, item: &dyn ItemInterface) -> String {
    let path = item.get_path();
    let path = path.unwrap_or_else(|thrown| format!("!{}", thrown.class));
    format!("{class}({path})")
}

macro_rules! show {
    ($($type:ty: |$value:ident| $text:expr;)*) => {
        $(impl Show for Arc<$type> {
            fn show(&self) -> String {
                let $value = self;
                $text
            }
        })*
    };
}

show! {
    dyn NodeInterface: |node| item("Node", node.as_ref());
    dyn VersionInterface: |node| item("Node", node.as_ref());
    dyn VersionHistoryInterface: |node| item("Node", node.as_ref());
    dyn PropertyInterface: |property| item("Property", property.as_ref());
    dyn NodeTypeInterface: |node_type| {
        format!("NodeType({})", node_type.get_name().unwrap_or_default())
    };
    dyn NodeTypeTemplateInterface: |node_type| {
        format!("NodeType({})", node_type.get_name().unwrap_or_default())
    };
    dyn LockInterface: |lock| {
        format!("Lock({})", lock.get_lock_token().unwrap().unwrap_or_default())
    };
    dyn QueryInterface: |query| format!("Query({})", query.get_statement().unwrap());
    dyn RowInterface: |row| format!("Row({})", row.get_values().unwrap().show());
    dyn EventInterface: |event| {
        let parts = show_all(&[
            &event.get_type().unwrap(),
            &event.get_path().unwrap(),
            &event.get_user_id().unwrap(),
            &event.get_identifier().unwrap(),
            &event.get_info().unwrap(),
            &event.get_user_data().unwrap(),
            &event.get_date().unwrap(),
        ]);
        format!("Event([{parts}])")
    };
}

impl Show for Item {
    fn show(&self) -> String {
        match self {
            Self::Node(node) => node.show(),
            Self::Property(property) => property.show(),
        }
    }
}

/// The text of a definition of a child node or of a property.
fn definition(definition: &dyn ItemDefinitionInterface) -> String {
    format!("Definition({})", definition.get_name().unwrap_or_default())
}

/// A text that is ready.
struct Ready(String);

impl Show for Ready {
    fn show(&self) -> String {
        self.0.clone()
    }
}

/// A variable of a scenario.
#[derive(Clone)]
pub enum Object {
    Repository(Arc<Repository>),
    Session(Arc<Session>),
    Workspace(Arc<dyn WorkspaceInterface>),
    Node(Arc<dyn NodeInterface>),
    Property(Arc<dyn PropertyInterface>),
    Version(Arc<dyn VersionInterface>),
    History(Arc<dyn VersionHistoryInterface>),
    Versions(Arc<dyn VersionManagerInterface>),
    Locks(Arc<dyn LockManagerInterface>),
    Lock(Arc<dyn LockInterface>),
    LockInfo(Arc<dyn LockInfoInterface>),
    Transactions(Arc<dyn UserTransactionInterface>),
    Queries(Arc<dyn QueryManagerInterface>),
    Query(Arc<dyn QueryInterface>),
    QueryResult(Arc<dyn QueryResultInterface>),
    Row(Arc<dyn RowInterface>),
    Rows(Vec<Arc<dyn RowInterface>>),
    Observation(Arc<dyn ObservationManagerInterface>),
    Filter(Arc<dyn EventFilterInterface>),
    Journal(Arc<dyn EventJournalInterface>),
    Event(Arc<dyn EventInterface>),
    Namespaces(Arc<dyn NamespaceRegistryInterface>),
    NodeTypes(Arc<dyn NodeTypeManagerInterface>),
    NodeType(Arc<dyn NodeTypeInterface>),
    Template(Arc<dyn NodeTypeTemplateInterface>),
    Stream(Resource),
    Text(String),
}

/// The answer of a call: its text, and the object for a variable.
pub struct Answer {
    pub text: String,
    pub object: Option<Object>,
}

type Called = Result<Answer, Thrown>;

#[expect(clippy::unnecessary_wraps, reason = "the end of each method")]
fn answer(value: &(impl Show + ?Sized)) -> Called {
    Ok(Answer {
        text: value.show(),
        object: None,
    })
}

#[expect(clippy::unnecessary_wraps, reason = "the end of each method")]
fn object(object: Object) -> Called {
    Ok(Answer {
        text: object.show(),
        object: Some(object),
    })
}

/// The answer of a method that gives its own object.
fn fluent(target: &Object) -> Called {
    object(target.clone())
}

fn optional<T>(value: Option<T>, variant: impl FnOnce(T) -> Object) -> Called {
    value.map_or_else(|| answer(&()), |value| object(variant(value)))
}

fn list<T: Show>(values: Iter<T>) -> Called {
    answer(&values.collect::<Result<Vec<_>, _>>()?)
}

impl Show for Object {
    fn show(&self) -> String {
        match self {
            Self::Node(value) => value.show(),
            Self::Property(value) => value.show(),
            Self::Version(value) => value.show(),
            Self::History(value) => value.show(),
            Self::Lock(value) => value.show(),
            Self::Query(value) => value.show(),
            Self::Row(value) => value.show(),
            Self::Rows(value) => value.show(),
            Self::Event(value) => value.show(),
            Self::NodeType(value) => value.show(),
            Self::Template(value) => value.show(),
            Self::Stream(value) => value.show(),
            Self::Text(value) => value.show(),
            _ => "Object".to_owned(),
        }
    }
}

/// An argument of a call.
#[derive(Clone)]
pub enum Argument {
    Value(Value),
    Object(Object),
    List(Vec<Self>),
}

impl Argument {
    pub fn value(&self) -> Value {
        match self {
            Self::Value(value) => value.clone(),
            Self::Object(Object::Node(node)) => node_value(Arc::clone(node)),
            Self::Object(Object::Stream(stream)) => Value::Resource(stream.clone()),
            Self::Object(Object::Text(text)) => Value::from(text.as_str()),
            Self::Object(_) => panic!("no value of PHPCR"),
            Self::List(list) => Value::Array(PhpArray::list(list.iter().map(Self::value))),
        }
    }

    fn text(&self) -> Option<String> {
        match self.value() {
            Value::Null => None,
            Value::String(text) => Some(text.to_string_lossy().into_owned()),
            value => panic!("{value:?} is not a text"),
        }
    }

    fn texts(&self) -> Vec<String> {
        match self {
            Self::List(list) => list.iter().map(|text| text.text().unwrap()).collect(),
            _ => panic!("not a list"),
        }
    }

    fn filter(&self) -> Option<Filter> {
        match self {
            Self::List(_) => Some(Filter::Names(self.texts())),
            _ => self.text().map(Filter::Pattern),
        }
    }
}

/// The arguments of a call.
pub struct Arguments(pub Vec<Argument>);

impl Arguments {
    fn get(&self, index: usize) -> Option<&Argument> {
        self.0.get(index)
    }

    pub fn text(&self, index: usize) -> String {
        self.optional_text(index).unwrap()
    }

    pub fn optional_text(&self, index: usize) -> Option<String> {
        self.get(index).and_then(Argument::text)
    }

    pub fn texts(&self, index: usize) -> Vec<String> {
        self.0[index].texts()
    }

    pub fn value(&self, index: usize) -> Value {
        self.0[index].value()
    }

    pub fn optional_int(&self, index: usize) -> Option<i64> {
        self.get(index).and_then(|argument| match argument.value() {
            Value::Null => None,
            Value::Int(value) => Some(value),
            value => panic!("{value:?} is not a number"),
        })
    }

    pub fn int(&self, index: usize) -> i64 {
        self.optional_int(index).unwrap()
    }

    fn flag(&self, index: usize) -> bool {
        self.get(index)
            .is_some_and(|argument| match argument.value() {
                Value::Bool(value) => value,
                value => panic!("{value:?} is not a bool"),
            })
    }

    fn filter(&self, index: usize) -> Option<Filter> {
        self.get(index).and_then(Argument::filter)
    }

    fn object(&self, index: usize) -> &Object {
        match &self.0[index] {
            Argument::Object(object) => object,
            _ => panic!("not an object"),
        }
    }

    fn node(&self, index: usize) -> &Arc<dyn NodeInterface> {
        match self.object(index) {
            Object::Node(node) => node,
            _ => panic!("not a node"),
        }
    }

    fn version(&self, index: usize) -> &Arc<dyn VersionInterface> {
        match self.object(index) {
            Object::Version(version) => version,
            _ => panic!("not a version"),
        }
    }

    fn stream(&self, index: usize) -> &Resource {
        match self.object(index) {
            Object::Stream(stream) => stream,
            _ => panic!("not a stream"),
        }
    }
}

/// `PathVisitor`: visits the items and lists their paths.
#[derive(Debug, Default)]
struct PathVisitor(Vec<String>);

impl ItemVisitorInterface for PathVisitor {
    fn visit(&mut self, item: &Item) -> Result<(), Thrown> {
        self.0.push(item.as_item().get_path()?);
        Ok(())
    }
}

/// Calls the method of the object that a step names.
#[expect(clippy::too_many_lines, reason = "one arm for each class")]
pub fn call(target: &Object, method: &str, args: &Arguments) -> Called {
    match target {
        Object::Repository(target) => match method {
            "getDescriptorKeys" => answer(&target.get_descriptor_keys()?),
            "getDescriptor" => answer(&target.get_descriptor(&args.text(0))?),
            "isStandardDescriptor" => answer(&target.is_standard_descriptor(&args.text(0))?),
            _ => unknown(method),
        },
        Object::Session(target) => session(target, method, args),
        Object::Workspace(target) => workspace(target.as_ref(), method, args),
        Object::Node(target) => node(target, method, args),
        Object::Property(target) => property(target, method, args),
        Object::Version(target) => version(target, method, args),
        Object::History(target) => history(target.as_ref(), method, args),
        Object::Versions(target) => versions(target.as_ref(), method, args),
        Object::Locks(target) => locks(target.as_ref(), method, args),
        Object::Lock(target) => match method {
            "getLockOwner" => answer(&target.get_lock_owner()?),
            "isDeep" => answer(&target.is_deep()?),
            "getNode" => answer(&target.get_node()?),
            "getLockToken" => answer(&target.get_lock_token()?),
            "isLive" => answer(&target.is_live()?),
            "isSessionScoped" => answer(&target.is_session_scoped()?),
            "isLockOwningSession" => answer(&target.is_lock_owning_session()?),
            "refresh" => answer(&target.refresh()?),
            _ => unknown(method),
        },
        Object::LockInfo(info) => {
            match method {
                "setIsDeep" => info.set_is_deep(args.flag(0)),
                "setIsSessionScoped" => info.set_is_session_scoped(args.flag(0)),
                "setOwnerInfo" => info.set_owner_info(&args.text(0)),
                "setTimeoutHint" => info.set_timeout_hint(args.int(0)),
                _ => return unknown(method),
            }
            fluent(target)
        }
        Object::Transactions(target) => match method {
            "inTransaction" => answer(&target.in_transaction()?),
            "begin" => answer(&target.begin()?),
            "commit" => answer(&target.commit()?),
            "rollback" => answer(&target.rollback()?),
            "setTransactionTimeout" => answer(&target.set_transaction_timeout(args.int(0))?),
            _ => unknown(method),
        },
        Object::Queries(target) => match method {
            "getSupportedQueryLanguages" => answer(&target.get_supported_query_languages()?),
            "createQuery" => object(Object::Query(
                target.create_query(&args.text(0), &args.text(1))?,
            )),
            "getQuery" => object(Object::Query(target.get_query(args.node(0))?)),
            _ => unknown(method),
        },
        Object::Query(target) => query(target.as_ref(), method, args),
        Object::QueryResult(target) => match method {
            "getColumnNames" => answer(&target.get_column_names()?),
            "getSelectorNames" => answer(&target.get_selector_names()?),
            "getNodes" if args.flag(0) => list(target.get_nodes(Prefetch::All)?),
            "getNodes" => list(target.get_nodes(Prefetch::None)?),
            "getRows" => object(Object::Rows(target.get_rows()?.collect::<Result<_, _>>()?)),
            "iterate" => list(target.get_iterator()?),
            _ => unknown(method),
        },
        Object::Row(target) => {
            let selector = args.optional_text(0);
            match method {
                "getValues" => answer(&target.get_values()?),
                "getValue" => answer(&target.get_value(&args.text(0))?),
                "getPath" => answer(&target.get_path(selector.as_deref())?),
                "getNode" => answer(&target.get_node(selector.as_deref())?),
                "getScore" => answer(&target.get_score(selector.as_deref())?),
                "iterate" => list(target.get_iterator()?),
                _ => unknown(method),
            }
        }
        Object::Rows(rows) => {
            let index: usize = method.parse().unwrap();
            object(Object::Row(Arc::clone(&rows[index])))
        }
        Object::Observation(target) => match method {
            "setUserData" => answer(&target.set_user_data(&args.text(0))?),
            "getRegisteredEventListeners" => target
                .get_registered_event_listeners()
                .and_then(|_| unknown(method)),
            "createEventFilter" => object(Object::Filter(target.create_event_filter()?)),
            "getEventJournal" => {
                let Object::Filter(filter) = args.object(0) else {
                    panic!("not a filter");
                };
                let journal = target.get_event_journal(Some(filter))?;
                object(Object::Journal(journal.unwrap()))
            }
            _ => unknown(method),
        },
        Object::Filter(filter) => {
            match method {
                "setEventTypes" => filter.set_event_types(args.int(0)),
                "setNodeTypes" => filter.set_node_types(&args.texts(0)),
                "setAbsPath" => filter.set_abs_path(&args.text(0)),
                "setIsDeep" => filter.set_is_deep(args.flag(0)),
                "setNoLocal" => filter.set_no_local(args.flag(0)),
                "getNoLocal" => return answer(&filter.get_no_local()),
                _ => return unknown(method),
            }
            fluent(target)
        }
        Object::Journal(target) => match method {
            "valid" => answer(&target.valid()?),
            "current" => optional(target.current()?, Object::Event),
            "key" => answer(&target.key()?),
            "next" => answer(&target.next()?),
            "skipTo" => answer(&target.skip_to(args.int(0))?),
            "seek" => answer(&target.seek(args.int(0))?),
            "iterate" => {
                let mut events = Vec::new();
                target.rewind()?;
                while target.valid()? {
                    events.push(target.current()?.unwrap());
                    target.next()?;
                }
                answer(&events)
            }
            _ => unknown(method),
        },
        Object::Event(target) => match method {
            "getPrimaryNodeType" => answer(&target.get_primary_node_type()?),
            "getMixinNodeTypes" => answer(&target.get_mixin_node_types()?),
            "getPropertyType" => answer(&target.get_property_type()?),
            _ => unknown(method),
        },
        Object::Namespaces(target) => match method {
            "getPrefixes" => answer(&target.get_prefixes()?),
            "getURIs" => answer(&target.get_uris()?),
            "getPrefix" => answer(&target.get_prefix(&args.text(0))?),
            "getURI" => answer(&target.get_uri(&args.text(0))?),
            "registerNamespace" => {
                answer(&target.register_namespace(&args.text(0), &args.text(1))?)
            }
            "unregisterNamespaceByURI" => {
                answer(&target.unregister_namespace_by_uri(&args.text(0))?)
            }
            "iterate" => list(target.get_iterator()?),
            _ => unknown(method),
        },
        Object::NodeTypes(target) => node_types(target.as_ref(), method, args),
        Object::NodeType(target) => node_type(target.as_ref(), method, args),
        Object::Template(target) => {
            match method {
                "setName" => target.set_name(&args.text(0)),
                "setMixin" => target.set_mixin(args.flag(0)),
                "setDeclaredSuperTypeNames" => {
                    target.set_declared_super_type_names(&args.texts(0));
                }
                _ => return unknown(method),
            }
            answer(&())
        }
        Object::Stream(stream) => {
            let bytes = stream_get_contents(stream, None, 0)?;
            answer(&bytes)
        }
        Object::Text(_) => unknown(method),
    }
}

fn unknown(method: &str) -> Called {
    panic!("the scenarios have no method {method}()")
}

fn session(target: &Arc<Session>, method: &str, args: &Arguments) -> Called {
    let path = || args.text(0);
    match method {
        "getRootNode" => object(Object::Node(target.get_root_node()?)),
        "getUserID" => answer(&target.get_user_id()?),
        "getAttributeNames" => answer(&target.get_attribute_names()?),
        "getAttribute" => answer(&target.get_attribute(&path())?),
        "isLive" => answer(&target.is_live()?),
        "hasPendingChanges" => answer(&target.has_pending_changes()?),
        "getNamespacePrefixes" => answer(&target.get_namespace_prefixes()?),
        "getNamespaceURI" => answer(&target.get_namespace_uri(&path())?),
        "getNamespacePrefix" => answer(&target.get_namespace_prefix(&path())?),
        "setNamespacePrefix" => answer(&target.set_namespace_prefix(&path(), &args.text(1))?),
        "getSessionOption" => answer(&target.get_session_option(&path())?),
        "setSessionOption" => answer(&target.set_session_option(&path(), &args.value(1))?),
        "hasPermission" => answer(&target.has_permission(&path(), &args.text(1))?),
        "checkPermission" => answer(&target.check_permission(&path(), &args.text(1))?),
        "getAccessControlManager" => target
            .get_access_control_manager()
            .and_then(|_| unknown(method)),
        "getRetentionManager" => target.get_retention_manager().and_then(|_| unknown(method)),
        "logout" => answer(&target.logout()?),
        "getNode" => object(Object::Node(
            target.get_node(&path(), args.optional_int(1).unwrap_or(-1))?,
        )),
        "getItem" => answer(&target.get_item(&path())?),
        "getNodes" => list(target.get_nodes(&args.texts(0))?),
        "getProperty" => object(Object::Property(target.get_property(&path())?)),
        "getProperties" => list(target.get_properties(&args.texts(0))?),
        "itemExists" => answer(&target.item_exists(&path())?),
        "nodeExists" => answer(&target.node_exists(&path())?),
        "propertyExists" => answer(&target.property_exists(&path())?),
        "getNodeByIdentifier" => answer(&target.get_node_by_identifier(&path())?),
        "getNodesByIdentifier" => list(target.get_nodes_by_identifier(&args.texts(0))?),
        "move" => answer(&target.r#move(&path(), &args.text(1))?),
        "removeItem" => answer(&target.remove_item(&path())?),
        "save" => answer(&target.save()?),
        "refresh" => answer(&target.refresh(args.flag(0))?),
        "exportSystemView" => answer(&target.export_system_view(
            &path(),
            args.stream(1),
            args.flag(2),
            args.flag(3),
        )?),
        "exportDocumentView" => answer(&target.export_document_view(
            &path(),
            args.stream(1),
            args.flag(2),
            args.flag(3),
        )?),
        "importXML" => answer(&target.import_xml(&path(), &args.text(1), args.int(2))?),
        _ => unknown(method),
    }
}

fn workspace(target: &dyn WorkspaceInterface, method: &str, args: &Arguments) -> Called {
    match method {
        "getName" => answer(&target.get_name()?),
        "getAccessibleWorkspaceNames" => answer(&target.get_accessible_workspace_names()?),
        "copy" => answer(&target.copy(
            &args.text(0),
            &args.text(1),
            args.optional_text(2).as_deref(),
        )?),
        "move" => answer(&target.r#move(&args.text(0), &args.text(1))?),
        "removeItem" => answer(&target.remove_item(&args.text(0))?),
        "cloneFrom" => {
            answer(&target.clone_from(&args.text(0), &args.text(1), &args.text(2), args.flag(3))?)
        }
        "createWorkspace" => {
            answer(&target.create_workspace(&args.text(0), args.optional_text(1).as_deref())?)
        }
        "deleteWorkspace" => answer(&target.delete_workspace(&args.text(0))?),
        "importXML" => answer(&target.import_xml(&args.text(0), &args.text(1), args.int(2))?),
        "getRepositoryManager" => target
            .get_repository_manager()
            .and_then(|_| unknown(method)),
        "getNamespaceRegistry" => object(Object::Namespaces(target.get_namespace_registry()?)),
        "getNodeTypeManager" => object(Object::NodeTypes(target.get_node_type_manager()?)),
        "getVersionManager" => object(Object::Versions(target.get_version_manager()?)),
        "getLockManager" => object(Object::Locks(target.get_lock_manager()?)),
        "getTransactionManager" => object(Object::Transactions(target.get_transaction_manager()?)),
        "getQueryManager" => object(Object::Queries(target.get_query_manager()?)),
        "getObservationManager" => object(Object::Observation(target.get_observation_manager()?)),
        _ => unknown(method),
    }
}

/// The methods of a node and of a property.
fn item_method(target: &dyn ItemInterface, method: &str, args: &Arguments) -> Called {
    match method {
        "getPath" => answer(&target.get_path()?),
        "getName" => answer(&target.get_name()?),
        "getDepth" => answer(&target.get_depth()?),
        "getParent" => answer(&target.get_parent()?),
        "getAncestor" => answer(&target.get_ancestor(args.int(0))?),
        "isNode" => answer(&target.is_node()),
        "isNew" => answer(&target.is_new()?),
        "isModified" => answer(&target.is_modified()?),
        "isSame" => answer(&target.is_same(&Item::Node(Arc::clone(args.node(0))))?),
        "accept" => {
            let mut visitor = PathVisitor::default();
            target.accept(&mut visitor)?;
            answer(&visitor.0)
        }
        "revert" => answer(&target.revert()?),
        "remove" => answer(&target.remove()?),
        _ => unknown(method),
    }
}

fn node(target: &Arc<dyn NodeInterface>, method: &str, args: &Arguments) -> Called {
    let name = args.0.first().and_then(|argument| match argument {
        Argument::List(_) | Argument::Object(Object::Node(_)) => None,
        argument => match argument.value() {
            Value::String(text) => Some(text.to_string_lossy().into_owned()),
            _ => None,
        },
    });
    let text = || name.clone().unwrap();
    match method {
        "addNode" => object(Object::Node(
            target.add_node(&text(), args.optional_text(1).as_deref())?,
        )),
        "addNodeAutoNamed" => object(Object::Node(
            target.add_node_auto_named(name.as_deref(), args.optional_text(1).as_deref())?,
        )),
        "setProperty" => {
            let value = args.value(1);
            let property = target.set_property(&text(), &value, args.optional_int(2))?;
            if value == Value::Null {
                return answer(&());
            }
            object(Object::Property(property))
        }
        "getIndex" => answer(&target.get_index()?),
        "getIdentifier" => object(Object::Text(target.get_identifier()?)),
        "getPrimaryNodeType" => answer(&target.get_primary_node_type()?),
        "getMixinNodeTypes" => answer(&target.get_mixin_node_types()?),
        "isNodeType" => answer(&target.is_node_type(&text())?),
        "hasNodes" => answer(&target.has_nodes()?),
        "hasNode" => answer(&target.has_node(&text())?),
        "hasProperties" => answer(&target.has_properties()?),
        "hasProperty" => answer(&target.has_property(&text())?),
        "getNode" => object(Object::Node(target.get_node(&text())?)),
        "getNodes" => list(target.get_nodes(args.filter(0).as_ref(), args.filter(1).as_ref())?),
        "getNodeNames" => {
            list(target.get_node_names(args.filter(0).as_ref(), args.filter(1).as_ref())?)
        }
        "getProperty" => object(Object::Property(target.get_property(&text())?)),
        "getPropertyValue" => answer(&target.get_property_value(&text(), args.optional_int(1))?),
        "getPropertyValueWithDefault" => {
            answer(&target.get_property_value_with_default(&text(), &args.value(1))?)
        }
        "getProperties" => list(target.get_properties(args.filter(0).as_ref())?),
        "getPropertiesValues" => {
            let dereference = args.0.len() < 2 || args.flag(1);
            answer(&target.get_properties_values(args.filter(0).as_ref(), dereference)?)
        }
        "getPrimaryItem" => answer(&target.get_primary_item()?),
        "getDefinition" => answer(&Ready(definition(target.get_definition()?.as_ref()))),
        "getSharedSet" => list(target.get_shared_set()?),
        "removeShare" => answer(&target.remove_share()?),
        "removeSharedSet" => answer(&target.remove_shared_set()?),
        "followLifecycleTransition" => answer(&target.follow_lifecycle_transition(&text())?),
        "getAllowedLifecycleTransitions" => answer(&target.get_allowed_lifecycle_transitions()?),
        "getCorrespondingNodePath" => answer(&target.get_corresponding_node_path(&text())?),
        "update" => answer(&target.update(&text())?),
        "isLocked" => answer(&target.is_locked()?),
        "isCheckedOut" => answer(&target.is_checked_out()?),
        "iterate" => list(target.get_iterator()?),
        "getReferences" => list(target.get_references(name.as_deref())?),
        "getWeakReferences" => list(target.get_weak_references(name.as_deref())?),
        "canAddMixin" => answer(&target.can_add_mixin(&text())?),
        "addMixin" => answer(&target.add_mixin(&text())?),
        "removeMixin" => answer(&target.remove_mixin(&text())?),
        "setMixins" => answer(&target.set_mixins(&args.texts(0))?),
        "setPrimaryType" => answer(&target.set_primary_type(&text())?),
        "orderBefore" => answer(&target.order_before(&text(), args.optional_text(1).as_deref())?),
        "rename" => answer(&target.rename(&text())?),
        _ => item_method(target.as_ref(), method, args),
    }
}

fn property(target: &Arc<dyn PropertyInterface>, method: &str, args: &Arguments) -> Called {
    match method {
        "getType" => answer(&target.get_type()?),
        "isMultiple" => answer(&target.is_multiple()?),
        "getValue" => answer(&target.get_value()?),
        "getString" => answer(&target.get_string()?),
        "getLong" => answer(&target.get_long()?),
        "getDouble" => answer(&target.get_double()?),
        "getDecimal" => answer(&target.get_decimal()?),
        "getBoolean" => answer(&target.get_boolean()?),
        "getDate" => answer(&target.get_date()?),
        "getBinary" => answer(&target.get_binary()?),
        "getNode" => answer(&target.get_node()?),
        "getProperty" => answer(&target.get_property()?),
        "getLength" => answer(&target.get_length()?),
        "getDefinition" => answer(&Ready(definition(target.get_definition()?.as_ref()))),
        "iterate" => list(target.get_iterator()?),
        "setValue" => answer(&target.set_value(&args.value(0), args.optional_int(1))?),
        "addValue" => answer(&target.add_value(&args.value(0))?),
        _ => item_method(target.as_ref(), method, args),
    }
}

fn version(target: &Arc<dyn VersionInterface>, method: &str, args: &Arguments) -> Called {
    match method {
        "getContainingHistory" => answer(&target.get_containing_history()?),
        "getCreated" => answer(&target.get_created()?),
        "getLinearSuccessor" => answer(&target.get_linear_successor()?),
        "getSuccessors" => answer(&target.get_successors()?),
        "getLinearPredecessor" => answer(&target.get_linear_predecessor()?),
        "getPredecessors" => answer(&target.get_predecessors()?),
        "getFrozenNode" => object(Object::Node(target.get_frozen_node()?)),
        _ => node(&(Arc::clone(target) as _), method, args),
    }
}

fn history(target: &dyn VersionHistoryInterface, method: &str, args: &Arguments) -> Called {
    let name = || args.text(0);
    let version = args.0.get(1).map(|_| args.0.len());
    match method {
        "getVersionableIdentifier" => answer(&target.get_versionable_identifier()?),
        "getRootVersion" => answer(&target.get_root_version()?),
        "getAllVersions" => list(target.get_all_versions()?),
        "getAllLinearVersions" => list(target.get_all_linear_versions()?),
        "getAllFrozenNodes" => list(target.get_all_frozen_nodes()?),
        "getAllLinearFrozenNodes" => list(target.get_all_linear_frozen_nodes()?),
        "getVersion" => answer(&target.get_version(&name())?),
        "getVersionByLabel" => answer(&target.get_version_by_label(&name())?),
        "addVersionLabel" => {
            answer(&target.add_version_label(&name(), &args.text(1), args.flag(2))?)
        }
        "removeVersionLabel" => answer(&target.remove_version_label(&name())?),
        "hasVersionLabel" => {
            answer(&target.has_version_label(&name(), version.map(|_| args.version(1)))?)
        }
        "getVersionLabels" => {
            let version = (!args.0.is_empty()).then(|| args.version(0));
            answer(&target.get_version_labels(version)?)
        }
        "removeVersion" => answer(&target.remove_version(&name())?),
        _ => unknown(method),
    }
}

fn versions(target: &dyn VersionManagerInterface, method: &str, args: &Arguments) -> Called {
    let path = || args.text(0);
    match method {
        "isCheckedOut" => answer(&target.is_checked_out(&path())?),
        "checkin" => object(Object::Version(target.checkin(&path())?)),
        "checkout" => answer(&target.checkout(&path())?),
        "checkpoint" => object(Object::Version(target.checkpoint(&path())?)),
        "getVersionHistory" => object(Object::History(target.get_version_history(&path())?)),
        "getBaseVersion" => object(Object::Version(target.get_base_version(&path())?)),
        "removeVersionHistory" => answer(&target.remove_version_history(&path())?),
        "restore" => {
            let version = match &args.0[1] {
                Argument::Object(_) => VersionSelector::Version(Arc::clone(args.version(1))),
                Argument::List(list) => {
                    let versions = Arguments(list.clone());
                    let versions = (0..list.len()).map(|i| Arc::clone(versions.version(i)));
                    VersionSelector::Versions(versions.collect())
                }
                Argument::Value(_) => VersionSelector::Name(args.text(1)),
            };
            answer(&target.restore(args.flag(0), &version, args.optional_text(2).as_deref())?)
        }
        "restoreByLabel" => {
            answer(&target.restore_by_label(&path(), &args.text(1), args.flag(2))?)
        }
        "merge" => list(target.merge(&MergeSource::Path(path()), None, false, false)?),
        "doneMerge" => answer(&target.done_merge(&path(), args.version(1))?),
        "cancelMerge" => answer(&target.cancel_merge(&path(), args.version(1))?),
        "createConfiguration" => answer(&target.create_configuration(&path(), args.version(1))?),
        "setActivity" => answer(&target.set_activity(args.node(0))?),
        "getActivity" => answer(&target.get_activity()?),
        "createActivity" => answer(&target.create_activity(&path())?),
        "removeActivity" => answer(&target.remove_activity(args.node(0))?),
        _ => unknown(method),
    }
}

fn locks(target: &dyn LockManagerInterface, method: &str, args: &Arguments) -> Called {
    let path = || args.text(0);
    match method {
        "lock" => object(Object::Lock(target.lock(
            &path(),
            args.flag(1),
            args.flag(2),
            args.optional_int(3).unwrap_or(i64::MAX),
            args.optional_text(4).as_deref(),
        )?)),
        "lockWithInfo" => {
            let Object::LockInfo(info) = args.object(1) else {
                panic!("not an info");
            };
            object(Object::Lock(target.lock_with_info(&path(), info)?))
        }
        "isLocked" => answer(&target.is_locked(&path())?),
        "holdsLock" => answer(&target.holds_lock(&path())?),
        "getLock" => object(Object::Lock(target.get_lock(&path())?)),
        "getLockTokens" => answer(&target.get_lock_tokens()?),
        "iterate" => list(target.get_iterator()?),
        "addLockToken" => answer(&target.add_lock_token(&path())?),
        "removeLockToken" => answer(&target.remove_lock_token(&path())?),
        "unlock" => answer(&target.unlock(&path())?),
        "createLockInfo" => object(Object::LockInfo(target.create_lock_info()?)),
        _ => unknown(method),
    }
}

fn query(target: &dyn QueryInterface, method: &str, args: &Arguments) -> Called {
    match method {
        "getStatement" => answer(&target.get_statement()?),
        "getLanguage" => answer(&target.get_language()?),
        "getStoredQueryPath" => answer(&target.get_stored_query_path()?),
        "setLimit" => answer(&target.set_limit(args.int(0))?),
        "setOffset" => answer(&target.set_offset(args.int(0))?),
        "bindValue" => answer(&target.bind_value(&args.text(0), &args.value(1))?),
        "getBindVariableNames" => answer(&target.get_bind_variable_names()?),
        "storeAsNode" => answer(&target.store_as_node(&args.text(0))?),
        "cancel" => answer(&target.cancel()?),
        "execute" => object(Object::QueryResult(target.execute()?)),
        _ => unknown(method),
    }
}

fn node_types(target: &dyn NodeTypeManagerInterface, method: &str, args: &Arguments) -> Called {
    let template = |argument: &Argument| -> Arc<dyn NodeTypeDefinitionInterface> {
        match argument {
            Argument::Object(Object::Template(template)) => Arc::clone(template) as _,
            _ => panic!("not a template"),
        }
    };
    match method {
        "hasNodeType" => answer(&target.has_node_type(&args.text(0))?),
        "getNodeType" => object(Object::NodeType(target.get_node_type(&args.text(0))?)),
        "createNodeTypeTemplate" => {
            object(Object::Template(target.create_node_type_template(None)?))
        }
        "registerNodeType" => {
            answer(&target.register_node_type(&template(&args.0[0]), args.flag(1))?)
        }
        "registerNodeTypes" => {
            let Argument::List(types) = &args.0[0] else {
                panic!("not a list");
            };
            let types: Vec<_> = types.iter().map(template).collect();
            list(target.register_node_types(&types, args.flag(1))?)
        }
        "registerNodeTypesCnd" => {
            list(target.register_node_types_cnd(&args.text(0), args.flag(1))?)
        }
        "unregisterNodeType" => answer(&target.unregister_node_type(&args.text(0))?),
        "unregisterNodeTypes" => answer(&target.unregister_node_types(&args.texts(0))?),
        _ => unknown(method),
    }
}

fn node_type(target: &dyn NodeTypeInterface, method: &str, args: &Arguments) -> Called {
    match method {
        "isMixin" => answer(&target.is_mixin()),
        "getSupertypes" => answer(&target.get_supertypes()?),
        "isNodeType" => answer(&target.is_node_type(&args.text(0))?),
        "canAddChildNode" => {
            answer(&target.can_add_child_node(&args.text(0), args.optional_text(1).as_deref())?)
        }
        "canRemoveNode" => answer(&target.can_remove_node(&args.text(0))?),
        "canRemoveProperty" => answer(&target.can_remove_property(&args.text(0))?),
        "canSetProperty" => answer(&target.can_set_property(&args.text(0), &args.value(1))?),
        "getPropertyDefinitions" => {
            let definitions = target.get_property_definitions()?;
            let texts = definitions
                .iter()
                .map(|item| Ready(definition(item.as_ref())));
            answer(&texts.collect::<Vec<_>>())
        }
        "getChildNodeDefinitions" => {
            let definitions = target.get_child_node_definitions()?;
            let texts = definitions
                .iter()
                .map(|item| Ready(definition(item.as_ref())));
            answer(&texts.collect::<Vec<_>>())
        }
        _ => unknown(method),
    }
}
