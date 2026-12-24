//! Upstream: jackalope/jackalope tests/Jackalope/Observation/EventFilterIdentifiersTest.php

use std::sync::Arc;

use php2rs_jackalope_jackalope::observation::Event;
use php2rs_phpcr_phpcr::mocks::MockNode;
use php2rs_phpcr_phpcr::observation::EventFilterInterface;
use php2rs_phpcr_phpcr::{NodeInterface, named_items};

use crate::observation_support::{Filter, event, filter_with};
use crate::support::strings;

/// A filter whose session has nodes with these identifiers.
fn filter(uuids: &'static [&'static str]) -> Filter {
    filter_with(|session| {
        session.expect_get_nodes_by_identifier().returning(|_| {
            let nodes = uuids.iter().map(|uuid| {
                let mut node = MockNode::new();
                node.expect_get_path()
                    .returning(move || Ok(format!("/{uuid}")));
                let node: Arc<dyn NodeInterface> = Arc::new(node);
                ((*uuid).to_owned(), node)
            });
            Ok(named_items(nodes.collect()))
        });
    })
}

/// `getEvent()`.
fn event_at(path: &str, identifier: Option<&str>) -> Event {
    let event = event();
    event.set_path(path);
    event.set_identifier(identifier);
    event
}

#[test]
fn testFilter() {
    let filter = filter(&["1", "2", "3"]);
    filter.filter.set_identifiers(&strings(&["1", "2", "3"]));
    for (path, identifier, expected) in [
        ("/1/2", Some("1"), true),
        ("/2/2", Some("2"), true),
        ("/3/2", Some("3"), true),
        ("/1/2/3", Some("4"), false),
        ("/4/1", None, false),
    ] {
        let event = event_at(path, identifier);
        assert_eq!(filter.filter.r#match(&event).unwrap(), expected, "{path}");
    }
}

#[test]
fn testNoMatchFilter() {
    // The mock of upstream gives the first answer that it was told, which is
    // the empty list of `setUp()`.
    let filter = filter(&[]);
    filter.filter.set_identifiers(&[]);
    for (path, identifier) in [("/1/2", Some("1")), ("/2/2", Some("2")), ("/3/2", None)] {
        let event = event_at(path, identifier);
        assert!(!filter.filter.r#match(&event).unwrap(), "{path}");
    }
}
