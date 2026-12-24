//! Upstream: jackalope/jackalope tests/Jackalope/Observation/EventJournalTest.php

use std::sync::Arc;

use php2rs_jackalope_jackalope::observation::{Event, EventFilter, EventJournal};
use php2rs_phpcr_phpcr::SessionInterface;
use php2rs_phpcr_phpcr::observation::{
    EventFilterInterface, EventInterface, EventJournalInterface,
};

use crate::observation_support::event;
use crate::support::{StubTransport, same, session_mock};

struct Fixture {
    journal: EventJournal,
    filter: Arc<dyn EventFilterInterface>,
    session: Arc<dyn SessionInterface>,
    transport: Arc<StubTransport>,
}

/// `setUp()`, with a transport that has these events.
fn journal(events: Vec<Arc<dyn EventInterface>>) -> Fixture {
    let session: Arc<dyn SessionInterface> = Arc::new(session_mock());
    let filter: Arc<dyn EventFilterInterface> = Arc::new(EventFilter::new(&session));
    let transport = Arc::new(StubTransport::default());
    *transport.events.lock().unwrap() = events;
    Fixture {
        journal: EventJournal::new(Arc::clone(&filter), &session, Arc::clone(&transport) as _),
        filter,
        session,
        transport,
    }
}

impl Fixture {
    /// The transport was asked one time, for the events after this date.
    #[track_caller]
    fn assert_asked(&self, date: i64) {
        assert_eq!(
            self.transport.calls("getEvents"),
            [format!("getEvents({date})")]
        );
        let asked = self.transport.events_for.lock().unwrap();
        let (filter, session) = asked.as_ref().unwrap();
        assert!(same(filter, &self.filter));
        assert!(same(session, &self.session));
        drop(asked);
    }
}

#[test]
fn testConstructor() {
    let journal = journal(Vec::new());
    assert_eq!(journal.transport.calls("getEvents"), [""; 0]);
}

#[test]
fn testFetchBuffer() {
    let journal = journal(Vec::new());
    assert!(!journal.journal.valid().unwrap());
    journal.assert_asked(0);
}

#[test]
fn testSkipTo() {
    let journal = journal(Vec::new());
    journal.journal.skip_to(2).unwrap();
    assert!(!journal.journal.valid().unwrap());
    journal.assert_asked(2);
}

#[test]
fn testIterator() {
    let at = |date| -> Arc<dyn EventInterface> {
        let event: Event = event();
        event.set_date(date);
        Arc::new(event)
    };
    let (event1, event2) = (at(2), at(3));
    let journal = journal(vec![Arc::clone(&event1), Arc::clone(&event2)]);
    let is_at = |event| same(&journal.journal.current().unwrap().unwrap(), event);

    journal.journal.skip_to(2).unwrap();
    assert!(journal.journal.valid().unwrap());
    assert!(is_at(&event1));
    journal.journal.next().unwrap();
    assert!(journal.journal.valid().unwrap());
    assert!(is_at(&event2));
    journal.journal.next().unwrap();
    assert!(!journal.journal.valid().unwrap());
    journal.journal.rewind().unwrap();
    assert!(journal.journal.valid().unwrap());
    assert!(is_at(&event1));
    journal.assert_asked(2);
}
