//! Upstream: jackalope/jackalope tests/Jackalope/WorkspaceTest.php

use std::any::Any;
use std::sync::Arc;

use php2rs_jackalope_jackalope::Workspace;
use php2rs_jackalope_jackalope::node_type::NodeTypeManager;
use php2rs_phpcr_phpcr::WorkspaceInterface;

use crate::support::{Fixture, same};

fn workspace(fixture: &Fixture) -> Workspace {
    Workspace::new(
        Arc::clone(&fixture.factory),
        Arc::downgrade(&fixture.session),
        Arc::clone(&fixture.object_manager),
        "a3lkjas",
    )
}

#[test]
fn testConstructor() {
    let fixture = Fixture::new();
    let workspace = workspace(&fixture);
    assert!(same(&workspace.get_session().unwrap(), &fixture.session));
    assert_eq!(workspace.get_name().unwrap(), "a3lkjas");
}

#[test]
fn testGetNodeTypeManager() {
    let fixture = Fixture::new();
    let manager = workspace(&fixture).get_node_type_manager().unwrap();
    let manager: &dyn Any = manager.as_ref();
    assert!(manager.is::<NodeTypeManager>());
}
