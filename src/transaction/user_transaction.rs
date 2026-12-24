//! Upstream: jackalope/jackalope src/Jackalope/Transaction/UserTransaction.php

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use php2rs_compatibility_tools::value::Thrown;
use php2rs_phpcr_phpcr::transaction::UserTransactionInterface;
use php2rs_phpcr_phpcr::{
    ExceptionClass, RepositoryException, UnsupportedRepositoryOperationException,
};

use crate::ObjectManager;
use crate::transport::{TransportInterface, undefined_method};

/// The transaction of a session.
#[derive(Debug)]
pub struct UserTransaction {
    object_manager: Arc<ObjectManager>,
    transport: Arc<dyn TransportInterface>,
    in_transaction: AtomicBool,
}

impl UserTransaction {
    /// Makes the object. The transport must be a
    /// [`TransactionInterface`](crate::transport::TransactionInterface).
    #[must_use]
    pub const fn new(
        transport: Arc<dyn TransportInterface>,
        object_manager: Arc<ObjectManager>,
    ) -> Self {
        Self {
            object_manager,
            transport,
            in_transaction: AtomicBool::new(false),
        }
    }

    fn is_active(&self) -> bool {
        self.in_transaction.load(Ordering::SeqCst)
    }

    fn assert_active(&self, action: &str) -> Result<(), Thrown> {
        if self.is_active() {
            return Ok(());
        }
        Err(Thrown::new(
            "LogicException",
            format!("No transaction to {action}."),
            0,
        ))
    }
}

impl UserTransactionInterface for UserTransaction {
    fn begin(&self) -> Result<(), Thrown> {
        if self.is_active() {
            return Err(UnsupportedRepositoryOperationException::thrown(
                "Nested transactions are not supported.",
            ));
        }
        self.object_manager.begin_transaction()?;
        self.in_transaction.store(true, Ordering::SeqCst);
        Ok(())
    }

    fn commit(&self) -> Result<(), Thrown> {
        self.assert_active("commit")?;
        self.object_manager.commit_transaction()?;
        self.in_transaction.store(false, Ordering::SeqCst);
        Ok(())
    }

    fn in_transaction(&self) -> Result<bool, Thrown> {
        Ok(self.is_active())
    }

    fn rollback(&self) -> Result<(), Thrown> {
        self.assert_active("rollback")?;
        self.object_manager.rollback_transaction()?;
        self.in_transaction.store(false, Ordering::SeqCst);
        Ok(())
    }

    fn set_transaction_timeout(&self, seconds: i64) -> Result<(), Thrown> {
        if seconds < 0 {
            return Err(RepositoryException::thrown(format!(
                "Value must be positive or 0. {seconds} given."
            )));
        }
        self.transport
            .as_transaction()
            .ok_or_else(|| undefined_method("TransactionInterface"))?
            .set_transaction_timeout(seconds)
    }
}
