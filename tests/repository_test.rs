//! Upstream: jackalope/jackalope tests/Jackalope/RepositoryTest.php

use std::any::Any;
use std::iter;
use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use php2rs_jackalope_jackalope::{Repository, RepositoryOptions, Session};
use php2rs_phpcr_phpcr::{CredentialsInterface, RepositoryInterface, SimpleCredentials};

use crate::support::{StubTransport, factory};

#[test]
fn testConstructor() {
    let credentials: Arc<dyn CredentialsInterface> =
        Arc::new(SimpleCredentials::new("test", "cred"));
    let transport = Arc::new(StubTransport {
        descriptors: iter::once(("bla", Value::from("bli"))).collect(),
        ..StubTransport::default()
    });
    let repository = Repository::new(
        Some(factory()),
        Arc::clone(&transport) as _,
        RepositoryOptions::default(),
    );

    let session = repository
        .login(Some(&credentials), Some("sadf3sd"))
        .unwrap();
    let session: &dyn Any = session.as_ref();
    assert!(session.is::<Session>());

    let keys = repository.get_descriptor_keys().unwrap();
    assert!(keys.iter().any(|key| key == "bla"));
    let descriptor = repository.get_descriptor("bla").unwrap();
    assert!(descriptor.identical(&Value::from("bli")));

    let login = format!(
        "login({:?}, Some(\"sadf3sd\"))",
        Some(format!("{credentials:?}"))
    );
    assert_eq!(transport.calls("login"), [login]);
    assert_eq!(transport.calls("getRepositoryDescriptors").len(), 1);
}
