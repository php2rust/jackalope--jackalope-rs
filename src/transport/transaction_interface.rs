//! Upstream: jackalope/jackalope src/Jackalope/Transport/TransactionInterface.php

use php2rs_compatibility_tools::value::Thrown;

use crate::transport::TransportInterface;

/// Has transactions.
pub trait TransactionInterface: TransportInterface {
    /// Starts a transaction and gives its token, if it has one.
    fn begin_transaction(&self) -> Result<Option<String>, Thrown>;

    /// Keeps the changes of the transaction.
    fn commit_transaction(&self) -> Result<(), Thrown>;

    /// Discards the changes of the transaction.
    fn rollback_transaction(&self) -> Result<(), Thrown>;

    /// Sets the time in seconds after which a transaction ends.
    fn set_transaction_timeout(&self, seconds: i64) -> Result<(), Thrown>;
}
