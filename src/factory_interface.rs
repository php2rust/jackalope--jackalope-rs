//! Upstream: jackalope/jackalope src/Jackalope/FactoryInterface.php

use std::any::Any;
use std::fmt;
use std::sync::{Arc, Weak};

use php2rs_compatibility_tools::value::Thrown;
use php2rs_phpcr_phpcr::SessionInterface;
use php2rs_phpcr_phpcr::node_type::{
    NodeDefinitionInterface, NodeDefinitionTemplateInterface, NodeTypeDefinitionInterface,
    NodeTypeManagerInterface, NodeTypeTemplateInterface, PropertyDefinitionInterface,
    PropertyDefinitionTemplateInterface,
};
use php2rs_phpcr_phpcr::observation::{
    EventFilterInterface, EventJournalInterface, ObservationManagerInterface,
};
use php2rs_phpcr_phpcr::query::qom::{
    ColumnInterface, ConstraintInterface, OrderingInterface, QueryObjectModelFactoryInterface,
    QueryObjectModelInterface, SourceInterface,
};
use php2rs_phpcr_phpcr::query::{
    QueryInterface, QueryManagerInterface, QueryResultInterface, RowInterface,
};
use php2rs_phpcr_phpcr::transaction::UserTransactionInterface;
use php2rs_phpcr_phpcr::version::VersionManagerInterface;
use php2rs_phpcr_phpcr_utils::ValueConverter;

use crate::ObjectManager;
use crate::node_type::{
    NodeDefinition, NodeDefinitionData, NodeDefinitionTemplate, NodeTypeManager, NodeTypeTemplate,
    PropertyDefinition, PropertyDefinitionData, PropertyDefinitionTemplate,
};
use crate::observation::{EventFilter, EventJournal, ObservationManager};
use crate::query::qom::{QueryObjectModel, QueryObjectModelFactory};
use crate::query::{
    QueryManager, QueryResult, RawColumn, RawRow, Row, Sql1Query, SqlQuery, XpathQuery,
};
use crate::transaction::UserTransaction;
use crate::transport::TransportInterface;
use crate::version::VersionManager;

/// An object of any class.
pub type Object = Arc<dyn Any + Send + Sync>;

/// Makes the objects of this package. An application can give its own
/// factory to change the class of an object.
///
/// Upstream has only the method `get()` with the name of a class. Here each
/// class that can change also has a method of its own, with the correct
/// types. The argument `this` is the factory itself, for the objects that
/// keep it.
pub trait FactoryInterface: Any + fmt::Debug + Send + Sync {
    /// Makes an object of the class with this name.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` when the factory does not know the class.
    fn get(&self, name: &str, params: &[Object]) -> Result<Object, Thrown>;

    /// Makes the definition of a property.
    fn property_definition(
        &self,
        data: PropertyDefinitionData,
        node_type_manager: Weak<dyn NodeTypeManagerInterface>,
    ) -> Arc<dyn PropertyDefinitionInterface> {
        Arc::new(PropertyDefinition::new(data, node_type_manager))
    }

    /// Makes the definition of a child node.
    fn node_definition(
        &self,
        data: NodeDefinitionData,
        node_type_manager: Weak<dyn NodeTypeManagerInterface>,
    ) -> Arc<dyn NodeDefinitionInterface> {
        Arc::new(NodeDefinition::new(data, node_type_manager))
    }

    /// Makes a template for a node type, with the values of the definition
    /// if there is one.
    fn node_type_template(
        &self,
        node_type_manager: Weak<NodeTypeManager>,
        definition: Option<&dyn NodeTypeDefinitionInterface>,
    ) -> Arc<dyn NodeTypeTemplateInterface> {
        Arc::new(NodeTypeTemplate::new(node_type_manager, definition))
    }

    /// Makes a template for the definition of a child node.
    fn node_definition_template(
        &self,
        node_type_manager: Weak<dyn NodeTypeManagerInterface>,
    ) -> Arc<dyn NodeDefinitionTemplateInterface> {
        Arc::new(NodeDefinitionTemplate::new(node_type_manager))
    }

    /// Makes a template for the definition of a property.
    fn property_definition_template(
        &self,
        node_type_manager: Weak<dyn NodeTypeManagerInterface>,
    ) -> Arc<dyn PropertyDefinitionTemplateInterface> {
        Arc::new(PropertyDefinitionTemplate::new(node_type_manager))
    }

    /// Makes the converter of the values in a query.
    fn value_converter(&self) -> ValueConverter {
        ValueConverter
    }

    /// Makes the query manager.
    fn query_manager(
        &self,
        this: &Arc<dyn FactoryInterface>,
        object_manager: Arc<ObjectManager>,
    ) -> Arc<dyn QueryManagerInterface> {
        Arc::new(QueryManager::new(Arc::clone(this), object_manager))
    }

    /// Makes a query in the language JCR-SQL2.
    fn sql_query(
        &self,
        this: &Arc<dyn FactoryInterface>,
        statement: &str,
        object_manager: Option<Arc<ObjectManager>>,
    ) -> Arc<dyn QueryInterface> {
        Arc::new(SqlQuery::new(
            Arc::clone(this),
            statement,
            object_manager,
            None,
        ))
    }

    /// Makes a query in the language SQL of JCR 1.0.
    fn sql1_query(
        &self,
        this: &Arc<dyn FactoryInterface>,
        statement: &str,
        object_manager: Option<Arc<ObjectManager>>,
    ) -> Arc<dyn QueryInterface> {
        Arc::new(Sql1Query::new(
            Arc::clone(this),
            statement,
            object_manager,
            None,
        ))
    }

    /// Makes a query in the language XPath of JCR 1.0.
    fn xpath_query(
        &self,
        this: &Arc<dyn FactoryInterface>,
        statement: &str,
        object_manager: Option<Arc<ObjectManager>>,
    ) -> Arc<dyn QueryInterface> {
        Arc::new(XpathQuery::new(
            Arc::clone(this),
            statement,
            object_manager,
            None,
        ))
    }

    /// Makes the factory for the parts of a query.
    fn query_object_model_factory(
        &self,
        this: &Arc<dyn FactoryInterface>,
        object_manager: Option<Arc<ObjectManager>>,
    ) -> Arc<dyn QueryObjectModelFactoryInterface> {
        Arc::new(QueryObjectModelFactory::new(
            Arc::clone(this),
            object_manager,
        ))
    }

    /// Makes a query from its parts.
    fn query_object_model(
        &self,
        this: &Arc<dyn FactoryInterface>,
        object_manager: Option<Arc<ObjectManager>>,
        source: Arc<dyn SourceInterface>,
        constraint: Option<Arc<dyn ConstraintInterface>>,
        orderings: Vec<Arc<dyn OrderingInterface>>,
        columns: Vec<Arc<dyn ColumnInterface>>,
    ) -> Arc<dyn QueryObjectModelInterface> {
        Arc::new(QueryObjectModel::new(
            Arc::clone(this),
            object_manager,
            source,
            constraint,
            orderings,
            columns,
        ))
    }

    /// Makes the result of a query from the rows of the transport.
    fn query_result(
        &self,
        this: &Arc<dyn FactoryInterface>,
        rows: Vec<RawRow>,
        object_manager: Arc<ObjectManager>,
    ) -> Arc<dyn QueryResultInterface> {
        Arc::new(QueryResult::new(Arc::clone(this), rows, object_manager))
    }

    /// Makes a row of a result.
    fn row(
        &self,
        object_manager: Arc<ObjectManager>,
        columns: &[RawColumn],
    ) -> Result<Arc<dyn RowInterface>, Thrown> {
        Row::new(object_manager, columns).map(|row| Arc::new(row) as _)
    }

    /// Makes the observation manager.
    fn observation_manager(
        &self,
        this: &Arc<dyn FactoryInterface>,
        session: Weak<dyn SessionInterface>,
        transport: Arc<dyn TransportInterface>,
    ) -> Arc<dyn ObservationManagerInterface> {
        Arc::new(ObservationManager::new(
            Arc::clone(this),
            session,
            transport,
        ))
    }

    /// Makes an event journal.
    fn event_journal(
        &self,
        filter: Arc<dyn EventFilterInterface>,
        session: &Arc<dyn SessionInterface>,
        transport: Arc<dyn TransportInterface>,
    ) -> Arc<dyn EventJournalInterface> {
        Arc::new(EventJournal::new(filter, session, transport))
    }

    /// Makes an event filter.
    fn event_filter(&self, session: &Arc<dyn SessionInterface>) -> Arc<dyn EventFilterInterface> {
        Arc::new(EventFilter::new(session))
    }

    /// Makes the version manager.
    fn version_manager(
        &self,
        object_manager: Arc<ObjectManager>,
    ) -> Arc<dyn VersionManagerInterface> {
        Arc::new(VersionManager::new(object_manager))
    }

    /// Makes the object that controls the transactions.
    fn user_transaction(
        &self,
        transport: Arc<dyn TransportInterface>,
        object_manager: Arc<ObjectManager>,
    ) -> Arc<dyn UserTransactionInterface> {
        Arc::new(UserTransaction::new(transport, object_manager))
    }
}
