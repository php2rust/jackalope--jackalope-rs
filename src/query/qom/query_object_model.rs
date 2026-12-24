//! Upstream: jackalope/jackalope src/Jackalope/Query/QOM/QueryObjectModel.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Thrown;
use php2rs_phpcr_phpcr::query::qom::{
    ColumnInterface, ConstraintInterface, OrderingInterface, QueryObjectModelInterface,
    SourceInterface,
};
use php2rs_phpcr_phpcr::query::query_interface;
use php2rs_phpcr_phpcr_utils::qom::{
    BaseQomToSqlQueryConverter, QomToSql2QueryConverter, Sql2Generator,
};

use crate::query::{Query, QueryData, forward_query};
use crate::{FactoryInterface, NotImplementedException, ObjectManager};

/// A query from parts, which is sent in the language JCR-SQL2.
#[derive(Debug)]
pub struct QueryObjectModel {
    data: QueryData,
    source: Arc<dyn SourceInterface>,
    constraint: Option<Arc<dyn ConstraintInterface>>,
    orderings: Vec<Arc<dyn OrderingInterface>>,
    columns: Vec<Arc<dyn ColumnInterface>>,
}

impl QueryObjectModel {
    /// Makes a query. Without an object manager it cannot run.
    #[must_use]
    pub fn new(
        factory: Arc<dyn FactoryInterface>,
        object_manager: Option<Arc<ObjectManager>>,
        source: Arc<dyn SourceInterface>,
        constraint: Option<Arc<dyn ConstraintInterface>>,
        orderings: Vec<Arc<dyn OrderingInterface>>,
        columns: Vec<Arc<dyn ColumnInterface>>,
    ) -> Self {
        Self {
            data: QueryData::new(factory, "", object_manager, None),
            source,
            constraint,
            orderings,
            columns,
        }
    }

    fn statement(&self) -> Result<String, Thrown> {
        let converter = self.data.factory().value_converter();
        QomToSql2QueryConverter::new(Sql2Generator::new(converter)).convert(self)
    }
}

impl Query for QueryObjectModel {
    fn data(&self) -> &QueryData {
        &self.data
    }

    fn as_query_object_model(&self) -> Option<&dyn QueryObjectModelInterface> {
        Some(self)
    }
}

forward_query!(
    QueryObjectModel,
    query_interface::JCR_SQL2,
    Self::statement,
    || { <NotImplementedException as php2rs_phpcr_phpcr::ExceptionClass>::thrown("") }
);

impl QueryObjectModelInterface for QueryObjectModel {
    fn get_source(&self) -> Arc<dyn SourceInterface> {
        Arc::clone(&self.source)
    }

    fn get_constraint(&self) -> Option<Arc<dyn ConstraintInterface>> {
        self.constraint.clone()
    }

    fn get_orderings(&self) -> Vec<Arc<dyn OrderingInterface>> {
        self.orderings.clone()
    }

    fn get_columns(&self) -> Vec<Arc<dyn ColumnInterface>> {
        self.columns.clone()
    }
}
