//! Upstream: jackalope/jackalope src/Jackalope/Observation/ObservationManager.php

use std::sync::{Arc, Weak};

use php2rs_compatibility_tools::value::Thrown;
use php2rs_phpcr_phpcr::observation::{
    EventFilterInterface, EventJournalInterface, EventListenerInterface,
    ObservationManagerInterface,
};
use php2rs_phpcr_phpcr::{ExceptionClass, Iter, SessionInterface};

use crate::support::alive;
use crate::transport::{TransportInterface, undefined_method};
use crate::{FactoryInterface, NotImplementedException};

/// Gives the journal of the events in a workspace.
#[derive(Debug)]
pub struct ObservationManager {
    factory: Arc<dyn FactoryInterface>,
    session: Weak<dyn SessionInterface>,
    transport: Arc<dyn TransportInterface>,
}

impl ObservationManager {
    /// Makes the observation manager of a session. The transport must be an
    /// [`ObservationInterface`].
    #[must_use]
    pub const fn new(
        factory: Arc<dyn FactoryInterface>,
        session: Weak<dyn SessionInterface>,
        transport: Arc<dyn TransportInterface>,
    ) -> Self {
        Self {
            factory,
            session,
            transport,
        }
    }
}

impl ObservationManagerInterface for ObservationManager {
    fn add_event_listener(
        &self,
        _listener: &Arc<dyn EventListenerInterface>,
        _filter: Option<&Arc<dyn EventFilterInterface>>,
    ) -> Result<(), Thrown> {
        Err(NotImplementedException::thrown(""))
    }

    fn remove_event_listener(
        &self,
        _listener: &Arc<dyn EventListenerInterface>,
    ) -> Result<(), Thrown> {
        Err(NotImplementedException::thrown(""))
    }

    fn get_registered_event_listeners(
        &self,
    ) -> Result<Iter<Arc<dyn EventListenerInterface>>, Thrown> {
        Err(NotImplementedException::thrown(""))
    }

    fn set_user_data(&self, user_data: &str) -> Result<(), Thrown> {
        self.transport
            .as_observation()
            .ok_or_else(|| undefined_method("ObservationInterface"))?
            .set_user_data(Some(user_data))
    }

    fn get_event_journal(
        &self,
        filter: Option<&Arc<dyn EventFilterInterface>>,
    ) -> Result<Option<Arc<dyn EventJournalInterface>>, Thrown> {
        let filter = filter.ok_or_else(|| {
            Thrown::new(
                "TypeError",
                "Jackalope\\Observation\\ObservationManager::getEventJournal(): Argument #1 ($filter) must be of type PHPCR\\Observation\\EventFilterInterface, null given",
                0,
            )
        })?;
        Ok(Some(self.factory.event_journal(
            Arc::clone(filter),
            &alive(&self.session)?,
            Arc::clone(&self.transport),
        )))
    }

    fn create_event_filter(&self) -> Result<Arc<dyn EventFilterInterface>, Thrown> {
        Ok(self.factory.event_filter(&alive(&self.session)?))
    }

    fn get_iterator(&self) -> Result<Iter<Arc<dyn EventListenerInterface>>, Thrown> {
        self.get_registered_event_listeners()
    }
}
