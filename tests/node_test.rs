//! Upstream: jackalope/jackalope tests/Jackalope/NodeTest.php

use std::sync::Arc;

use php2rs_jackalope_jackalope::{Node, RawNode};
use php2rs_phpcr_phpcr::{Filter, ItemInterface, NodeInterface};

use crate::support::{Fixture, root_node, same, strings};

/// `createNode()`.
fn node(fixture: &Fixture, data: &RawNode) -> Arc<Node> {
    Node::new(
        &fixture.factory,
        data,
        "/jcr:root",
        &fixture.session,
        &fixture.object_manager,
        false,
    )
    .unwrap()
}

#[test]
fn testConstructor() {
    let fixture = Fixture::new();
    let node = node(&fixture, &root_node());
    assert!(same(&node.get_session().unwrap(), &fixture.session));
    let children = node.get_nodes(None, None).unwrap();
    assert_eq!(children.map(Result::unwrap).count(), 2);
}

#[test]
fn testNodeType() {
    let fixture = Fixture::new();
    let node = node(&fixture, &root_node());
    assert!(
        node.is_node_type("rep:root").unwrap(),
        "Should return true on is 'rep:root' node type."
    );
}

/// Upstream calls the private `filterNames()`. The names of the child nodes
/// go through it.
#[test]
fn testFilterNames() {
    let mut data = RawNode::new();
    for name in ["test", "toast"] {
        data.set_node(name, RawNode::new());
    }
    let fixture = Fixture::new();
    let node = node(&fixture, &data);
    let pattern = |pattern: &str| Some(Filter::Pattern(pattern.to_owned()));
    let names = |names: &[&str]| Some(Filter::Names(strings(names)));
    for (filter, expected) in [
        (pattern("test"), &["test"][..]),
        (pattern("t*t"), &["test", "toast"]),
        (pattern("te.t"), &[]),
        (pattern("test|toast"), &["test", "toast"]),
        (pattern("test|toast "), &["test", "toast"]),
        (names(&["test ", "toa*"]), &["test", "toast"]),
        (None, &["test", "toast"]),
        (pattern("*"), &["test", "toast"]),
        (names(&["*"]), &["test", "toast"]),
    ] {
        let filtered: Vec<_> = node
            .get_node_names(filter.as_ref(), None)
            .unwrap()
            .map(Result::unwrap)
            .collect();
        assert_eq!(filtered, expected, "{filter:?}");
    }
}
