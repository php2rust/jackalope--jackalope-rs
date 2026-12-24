//! Upstream: jackalope/jackalope tests/Jackalope/FactoryTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Thrown;
use php2rs_jackalope_jackalope::transport::TransportInterface;
use php2rs_jackalope_jackalope::{Factory, FactoryInterface, NamespaceRegistry, Object};

use crate::support::StubTransport;

/// `Other\TestDummy`.
struct TestDummy;

/// Rust cannot find a class by its name, so the test names the two classes.
fn factory() -> Arc<Factory> {
    let factory = Factory::new();
    factory.register("Jackalope\\NamespaceRegistry", |factory, params| {
        assert!(factory.is_some(), "a class of Jackalope gets the factory");
        let transport = params[0]
            .downcast_ref::<Arc<dyn TransportInterface>>()
            .ok_or_else(|| Thrown::new("TypeError", "a transport is needed", 0))?;
        Ok(Arc::new(NamespaceRegistry::new(Arc::clone(transport))))
    });
    factory.register("Other\\TestDummy", |factory, _| {
        assert!(factory.is_none(), "another class does not get the factory");
        Ok(Arc::new(TestDummy))
    });
    factory
}

fn transport() -> Object {
    let transport: Arc<dyn TransportInterface> = Arc::new(StubTransport::default());
    Arc::new(transport)
}

#[test]
fn testJackalope() {
    let registry = factory()
        .get("Jackalope\\NamespaceRegistry", &[transport()])
        .unwrap();
    assert!(registry.is::<NamespaceRegistry>());
}

#[test]
fn testOutside() {
    let dummy = factory().get("Other\\TestDummy", &[]).unwrap();
    assert!(dummy.is::<TestDummy>());
}

#[test]
fn testNotexisting() {
    let error = factory().get("ClassNotExisting", &[]).unwrap_err();
    assert_eq!(error.class, "InvalidArgumentException");
}

#[test]
fn the_short_name_of_a_class_is_enough() {
    let registry = factory().get("NamespaceRegistry", &[transport()]).unwrap();
    assert!(registry.is::<NamespaceRegistry>());
}
