//! Upstream: jackalope/jackalope src/Jackalope/Query/QueryManager.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Thrown;
use php2rs_phpcr_phpcr::query::qom::QueryObjectModelFactoryInterface;
use php2rs_phpcr_phpcr::query::{
    InvalidQueryException, QueryInterface, QueryManagerInterface, query_interface,
};
use php2rs_phpcr_phpcr::{ExceptionClass, NodeInterface};

use crate::transport::undefined_method;
use crate::{FactoryInterface, NotImplementedException, ObjectManager};

/// Makes the queries of a workspace.
#[derive(Debug)]
pub struct QueryManager {
    factory: Arc<dyn FactoryInterface>,
    object_manager: Arc<ObjectManager>,
}

impl QueryManager {
    /// Makes the query manager of a session.
    #[must_use]
    pub const fn new(
        factory: Arc<dyn FactoryInterface>,
        object_manager: Arc<ObjectManager>,
    ) -> Self {
        Self {
            factory,
            object_manager,
        }
    }
}

impl QueryManagerInterface for QueryManager {
    fn create_query(
        &self,
        statement: &str,
        language: &str,
    ) -> Result<Arc<dyn QueryInterface>, Thrown> {
        if !self
            .get_supported_query_languages()?
            .iter()
            .any(|own| own == language)
        {
            return Err(InvalidQueryException::thrown(format!(
                "Unsupported query language: {language}"
            )));
        }
        let object_manager = Some(Arc::clone(&self.object_manager));
        match language {
            query_interface::JCR_SQL2 => {
                Ok(self
                    .factory
                    .sql_query(&self.factory, statement, object_manager))
            }
            query_interface::XPATH => {
                Ok(self
                    .factory
                    .xpath_query(&self.factory, statement, object_manager))
            }
            query_interface::SQL => {
                Ok(self
                    .factory
                    .sql1_query(&self.factory, statement, object_manager))
            }
            query_interface::JCR_JQOM => Err(InvalidQueryException::thrown(
                "Please use getQOMFactory to get the query object model factory. You can not build a QOM query from a string.",
            )),
            _ => Err(InvalidQueryException::thrown(format!(
                "Transport supports this query language but jackalope not: {language}"
            ))),
        }
    }

    fn get_qom_factory(&self) -> Result<Arc<dyn QueryObjectModelFactoryInterface>, Thrown> {
        Ok(self
            .factory
            .query_object_model_factory(&self.factory, Some(Arc::clone(&self.object_manager))))
    }

    fn get_query(&self, _node: &Arc<dyn NodeInterface>) -> Result<Arc<dyn QueryInterface>, Thrown> {
        Err(NotImplementedException::thrown(""))
    }

    fn get_supported_query_languages(&self) -> Result<Vec<String>, Thrown> {
        self.object_manager
            .get_transport()
            .as_query()
            .ok_or_else(|| undefined_method("QueryInterface"))?
            .get_supported_query_languages()
    }
}
