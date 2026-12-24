//! Upstream: jackalope/jackalope src/Jackalope/Query/QOM/QueryObjectModelFactory.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Thrown, Value};
use php2rs_phpcr_phpcr::query::qom::query_object_model_constants_interface::{
    JCR_ORDER_ASCENDING, JCR_ORDER_DESCENDING,
};
use php2rs_phpcr_phpcr::query::qom::{
    AndInterface, BindVariableValueInterface, ChildNodeInterface, ChildNodeJoinConditionInterface,
    ColumnInterface, ComparisonInterface, ConstraintInterface, DescendantNodeInterface,
    DescendantNodeJoinConditionInterface, DynamicOperandInterface, EquiJoinConditionInterface,
    FullTextSearchInterface, FullTextSearchScoreInterface, JoinConditionInterface, JoinInterface,
    LengthInterface, LiteralInterface, LowerCaseInterface, NodeLocalNameInterface,
    NodeNameInterface, NotInterface, OrInterface, OrderingInterface, PropertyExistenceInterface,
    PropertyValueInterface, QueryObjectModelFactoryInterface, QueryObjectModelInterface,
    SameNodeInterface, SameNodeJoinConditionInterface, SelectorInterface, SourceInterface,
    StaticOperandInterface, UpperCaseInterface,
};

use crate::query::qom::{
    AndConstraint, BindVariableValue, ChildNodeConstraint, ChildNodeJoinCondition, Column,
    ComparisonConstraint, DescendantNodeConstraint, DescendantNodeJoinCondition, EquiJoinCondition,
    FullTextSearchConstraint, FullTextSearchScore, Join, Length, Literal, LowerCase, NodeLocalName,
    NodeName, NotConstraint, OrConstraint, Ordering, PropertyExistence, PropertyValue, SameNode,
    SameNodeJoinCondition, Selector, UpperCase,
};
use crate::{FactoryInterface, ObjectManager};

/// Makes the parts of a query, and the query itself.
#[derive(Debug)]
pub struct QueryObjectModelFactory {
    factory: Arc<dyn FactoryInterface>,
    object_manager: Option<Arc<ObjectManager>>,
}

impl QueryObjectModelFactory {
    /// Makes the factory. Without an object manager its queries cannot run.
    #[must_use]
    pub const fn new(
        factory: Arc<dyn FactoryInterface>,
        object_manager: Option<Arc<ObjectManager>>,
    ) -> Self {
        Self {
            factory,
            object_manager,
        }
    }
}

impl QueryObjectModelFactoryInterface for QueryObjectModelFactory {
    fn create_query(
        &self,
        source: &Arc<dyn SourceInterface>,
        constraint: Option<&Arc<dyn ConstraintInterface>>,
        orderings: &[Arc<dyn OrderingInterface>],
        columns: &[Arc<dyn ColumnInterface>],
    ) -> Result<Arc<dyn QueryObjectModelInterface>, Thrown> {
        Ok(self.factory.query_object_model(
            &self.factory,
            self.object_manager.clone(),
            Arc::clone(source),
            constraint.cloned(),
            orderings.to_vec(),
            columns.to_vec(),
        ))
    }

    fn selector(
        &self,
        selector_name: &str,
        node_type_name: &str,
    ) -> Result<Arc<dyn SelectorInterface>, Thrown> {
        Ok(Arc::new(Selector::new(selector_name, node_type_name)))
    }

    fn join(
        &self,
        left: &Arc<dyn SourceInterface>,
        right: &Arc<dyn SourceInterface>,
        join_type: &str,
        join_condition: &Arc<dyn JoinConditionInterface>,
    ) -> Result<Arc<dyn JoinInterface>, Thrown> {
        Ok(Arc::new(Join::new(
            Arc::clone(left),
            Arc::clone(right),
            join_type,
            Arc::clone(join_condition),
        )))
    }

    fn equi_join_condition(
        &self,
        selector1_name: &str,
        property1_name: &str,
        selector2_name: &str,
        property2_name: &str,
    ) -> Result<Arc<dyn EquiJoinConditionInterface>, Thrown> {
        Ok(Arc::new(EquiJoinCondition::new(
            selector1_name,
            property1_name,
            selector2_name,
            property2_name,
        )))
    }

    fn same_node_join_condition(
        &self,
        selector1_name: &str,
        selector2_name: &str,
        selector2_path: Option<&str>,
    ) -> Result<Arc<dyn SameNodeJoinConditionInterface>, Thrown> {
        Ok(Arc::new(SameNodeJoinCondition::new(
            selector1_name,
            selector2_name,
            selector2_path,
        )))
    }

    fn child_node_join_condition(
        &self,
        child_selector_name: &str,
        parent_selector_name: &str,
    ) -> Result<Arc<dyn ChildNodeJoinConditionInterface>, Thrown> {
        Ok(Arc::new(ChildNodeJoinCondition::new(
            child_selector_name,
            parent_selector_name,
        )))
    }

    fn descendant_node_join_condition(
        &self,
        descendant_selector_name: &str,
        ancestor_selector_name: &str,
    ) -> Result<Arc<dyn DescendantNodeJoinConditionInterface>, Thrown> {
        Ok(Arc::new(DescendantNodeJoinCondition::new(
            descendant_selector_name,
            ancestor_selector_name,
        )))
    }

    fn and_constraint(
        &self,
        constraint1: &Arc<dyn ConstraintInterface>,
        constraint2: &Arc<dyn ConstraintInterface>,
    ) -> Result<Arc<dyn AndInterface>, Thrown> {
        Ok(Arc::new(AndConstraint::new(
            Arc::clone(constraint1),
            Arc::clone(constraint2),
        )))
    }

    fn or_constraint(
        &self,
        constraint1: &Arc<dyn ConstraintInterface>,
        constraint2: &Arc<dyn ConstraintInterface>,
    ) -> Result<Arc<dyn OrInterface>, Thrown> {
        Ok(Arc::new(OrConstraint::new(
            Arc::clone(constraint1),
            Arc::clone(constraint2),
        )))
    }

    fn not_constraint(
        &self,
        constraint: &Arc<dyn ConstraintInterface>,
    ) -> Result<Arc<dyn NotInterface>, Thrown> {
        Ok(Arc::new(NotConstraint::new(Arc::clone(constraint))))
    }

    fn comparison(
        &self,
        operand1: &Arc<dyn DynamicOperandInterface>,
        operator: &str,
        operand2: &Arc<dyn StaticOperandInterface>,
    ) -> Result<Arc<dyn ComparisonInterface>, Thrown> {
        Ok(Arc::new(ComparisonConstraint::new(
            Arc::clone(operand1),
            operator,
            Arc::clone(operand2),
        )))
    }

    fn property_existence(
        &self,
        selector_name: &str,
        property_name: &str,
    ) -> Result<Arc<dyn PropertyExistenceInterface>, Thrown> {
        Ok(Arc::new(PropertyExistence::new(
            selector_name,
            property_name,
        )))
    }

    fn full_text_search(
        &self,
        selector_name: &str,
        property_name: Option<&str>,
        full_text_search_expression: &str,
    ) -> Result<Arc<dyn FullTextSearchInterface>, Thrown> {
        Ok(Arc::new(FullTextSearchConstraint::new(
            selector_name,
            property_name,
            full_text_search_expression,
        )))
    }

    fn same_node(
        &self,
        selector_name: &str,
        path: &str,
    ) -> Result<Arc<dyn SameNodeInterface>, Thrown> {
        Ok(Arc::new(SameNode::new(selector_name, path)))
    }

    fn child_node(
        &self,
        selector_name: &str,
        path: &str,
    ) -> Result<Arc<dyn ChildNodeInterface>, Thrown> {
        Ok(Arc::new(ChildNodeConstraint::new(selector_name, path)))
    }

    fn descendant_node(
        &self,
        selector_name: &str,
        path: &str,
    ) -> Result<Arc<dyn DescendantNodeInterface>, Thrown> {
        Ok(Arc::new(DescendantNodeConstraint::new(selector_name, path)))
    }

    fn property_value(
        &self,
        selector_name: &str,
        property_name: &str,
    ) -> Result<Arc<dyn PropertyValueInterface>, Thrown> {
        Ok(Arc::new(PropertyValue::new(selector_name, property_name)))
    }

    fn length(
        &self,
        property_value: &Arc<dyn PropertyValueInterface>,
    ) -> Result<Arc<dyn LengthInterface>, Thrown> {
        Ok(Arc::new(Length::new(Arc::clone(property_value))))
    }

    fn node_name(&self, selector_name: &str) -> Result<Arc<dyn NodeNameInterface>, Thrown> {
        Ok(Arc::new(NodeName::new(selector_name)))
    }

    fn node_local_name(
        &self,
        selector_name: &str,
    ) -> Result<Arc<dyn NodeLocalNameInterface>, Thrown> {
        Ok(Arc::new(NodeLocalName::new(selector_name)))
    }

    fn full_text_search_score(
        &self,
        selector_name: &str,
    ) -> Result<Arc<dyn FullTextSearchScoreInterface>, Thrown> {
        Ok(Arc::new(FullTextSearchScore::new(selector_name)))
    }

    fn lower_case(
        &self,
        operand: &Arc<dyn DynamicOperandInterface>,
    ) -> Result<Arc<dyn LowerCaseInterface>, Thrown> {
        Ok(Arc::new(LowerCase::new(Arc::clone(operand))))
    }

    fn upper_case(
        &self,
        operand: &Arc<dyn DynamicOperandInterface>,
    ) -> Result<Arc<dyn UpperCaseInterface>, Thrown> {
        Ok(Arc::new(UpperCase::new(Arc::clone(operand))))
    }

    fn bind_variable(
        &self,
        bind_variable_name: &str,
    ) -> Result<Arc<dyn BindVariableValueInterface>, Thrown> {
        Ok(Arc::new(BindVariableValue::new(bind_variable_name)))
    }

    fn literal(&self, literal_value: &Value) -> Result<Arc<dyn LiteralInterface>, Thrown> {
        Ok(Arc::new(Literal::new(literal_value.clone())))
    }

    fn ascending(
        &self,
        operand: &Arc<dyn DynamicOperandInterface>,
    ) -> Result<Arc<dyn OrderingInterface>, Thrown> {
        Ok(Arc::new(Ordering::new(
            Arc::clone(operand),
            Some(JCR_ORDER_ASCENDING),
        )))
    }

    fn descending(
        &self,
        operand: &Arc<dyn DynamicOperandInterface>,
    ) -> Result<Arc<dyn OrderingInterface>, Thrown> {
        Ok(Arc::new(Ordering::new(
            Arc::clone(operand),
            Some(JCR_ORDER_DESCENDING),
        )))
    }

    fn column(
        &self,
        selector_name: &str,
        property_name: Option<&str>,
        column_name: Option<&str>,
    ) -> Result<Arc<dyn ColumnInterface>, Thrown> {
        Ok(Arc::new(Column::new(
            selector_name,
            property_name,
            column_name,
        )?))
    }
}
