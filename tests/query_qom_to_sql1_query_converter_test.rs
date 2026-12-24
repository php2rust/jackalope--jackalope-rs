//! Upstream: jackalope/jackalope tests/Jackalope/Query/QOM/QomToSql1QueryConverterTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Thrown, Value};
use php2rs_jackalope_jackalope::query::qom::{QueryObjectModelFactory, QueryObjectModelSql1};
use php2rs_jackalope_jackalope::{FactoryInterface, Object, ObjectManager};
use php2rs_phpcr_phpcr::query::qom::query_object_model_constants_interface::JCR_OPERATOR_EQUAL_TO;
use php2rs_phpcr_phpcr::query::qom::{
    ColumnInterface, ComparisonInterface, ConstraintInterface, DynamicOperandInterface,
    OrderingInterface, QueryObjectModelFactoryInterface, QueryObjectModelInterface,
    SourceInterface, StaticOperandInterface,
};
use php2rs_phpcr_phpcr_utils::qom::QueryBuilder;

/// `QueryObjectModelFactorySql1`, which makes the queries for SQL1.
#[derive(Debug)]
struct Sql1Factory;

impl FactoryInterface for Sql1Factory {
    fn get(&self, name: &str, _params: &[Object]) -> Result<Object, Thrown> {
        panic!("{name} is not expected")
    }

    fn query_object_model(
        &self,
        this: &Arc<dyn FactoryInterface>,
        object_manager: Option<Arc<ObjectManager>>,
        source: Arc<dyn SourceInterface>,
        constraint: Option<Arc<dyn ConstraintInterface>>,
        orderings: Vec<Arc<dyn OrderingInterface>>,
        columns: Vec<Arc<dyn ColumnInterface>>,
    ) -> Arc<dyn QueryObjectModelInterface> {
        Arc::new(QueryObjectModelSql1::new(
            Arc::clone(this),
            object_manager,
            source,
            constraint,
            orderings,
            columns,
        ))
    }
}

struct Fixture {
    factory: Arc<dyn QueryObjectModelFactoryInterface>,
    builder: QueryBuilder,
}

/// `setUp()`.
fn fixture() -> Fixture {
    let factory: Arc<dyn QueryObjectModelFactoryInterface> =
        Arc::new(QueryObjectModelFactory::new(Arc::new(Sql1Factory), None));
    Fixture {
        builder: QueryBuilder::new(Arc::clone(&factory)),
        factory,
    }
}

impl Fixture {
    fn statement(&mut self) -> String {
        let source = self.factory.selector("base", "nt:base").unwrap();
        self.builder.from(source);
        self.builder.get_query().unwrap().get_statement().unwrap()
    }

    /// `doQuery()`.
    fn query(&mut self, constraint: Arc<dyn ConstraintInterface>) -> String {
        self.builder.and_where(constraint).unwrap();
        self.statement()
    }

    /// The property equals the text.
    fn comparison(&self, property: &str, text: &str) -> Arc<dyn ComparisonInterface> {
        let property: Arc<dyn DynamicOperandInterface> =
            self.factory.property_value("base", property).unwrap();
        let literal: Arc<dyn StaticOperandInterface> =
            self.factory.literal(&Value::from(text)).unwrap();
        self.factory
            .comparison(&property, JCR_OPERATOR_EQUAL_TO, &literal)
            .unwrap()
    }
}

#[test]
fn testFullText() {
    let mut fixture = fixture();
    let search = fixture.factory.full_text_search("base", Some("foo"), "bar");
    assert_eq!(
        fixture.query(search.unwrap()),
        "SELECT s FROM nt:base WHERE CONTAINS(foo, 'bar')"
    );
}

#[test]
fn testDescendantNode() {
    let mut fixture = fixture();
    let node = fixture.factory.descendant_node("base", "/foo/bar");
    assert_eq!(
        fixture.query(node.unwrap()),
        "SELECT s FROM nt:base WHERE jcr:path LIKE '/foo[%]/bar[%]/%'"
    );
}

#[test]
fn testPropertyExistence() {
    let mut fixture = fixture();
    let existence = fixture.factory.property_existence("base", "foo");
    assert_eq!(
        fixture.query(existence.unwrap()),
        "SELECT s FROM nt:base WHERE foo IS NOT NULL"
    );
}

#[test]
fn testChildNode() {
    let mut fixture = fixture();
    let node = fixture.factory.child_node("base", "/foo/bar");
    assert_eq!(
        fixture.query(node.unwrap()),
        "SELECT s FROM nt:base WHERE jcr:path LIKE '/foo[%]/bar[%]/%' AND NOT jcr:path LIKE '/foo[%]/bar[%]/%/%'"
    );
}

#[track_caller]
fn assert_one_of(statement: &str, variations: [&str; 2]) {
    assert!(
        variations.contains(&statement),
        "The statement '{statement}' does not match an expected variation"
    );
}

#[test]
fn testAndConstraint() {
    let mut fixture = fixture();
    let comparison = fixture.comparison("foo", "bar");
    fixture.builder.and_where(comparison).unwrap();
    let existence = fixture.factory.property_existence("base", "foo");
    assert_one_of(
        &fixture.query(existence.unwrap()),
        [
            "SELECT s FROM nt:base WHERE foo = 'bar' AND foo IS NOT NULL",
            "SELECT s FROM nt:base WHERE (foo = 'bar' AND foo IS NOT NULL)",
        ],
    );
}

#[test]
fn testOrConstraint() {
    let mut fixture = fixture();
    let comparisons = [
        fixture.comparison("foo", "bar"),
        fixture.comparison("bar", "foo"),
    ];
    let [first, second] = comparisons;
    fixture.builder.r#where(first).or_where(second).unwrap();
    assert_one_of(
        &fixture.statement(),
        [
            "SELECT s FROM nt:base WHERE foo = 'bar' OR bar = 'foo'",
            "SELECT s FROM nt:base WHERE (foo = 'bar' OR bar = 'foo')",
        ],
    );
}

#[test]
fn testNotConstraint() {
    let mut fixture = fixture();
    let comparison: Arc<dyn ConstraintInterface> = fixture.comparison("bar", "foo");
    let not = fixture.factory.not_constraint(&comparison).unwrap();
    fixture.builder.r#where(not);
    assert_one_of(
        &fixture.statement(),
        [
            "SELECT s FROM nt:base WHERE NOT bar = 'foo'",
            "SELECT s FROM nt:base WHERE (NOT bar = 'foo')",
        ],
    );
}
