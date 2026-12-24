//! Upstream: jackalope/jackalope src/Jackalope/Transport/ObservationInterface.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Thrown;
use php2rs_phpcr_phpcr::observation::{EventFilterInterface, EventInterface};
use php2rs_phpcr_phpcr::{Iter, SessionInterface};

use crate::transport::TransportInterface;

/// Gives the events of the backend.
pub trait ObservationInterface: TransportInterface {
    /// The events since `date`, a time in milliseconds, that the filter
    /// accepts.
    fn get_events(
        &self,
        date: i64,
        filter: &Arc<dyn EventFilterInterface>,
        session: &Arc<dyn SessionInterface>,
    ) -> Result<Iter<Arc<dyn EventInterface>>, Thrown>;

    /// Sets the text that the events of this session have.
    fn set_user_data(&self, user_data: Option<&str>) -> Result<(), Thrown>;
}
