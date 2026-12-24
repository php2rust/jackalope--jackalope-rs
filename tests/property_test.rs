//! Upstream: jackalope/jackalope tests/Jackalope/PropertyTest.php

use std::collections::HashMap;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_jackalope_jackalope::{Property, RawNode};
use php2rs_phpcr_phpcr::{PropertyInterface, PropertyType, RepositoryException};

use crate::support::{Fixture, StubTransport, throws};

fn node(uuid: &str) -> (String, RawNode) {
    let mut node = RawNode::new();
    node.set("jcr:uuid", uuid);
    (uuid.to_owned(), node)
}

/// `provideGetNode()`: the values, the nodes that exist, and the error.
#[test]
fn testGetNode() {
    let values = ["1234-1234", "4321-4321"];
    let cases: [(&[&str], Option<&str>); 4] = [
        (
            &[],
            Some(
                "Internal Error: Could not find one or more referenced nodes: \"1234-1234\", \"4321-4321\". If the referencing node is a frozen version, this can happen, otherwise it would be a bug.",
            ),
        ),
        (
            &["1234-1234"],
            Some(
                "Internal Error: Could not find one or more referenced nodes: \"4321-4321\". If the referencing node is a frozen version, this can happen, otherwise it would be a bug.",
            ),
        ),
        (&["1234-1234", "4321-4321"], None),
        (&["4321-4321", "1234-1234"], None),
    ];
    for (uuids, message) in cases {
        let fixture = Fixture::with(StubTransport {
            nodes: uuids
                .iter()
                .map(|uuid| node(uuid))
                .collect::<HashMap<_, _>>(),
            ..StubTransport::default()
        });
        let value = Value::Array(PhpArray::list(values.map(Value::from)));
        let property = Property::new(
            &fixture.factory,
            Some((PropertyType::REFERENCE, &value)),
            "/path/to",
            &fixture.session,
            &fixture.object_manager,
            false,
        )
        .unwrap();
        let nodes = property.get_node();
        if let Some(message) = message {
            assert_eq!(throws::<RepositoryException>(nodes).message, message);
            continue;
        }
        let found: Vec<_> = nodes
            .unwrap()
            .into_vec()
            .iter()
            .map(|node| node.get_identifier().unwrap())
            .collect();
        assert_eq!(found, values);
    }
}
