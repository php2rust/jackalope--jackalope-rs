//! Upstream: jackalope/jackalope tests/Jackalope/Observation/EventFilterTest.php

use php2rs_phpcr_phpcr::observation::EventFilterInterface;

use crate::observation_support::filter;
use crate::support::strings;

#[test]
fn testContainer() {
    let filter = filter();
    let filter = &filter.filter;
    filter.set_event_types(123);
    assert_eq!(filter.get_event_types(), Some(123));
    filter.set_abs_path("/somepath");
    assert_eq!(filter.get_abs_path().as_deref(), Some("/somepath"));
    filter.set_is_deep(true);
    assert!(filter.get_is_deep());
    let identifiers = strings(&["1", "2", "3"]);
    filter.set_identifiers(&identifiers);
    assert_eq!(filter.get_identifiers(), Some(identifiers));
    let node_types = strings(&["nodeType"]);
    filter.set_node_types(&node_types);
    assert_eq!(filter.get_node_types(), Some(node_types));
}
