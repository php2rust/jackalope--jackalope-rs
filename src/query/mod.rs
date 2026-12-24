//! The queries and their results.
//!
//! Upstream: none

mod node_iterator;
pub mod qom;
#[expect(
    clippy::module_inception,
    reason = "the file has the name of the PHP file"
)]
mod query;
mod query_manager;
mod query_result;
mod row;
mod row_iterator;
mod sql1_query;
mod sql_query;
mod xpath_query;

pub use node_iterator::NodeIterator;
pub(crate) use query::forward_query;
pub use query::{Query, QueryData, RawColumn, RawRow};
pub use query_manager::QueryManager;
pub use query_result::QueryResult;
pub use row::Row;
pub use row_iterator::RowIterator;
pub use sql_query::SqlQuery;
pub use sql1_query::Sql1Query;
pub use xpath_query::XpathQuery;
