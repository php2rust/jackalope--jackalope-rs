//! Upstream: jackalope/jackalope src/Jackalope/Transport/QueryInterface.php

use php2rs_compatibility_tools::value::Thrown;

use crate::query::{Query, RawRow};
use crate::transport::TransportInterface;

/// Runs queries.
pub trait QueryInterface: TransportInterface {
    /// The rows that match the query.
    fn query(&self, query: &dyn Query) -> Result<Vec<RawRow>, Thrown>;

    /// The languages that the transport understands.
    fn get_supported_query_languages(&self) -> Result<Vec<String>, Thrown>;
}
