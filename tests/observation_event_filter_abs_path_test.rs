//! Upstream: jackalope/jackalope tests/Jackalope/Observation/EventFilterAbsPathTest.php

use php2rs_phpcr_phpcr::observation::EventFilterInterface;

use crate::observation_support::{Filter, event, filter};

#[track_caller]
fn assert_filter_match(filter: &Filter, expected: bool, path: &str) {
    let event = event();
    event.set_path(path);
    assert_eq!(filter.filter.r#match(&event).unwrap(), expected, "{path}");
}

#[test]
fn testFilter() {
    let filter = filter();
    filter.filter.set_abs_path("/somepath");
    assert_filter_match(&filter, true, "/somepath");
    assert_filter_match(&filter, false, "/somepath/child");
    assert_filter_match(&filter, false, "/someotherpath");

    filter.filter.set_abs_path("/somepath");
    filter.filter.set_is_deep(true);
    assert_filter_match(&filter, true, "/somepath");
    assert_filter_match(&filter, true, "/somepath/child");
    assert_filter_match(&filter, false, "/someotherpath");
}
