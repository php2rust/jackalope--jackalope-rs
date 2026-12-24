//! Upstream: jackalope/jackalope src/Jackalope/Query/Query.php

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{Thrown, Value};
use php2rs_phpcr_phpcr::poison::IgnorePoison;
use php2rs_phpcr_phpcr::query::qom::QueryObjectModelInterface;
use php2rs_phpcr_phpcr::query::{QueryInterface, QueryResultInterface};
use php2rs_phpcr_phpcr::{ExceptionClass, ItemNotFoundException, RepositoryException};

use crate::transport::undefined_method;
use crate::{FactoryInterface, ObjectManager};

/// One value in a row that the transport gives.
///
/// The names of the fields in PHP are `dcr:name`, `dcr:value` and
/// `dcr:selectorName`.
#[derive(Debug, Clone, Default)]
pub struct RawColumn {
    /// The name of the column.
    pub name: String,
    /// The value.
    pub value: Value,
    /// The name of the selector, when the transport tells it.
    pub selector_name: Option<String>,
}

/// One row that the transport gives.
pub type RawRow = Vec<RawColumn>;

/// A query of this package. A transport gets it as an argument.
pub trait Query: QueryInterface {
    /// The parts that all queries have.
    fn data(&self) -> &QueryData;

    /// The greatest number of rows, `None` for all.
    fn get_limit(&self) -> Option<i64> {
        self.data().paging().0
    }

    /// The number of rows to skip.
    fn get_offset(&self) -> Option<i64> {
        self.data().paging().1
    }

    /// The parts of the query, when it was made from parts.
    fn as_query_object_model(&self) -> Option<&dyn QueryObjectModelInterface> {
        None
    }
}

/// The parts that all queries have.
#[derive(Debug)]
pub struct QueryData {
    factory: Arc<dyn FactoryInterface>,
    object_manager: Option<Arc<ObjectManager>>,
    statement: String,
    path: Option<String>,
    /// The limit and the offset.
    paging: Mutex<(Option<i64>, Option<i64>)>,
}

impl QueryData {
    /// Makes the parts. A query without an object manager cannot run.
    pub(crate) fn new(
        factory: Arc<dyn FactoryInterface>,
        statement: &str,
        object_manager: Option<Arc<ObjectManager>>,
        path: Option<&str>,
    ) -> Self {
        Self {
            factory,
            object_manager,
            statement: statement.to_owned(),
            path: path.map(str::to_owned),
            paging: Mutex::default(),
        }
    }

    pub(crate) const fn factory(&self) -> &Arc<dyn FactoryInterface> {
        &self.factory
    }

    fn paging(&self) -> (Option<i64>, Option<i64>) {
        *self.paging.lock().ignore_poison()
    }

    pub(crate) fn set_limit(&self, limit: i64) {
        self.paging.lock().ignore_poison().0 = Some(limit);
    }

    pub(crate) fn set_offset(&self, offset: i64) {
        self.paging.lock().ignore_poison().1 = Some(offset);
    }

    pub(crate) fn statement(&self) -> &str {
        &self.statement
    }

    pub(crate) fn stored_query_path(&self) -> Result<Option<String>, Thrown> {
        self.path
            .clone()
            .map(Some)
            .ok_or_else(|| ItemNotFoundException::thrown("Not a stored query"))
    }

    pub(crate) fn execute(
        &self,
        query: &dyn Query,
    ) -> Result<Arc<dyn QueryResultInterface>, Thrown> {
        let object_manager = self.object_manager.as_ref().ok_or_else(|| {
            RepositoryException::thrown(
                "Jackalope implementation error: This query was built for parsing only. (There is no ObjectManager to run the query against.)",
            )
        })?;
        let rows = object_manager
            .get_transport()
            .as_query()
            .ok_or_else(|| undefined_method("QueryInterface"))?
            .query(query)?;
        Ok(self
            .factory
            .query_result(&self.factory, rows, Arc::clone(object_manager)))
    }
}

/// Implements the interface of a query with its [`QueryData`].
///
/// The arguments are the class, the language, and functions for the
/// statement and for the error that tells that the names of the variables
/// are not known.
macro_rules! forward_query {
    ($class:ty, $language:expr, $statement:expr, $variables:expr) => {
        impl php2rs_phpcr_phpcr::query::QueryInterface for $class {
            fn bind_value(
                &self,
                _var_name: &str,
                _value: &php2rs_compatibility_tools::value::Value,
            ) -> Result<(), php2rs_compatibility_tools::value::Thrown> {
                Err($crate::query::qom::not_implemented())
            }

            fn execute(
                &self,
            ) -> Result<
                std::sync::Arc<dyn php2rs_phpcr_phpcr::query::QueryResultInterface>,
                php2rs_compatibility_tools::value::Thrown,
            > {
                $crate::query::Query::data(self).execute(self)
            }

            fn cancel(&self) -> Result<bool, php2rs_compatibility_tools::value::Thrown> {
                Ok(false)
            }

            fn get_bind_variable_names(&self) -> Result<Vec<String>, php2rs_compatibility_tools::value::Thrown> {
                Err($variables())
            }

            fn set_limit(&self, limit: i64) -> Result<(), php2rs_compatibility_tools::value::Thrown> {
                $crate::query::Query::data(self).set_limit(limit);
                Ok(())
            }

            fn set_offset(&self, offset: i64) -> Result<(), php2rs_compatibility_tools::value::Thrown> {
                $crate::query::Query::data(self).set_offset(offset);
                Ok(())
            }

            fn get_statement(&self) -> Result<String, php2rs_compatibility_tools::value::Thrown> {
                $statement(self)
            }

            fn get_language(&self) -> Result<String, php2rs_compatibility_tools::value::Thrown> {
                Ok($language.to_owned())
            }

            fn get_stored_query_path(&self) -> Result<Option<String>, php2rs_compatibility_tools::value::Thrown> {
                $crate::query::Query::data(self).stored_query_path()
            }

            fn store_as_node(
                &self,
                _abs_path: &str,
            ) -> Result<std::sync::Arc<dyn php2rs_phpcr_phpcr::NodeInterface>, php2rs_compatibility_tools::value::Thrown> {
                Err(
                    <php2rs_phpcr_phpcr::UnsupportedRepositoryOperationException as php2rs_phpcr_phpcr::ExceptionClass>::thrown(
                        "Not implemented: Write",
                    ),
                )
            }
        }
    };
}
pub(crate) use forward_query;
