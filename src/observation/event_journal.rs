//! Upstream: jackalope/jackalope src/Jackalope/Observation/EventJournal.php

use std::fmt;
use std::sync::{Arc, Mutex, MutexGuard, Weak};

use php2rs_compatibility_tools::value::Thrown;
use php2rs_phpcr_phpcr::observation::{
    EventFilterInterface, EventInterface, EventJournalInterface,
};
use php2rs_phpcr_phpcr::poison::IgnorePoison;
use php2rs_phpcr_phpcr::{Iter, SessionInterface};

use crate::support::alive;
use crate::transport::{TransportInterface, undefined_method};

/// The events since a date, which are read at the first use.
pub struct EventJournal {
    session: Weak<dyn SessionInterface>,
    filter: Arc<dyn EventFilterInterface>,
    transport: Arc<dyn TransportInterface>,
    data: Mutex<Data>,
}

#[derive(Default)]
struct Data {
    current_millis: i64,
    events: Option<Events>,
}

/// The events of the transport. Those that are read stay, so that the user
/// can go back to the start.
struct Events {
    source: Iter<Arc<dyn EventInterface>>,
    read: Vec<Arc<dyn EventInterface>>,
    position: usize,
}

impl Events {
    fn current(&mut self) -> Result<Option<Arc<dyn EventInterface>>, Thrown> {
        while self.read.len() <= self.position {
            match self.source.next().transpose()? {
                Some(event) => self.read.push(event),
                None => return Ok(None),
            }
        }
        Ok(self.read.get(self.position).cloned())
    }
}

impl fmt::Debug for EventJournal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("EventJournal")
            .field("filter", &self.filter)
            .field("current_millis", &self.data().current_millis)
            .finish_non_exhaustive()
    }
}

impl EventJournal {
    /// Makes a journal of all events. The transport must be an
    /// [`ObservationInterface`].
    #[must_use]
    pub fn new(
        filter: Arc<dyn EventFilterInterface>,
        session: &Arc<dyn SessionInterface>,
        transport: Arc<dyn TransportInterface>,
    ) -> Self {
        Self {
            session: Arc::downgrade(session),
            filter,
            transport,
            data: Mutex::default(),
        }
    }

    fn data(&self) -> MutexGuard<'_, Data> {
        self.data.lock().ignore_poison()
    }

    fn with_events<T>(
        &self,
        action: impl FnOnce(&mut Events) -> Result<T, Thrown>,
    ) -> Result<T, Thrown> {
        let mut data = self.data();
        let events = if let Some(events) = &mut data.events {
            events
        } else {
            let source = self
                .transport
                .as_observation()
                .ok_or_else(|| undefined_method("ObservationInterface"))?
                .get_events(data.current_millis, &self.filter, &alive(&self.session)?)?;
            data.events.insert(Events {
                source,
                read: Vec::new(),
                position: 0,
            })
        };
        action(events)
    }
}

impl EventJournalInterface for EventJournal {
    fn skip_to(&self, date: i64) -> Result<(), Thrown> {
        *self.data() = Data {
            current_millis: date,
            events: None,
        };
        Ok(())
    }

    fn current(&self) -> Result<Option<Arc<dyn EventInterface>>, Thrown> {
        self.with_events(Events::current)
    }

    fn key(&self) -> Result<Option<i64>, Thrown> {
        self.with_events(|events| {
            let position = i64::try_from(events.position).ok();
            Ok(events.current()?.and(position))
        })
    }

    fn next(&self) -> Result<(), Thrown> {
        self.with_events(|events| {
            // The event must be read before the next one.
            if events.current()?.is_some() {
                events.position += 1;
            }
            Ok(())
        })
    }

    fn rewind(&self) -> Result<(), Thrown> {
        if let Some(events) = &mut self.data().events {
            events.position = 0;
        }
        Ok(())
    }

    fn valid(&self) -> Result<bool, Thrown> {
        self.with_events(|events| Ok(events.current()?.is_some()))
    }

    fn seek(&self, position: i64) -> Result<(), Thrown> {
        self.skip_to(position)
    }
}
