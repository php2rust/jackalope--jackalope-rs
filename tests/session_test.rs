//! Upstream: jackalope/jackalope tests/Jackalope/SessionTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use php2rs_jackalope_jackalope::Session;
use php2rs_phpcr_phpcr::{RepositoryInterface, SessionInterface, SimpleCredentials};

use crate::support::{StubTransport, factory, repository_mock, same};

fn session(credentials: SimpleCredentials) -> (Arc<Session>, Arc<StubTransport>) {
    let transport = Arc::new(StubTransport::default());
    let session = Session::new(
        &factory(),
        Arc::new(repository_mock()),
        "asdfads",
        Some(Arc::new(credentials)),
        Arc::clone(&transport) as _,
    );
    (session, transport)
}

#[test]
fn testConstructor() {
    let mut credentials = SimpleCredentials::new("abcd", "xxxx");
    credentials
        .set_attribute("test", Value::from("toast"))
        .unwrap();
    credentials
        .set_attribute("other", Value::from("value"))
        .unwrap();
    let repository: Arc<dyn RepositoryInterface> = Arc::new(repository_mock());
    let session = Session::new(
        &factory(),
        Arc::clone(&repository),
        "asdfads",
        Some(Arc::new(credentials)),
        Arc::new(StubTransport::default()),
    );
    assert!(same(&session.get_repository().unwrap(), &repository));
    assert_eq!(session.get_user_id().unwrap().as_deref(), Some("abcd"));
    assert_eq!(session.get_attribute_names().unwrap(), ["test", "other"]);
    let attribute = |name| session.get_attribute(name).unwrap();
    assert!(attribute("test").identical(&Value::from("toast")));
    assert!(attribute("other").identical(&Value::from("value")));
}

#[test]
fn testLogoutAndRegistry() {
    let (session, transport) = session(SimpleCredentials::new("foo", "bar"));
    assert!(session.is_live().unwrap());
    let key = session.get_registry_key().to_owned();
    let registered = Session::get_session_from_registry(&key).unwrap();
    assert!(same(&registered, &session));
    session.logout().unwrap();
    assert!(!session.is_live().unwrap());
    assert!(Session::get_session_from_registry(&key).is_none());
    assert_eq!(transport.calls("logout").len(), 1);
}

#[test]
fn testSessionRegistry() {
    let (session, _) = session(SimpleCredentials::new("foo", "bar"));
    let registered = Session::get_session_from_registry(session.get_registry_key()).unwrap();
    assert!(same(&registered, &session));
    session.logout().unwrap();
    assert!(Session::get_session_from_registry(session.get_registry_key()).is_none());
}
