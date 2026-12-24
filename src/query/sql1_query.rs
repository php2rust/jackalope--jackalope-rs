//! Upstream: jackalope/jackalope src/Jackalope/Query/Sql1Query.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Thrown;
use php2rs_phpcr_phpcr::query::{QueryInterface, query_interface};

use crate::query::{Query, QueryData, forward_query, qom};
use crate::{FactoryInterface, ObjectManager};

/// A query in the language SQL of JCR 1.0.
#[derive(Debug)]
pub struct Sql1Query(QueryData);

impl Sql1Query {
    /// Makes a query. Without an object manager it cannot run.
    #[must_use]
    pub fn new(
        factory: Arc<dyn FactoryInterface>,
        statement: &str,
        object_manager: Option<Arc<ObjectManager>>,
        path: Option<&str>,
    ) -> Self {
        Self(QueryData::new(factory, statement, object_manager, path))
    }

    /// The text of the query.
    pub fn get_statement_sql(&self) -> Result<String, Thrown> {
        self.get_statement()
    }
}

impl Query for Sql1Query {
    fn data(&self) -> &QueryData {
        &self.0
    }
}

forward_query!(
    Sql1Query,
    query_interface::SQL,
    |query: &Sql1Query| Ok(query.0.statement().to_owned()),
    qom::not_implemented
);
