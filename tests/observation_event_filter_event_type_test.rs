//! Upstream: jackalope/jackalope tests/Jackalope/Observation/EventFilterEventTypeTest.php

use php2rs_phpcr_phpcr::observation::EventFilterInterface;
use php2rs_phpcr_phpcr::observation::event_interface::{
    NODE_ADDED, NODE_MOVED, NODE_REMOVED, PERSIST, PROPERTY_ADDED, PROPERTY_CHANGED,
    PROPERTY_REMOVED,
};

use crate::observation_support::{Filter, event, filter};

const ALL_EVENT_TYPES: [i64; 7] = [
    NODE_ADDED,
    NODE_MOVED,
    NODE_REMOVED,
    PERSIST,
    PROPERTY_ADDED,
    PROPERTY_CHANGED,
    PROPERTY_REMOVED,
];

#[track_caller]
fn assert_filter_match(filter: &Filter, matched_types: &[i64]) {
    for r#type in ALL_EVENT_TYPES {
        let event = event();
        event.set_type(r#type);
        assert_eq!(
            filter.filter.r#match(&event).unwrap(),
            matched_types.contains(&r#type),
            "The filter with accepted types '{:?}' did not match the event type '{type}'",
            filter.filter.get_event_types()
        );
    }
}

#[test]
fn testNoMatchFilter() {
    let filter = filter();
    filter.filter.set_event_types(0);
    assert_filter_match(&filter, &[]);
}

#[test]
fn testSingleTypeFilter() {
    let filter = filter();
    for r#type in ALL_EVENT_TYPES {
        filter.filter.set_event_types(r#type);
        assert_filter_match(&filter, &[r#type]);
    }
}

#[test]
fn testMultipleTypeFilter() {
    let filter = filter();
    let combinations: [&[i64]; 3] = [
        &[NODE_REMOVED, PROPERTY_REMOVED],
        &[PROPERTY_REMOVED, PROPERTY_ADDED, PROPERTY_CHANGED],
        &[NODE_REMOVED, NODE_ADDED, NODE_MOVED, PERSIST],
    ];
    for types in combinations {
        filter
            .filter
            .set_event_types(types.iter().fold(0, |all, r#type| all | r#type));
        assert_filter_match(&filter, types);
    }
}
