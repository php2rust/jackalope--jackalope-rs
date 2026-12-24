//! `getConstraints()` of the constraints. Upstream has no test for it; the
//! expected order follows its source.
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_jackalope_jackalope::query::qom::{
    AndConstraint, NotConstraint, OrConstraint, PropertyExistence, get_constraints,
};
use php2rs_phpcr_phpcr::query::qom::ConstraintInterface;

#[test]
fn the_parts_come_before_the_constraint() {
    let property = |name: &str| -> Arc<dyn ConstraintInterface> {
        Arc::new(PropertyExistence::new("s", name))
    };
    let (a, b, c) = (property("a"), property("b"), property("c"));
    let not: Arc<dyn ConstraintInterface> = Arc::new(NotConstraint::new(Arc::clone(&b)));
    let or: Arc<dyn ConstraintInterface> =
        Arc::new(OrConstraint::new(Arc::clone(&a), Arc::clone(&not)));
    let and: Arc<dyn ConstraintInterface> =
        Arc::new(AndConstraint::new(Arc::clone(&or), Arc::clone(&c)));

    let expected = [&a, &b, &not, &or, &c, &and];
    let found = get_constraints(&and);
    assert_eq!(found.len(), expected.len());
    for (found, expected) in found.iter().zip(expected) {
        assert!(Arc::ptr_eq(found, expected));
    }
}
