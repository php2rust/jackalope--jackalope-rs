//! Upstream: jackalope/jackalope tests/Jackalope/Query/SqlQueryTest.php

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{Thrown, Value};
use php2rs_jackalope_jackalope::query::{RawColumn, RawRow, SqlQuery};
use php2rs_jackalope_jackalope::{FactoryInterface, Object, ObjectManager};
use php2rs_phpcr_phpcr::ItemNotFoundException;
use php2rs_phpcr_phpcr::mocks::MockQueryResult;
use php2rs_phpcr_phpcr::query::{QueryInterface, QueryResultInterface, query_interface};

use crate::support::{Fixture, StubTransport, factory, same, throws};

const STATEMENT: &str = "statement";

/// `getQuery()`.
fn query(path: Option<&str>) -> SqlQuery {
    SqlQuery::new(factory(), STATEMENT, None, path)
}

/// A factory that must make one query result.
#[derive(Debug)]
struct ResultFactory {
    result: Arc<dyn QueryResultInterface>,
    asked: Mutex<Vec<(Vec<RawRow>, Arc<ObjectManager>)>>,
}

impl FactoryInterface for ResultFactory {
    fn get(&self, name: &str, _params: &[Object]) -> Result<Object, Thrown> {
        panic!("{name} is not expected")
    }

    fn query_result(
        &self,
        _this: &Arc<dyn FactoryInterface>,
        rows: Vec<RawRow>,
        object_manager: Arc<ObjectManager>,
    ) -> Arc<dyn QueryResultInterface> {
        self.asked.lock().unwrap().push((rows, object_manager));
        Arc::clone(&self.result)
    }
}

#[test]
fn testExecute() {
    let fixture = Fixture::with(StubTransport {
        rows: vec![vec![RawColumn {
            name: "x".to_owned(),
            value: Value::from("y"),
            selector_name: None,
        }]],
        ..StubTransport::default()
    });
    let factory = Arc::new(ResultFactory {
        result: Arc::new(MockQueryResult::new()),
        asked: Mutex::default(),
    });
    let query = SqlQuery::new(
        Arc::clone(&factory) as _,
        STATEMENT,
        Some(Arc::clone(&fixture.object_manager)),
        None,
    );
    let result = query.execute().unwrap();
    assert!(same(&result, &factory.result));
    assert_eq!(fixture.transport.calls("query"), ["query(statement)"]);

    let asked = factory.asked.lock().unwrap();
    assert_eq!(asked.len(), 1);
    let (rows, object_manager) = &asked[0];
    assert_eq!(format!("{rows:?}"), format!("{:?}", fixture.transport.rows));
    assert!(same(object_manager, &fixture.object_manager));
    drop(asked);
}

#[test]
fn testLimit() {
    use php2rs_jackalope_jackalope::query::Query;

    let query = query(None);
    query.set_limit(37).unwrap();
    assert_eq!(query.get_limit(), Some(37));
}

#[test]
fn testOffset() {
    use php2rs_jackalope_jackalope::query::Query;

    let query = query(None);
    query.set_offset(15).unwrap();
    assert_eq!(query.get_offset(), Some(15));
}

#[test]
fn testGetStatementSql2() {
    assert_eq!(query(None).get_statement_sql2().unwrap(), STATEMENT);
}

#[test]
fn testGetStatement() {
    assert_eq!(query(None).get_statement().unwrap(), STATEMENT);
}

#[test]
fn testGetLanguage() {
    assert_eq!(
        query(None).get_language().unwrap(),
        query_interface::JCR_SQL2
    );
}

#[test]
fn testGetStoredQueryPath() {
    let path = query(Some("/path/query")).get_stored_query_path().unwrap();
    assert_eq!(path.as_deref(), Some("/path/query"));
}

#[test]
fn testGetStoredQueryPathNotStored() {
    throws::<ItemNotFoundException>(query(None).get_stored_query_path());
}
