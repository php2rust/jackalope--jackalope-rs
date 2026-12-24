//! The parts of a query as objects.
//!
//! Upstream: none

mod and_constraint;
mod bind_variable_value;
mod child_node_constraint;
mod child_node_join_condition;
mod column;
mod comparison_constraint;
mod descendant_node_constraint;
mod descendant_node_join_condition;
mod equi_join_condition;
mod full_text_search_constraint;
mod full_text_search_score;
mod join;
mod length;
mod literal;
mod lower_case;
mod node_local_name;
mod node_name;
mod not_constraint;
mod or_constraint;
mod ordering;
mod property_existence;
mod property_value;
mod query_object_model;
mod query_object_model_factory;
mod query_object_model_sql1;
mod same_node;
mod same_node_join_condition;
mod selector;
mod upper_case;

use std::sync::Arc;

pub use and_constraint::AndConstraint;
pub use bind_variable_value::BindVariableValue;
pub use child_node_constraint::ChildNodeConstraint;
pub use child_node_join_condition::ChildNodeJoinCondition;
pub use column::Column;
pub use comparison_constraint::ComparisonConstraint;
pub use descendant_node_constraint::DescendantNodeConstraint;
pub use descendant_node_join_condition::DescendantNodeJoinCondition;
pub use equi_join_condition::EquiJoinCondition;
pub use full_text_search_constraint::FullTextSearchConstraint;
pub use full_text_search_score::FullTextSearchScore;
pub use join::Join;
pub use length::Length;
pub use literal::Literal;
pub use lower_case::LowerCase;
pub use node_local_name::NodeLocalName;
pub use node_name::NodeName;
pub use not_constraint::NotConstraint;
pub use or_constraint::OrConstraint;
pub use ordering::Ordering;
use php2rs_compatibility_tools::value::Thrown;
use php2rs_phpcr_phpcr::query::qom::{ConstraintInterface, ConstraintKind};
use php2rs_phpcr_phpcr::{ExceptionClass, RepositoryException};
pub use property_existence::PropertyExistence;
pub use property_value::PropertyValue;
pub use query_object_model::QueryObjectModel;
pub use query_object_model_factory::QueryObjectModelFactory;
pub use query_object_model_sql1::QueryObjectModelSql1;
pub use same_node::SameNode;
pub use same_node_join_condition::SameNodeJoinCondition;
pub use selector::Selector;
pub use upper_case::UpperCase;

/// The constraints in a constraint, and the constraint itself at the end.
///
/// Upstream has this as the method `getConstraints()` of its constraints.
#[must_use]
pub fn get_constraints(
    constraint: &Arc<dyn ConstraintInterface>,
) -> Vec<Arc<dyn ConstraintInterface>> {
    let mut constraints = match constraint.kind() {
        ConstraintKind::And(and) => [
            get_constraints(and.get_constraint1()),
            get_constraints(and.get_constraint2()),
        ]
        .concat(),
        ConstraintKind::Or(or) => [
            get_constraints(or.get_constraint1()),
            get_constraints(or.get_constraint2()),
        ]
        .concat(),
        ConstraintKind::Not(not) => get_constraints(not.get_constraint()),
        _ => Vec::new(),
    };
    constraints.push(Arc::clone(constraint));
    constraints
}

/// The error of the methods for variables in a query.
pub(crate) fn not_implemented() -> Thrown {
    RepositoryException::thrown("Not Implemented...")
}
