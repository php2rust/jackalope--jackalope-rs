//! Upstream: jackalope/jackalope tests/Jackalope/Observation/EventFilterTestCase.php

use std::sync::{Arc, LazyLock};

use php2rs_jackalope_jackalope::observation::{Event, EventFilter};
use php2rs_phpcr_phpcr::SessionInterface;
use php2rs_phpcr_phpcr::mocks::{MockNodeTypeManager, MockSession};
use php2rs_phpcr_phpcr::node_type::NodeTypeManagerInterface;

use crate::support::session_mock;

static NODE_TYPES: LazyLock<Arc<dyn NodeTypeManagerInterface>> =
    LazyLock::new(|| Arc::new(MockNodeTypeManager::new()));

/// An event without data.
pub fn event() -> Event {
    Event::new(Arc::clone(&NODE_TYPES))
}

/// A filter with its session.
pub struct Filter {
    pub filter: EventFilter,
    _session: Arc<dyn SessionInterface>,
}

/// `setUp()`, with these expectations of the session.
pub fn filter_with(expect: impl FnOnce(&mut MockSession)) -> Filter {
    let mut session = session_mock();
    expect(&mut session);
    let session: Arc<dyn SessionInterface> = Arc::new(session);
    Filter {
        filter: EventFilter::new(&session),
        _session: session,
    }
}

/// `setUp()`.
pub fn filter() -> Filter {
    filter_with(|_| {})
}
