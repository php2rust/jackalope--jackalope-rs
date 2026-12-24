//! Upstream: jackalope/jackalope tests/Jackalope/Observation/EventFilterNodeTypeTest.php

use std::sync::Arc;

use mockall::predicate::eq;
use php2rs_phpcr_phpcr::mocks::MockNode;
use php2rs_phpcr_phpcr::observation::EventFilterInterface;
use php2rs_phpcr_phpcr::{ExceptionClass, Item, PathNotFoundException};

use crate::observation_support::{event, filter_with};
use crate::support::strings;

/// Whether the filter accepts the event of a node. `None` is a node that
/// does not exist.
fn matches(is_node_type: Option<bool>) -> bool {
    let filter = filter_with(|session| {
        session
            .expect_get_item()
            .with(eq("/some/path"))
            .returning(move |_| {
                let is_node_type = is_node_type.ok_or_else(|| PathNotFoundException::thrown(""))?;
                let mut node = MockNode::new();
                node.expect_is_node().return_const(true);
                node.expect_is_node_type()
                    .with(eq("nt:unstructured"))
                    .returning(move |_| Ok(is_node_type));
                Ok(Item::Node(Arc::new(node)))
            });
    });
    filter.filter.set_node_types(&strings(&["nt:unstructured"]));
    let event = event();
    event.set_path("/some/path");
    filter.filter.r#match(&event).unwrap()
}

#[test]
fn testFilterFind() {
    assert!(matches(Some(true)));
}

#[test]
fn testFilterFindNotType() {
    assert!(!matches(Some(false)));
}

#[test]
fn testFilterNofind() {
    assert!(!matches(None));
}
