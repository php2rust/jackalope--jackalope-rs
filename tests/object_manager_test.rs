//! Upstream: jackalope/jackalope tests/Jackalope/ObjectManagerTest.php

use php2rs_jackalope_jackalope::NodeClass;
use php2rs_phpcr_phpcr::{ItemInterface, NodeInterface};

use crate::support::{Fixture, assert_message, same, strings};

#[test]
fn testGetNodeByPath() {
    let fixture = Fixture::new();
    let manager = &fixture.object_manager;
    let node = manager
        .get_node_by_path("/jcr:root", NodeClass::Node)
        .unwrap();
    let children = node.get_nodes(None, None).unwrap();
    assert_eq!(children.map(Result::unwrap).count(), 2);
    let again = manager
        .get_node_by_path("/jcr:root", NodeClass::Node)
        .unwrap();
    assert!(same(&node, &again));
}

#[test]
fn testGetNodeTypes() {
    let fixture = Fixture::new();
    let manager = &fixture.object_manager;
    assert_eq!(manager.get_node_types(&[]).unwrap().len(), 52);
    let some = strings(&["nt:folder", "nt:file"]);
    // The stub gives all types here too.
    assert_eq!(manager.get_node_types(&some).unwrap().len(), 52);
}

#[test]
fn testRegisterUuid() {
    let fixture = Fixture::new();
    let manager = &fixture.object_manager;
    manager.register_uuid("1234", "/jcr:root").unwrap();
    let node = manager
        .get_node_by_identifier("1234", NodeClass::Node)
        .unwrap();
    assert_eq!(node.get_path().unwrap(), "/jcr:root");
}

#[test]
fn testRegisterUuidAlreadyMapped() {
    let fixture = Fixture::new();
    let manager = &fixture.object_manager;
    manager.register_uuid("1234", "/path/to/this").unwrap();
    let error = manager.register_uuid("1234", "/path/to/that").unwrap_err();
    assert_eq!(error.class, "RuntimeException");
    assert_message(
        &error,
        "Object path for UUID \"1234\" has already been registered to \"/path/to/this\"",
    );
}
