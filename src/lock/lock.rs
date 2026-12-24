//! Upstream: jackalope/jackalope src/Jackalope/Lock/Lock.php

use std::sync::{Arc, Mutex, MutexGuard, Weak};
use std::time::{SystemTime, UNIX_EPOCH};

use php2rs_compatibility_tools::value::Thrown;
use php2rs_phpcr_phpcr::lock::{LockInterface, LockManagerInterface};
use php2rs_phpcr_phpcr::poison::IgnorePoison;
use php2rs_phpcr_phpcr::{ExceptionClass, NodeInterface};

use crate::NotImplementedException;
use crate::lock::LockManager;
use crate::support::{alive, uninitialized};

/// A lock of a node.
///
/// A transport makes it and sets its data. To read data that is not set is
/// an error, as in PHP.
#[derive(Debug, Default)]
pub struct Lock(Mutex<Data>);

#[derive(Debug)]
struct Data {
    lock_manager: Weak<LockManager>,
    lock_owner: Option<String>,
    is_deep: Option<bool>,
    path: Option<String>,
    lock_token: Option<String>,
    is_live: bool,
    is_session_scoped: Option<bool>,
    is_lock_owning_session: Option<bool>,
    /// The Unix time at which the lock ends, `None` for never.
    #[expect(clippy::option_option, reason = "not set, never, or a time")]
    expire: Option<Option<i64>>,
}

impl Default for Data {
    fn default() -> Self {
        Self {
            lock_manager: Weak::new(),
            lock_owner: None,
            is_deep: None,
            path: None,
            lock_token: None,
            is_live: true,
            is_session_scoped: None,
            is_lock_owning_session: None,
            expire: None,
        }
    }
}

/// The value, or the error of PHP for a property without a value.
fn read<T>(value: Option<T>, property: &str) -> Result<T, Thrown> {
    value.ok_or_else(|| uninitialized(&format!("Jackalope\\Lock\\Lock::${property}")))
}

impl Lock {
    /// Makes a lock without data.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    fn data(&self) -> MutexGuard<'_, Data> {
        self.0.lock().ignore_poison()
    }

    /// Sets the name of the user who has the lock.
    pub fn set_lock_owner(&self, owner: &str) {
        self.data().lock_owner = Some(owner.to_owned());
    }

    /// Sets whether the lock is also for the nodes below.
    pub fn set_is_deep(&self, is_deep: bool) {
        self.data().is_deep = Some(is_deep);
    }

    /// Sets the path of the node that has the lock.
    pub fn set_node_path(&self, path: &str) {
        self.data().path = Some(path.to_owned());
    }

    /// Sets the token.
    pub fn set_lock_token(&self, token: &str) {
        self.data().lock_token = Some(token.to_owned());
    }

    /// Sets whether the lock still exists.
    pub fn set_is_live(&self, is_live: bool) {
        self.data().is_live = is_live;
    }

    /// Sets whether the lock ends with the session.
    pub fn set_is_session_scoped(&self, is_session_scoped: bool) {
        self.data().is_session_scoped = Some(is_session_scoped);
    }

    /// Sets whether the present session has the lock.
    pub fn set_is_lock_owning_session(&self, is_lock_owning_session: bool) {
        self.data().is_lock_owning_session = Some(is_lock_owning_session);
    }

    /// Sets the Unix time at which the lock ends, `None` for never.
    pub fn set_expire_time(&self, expire: Option<i64>) {
        self.data().expire = Some(expire);
    }

    /// Sets the lock manager that made the lock.
    pub fn set_lock_manager(&self, lock_manager: Weak<LockManager>) {
        self.data().lock_manager = lock_manager;
    }

    fn lock_manager(&self) -> Result<Arc<LockManager>, Thrown> {
        let lock_manager = Weak::clone(&self.data().lock_manager);
        alive(&lock_manager)
    }

    fn path(&self) -> Result<String, Thrown> {
        read(self.data().path.clone(), "path")
    }
}

impl LockInterface for Lock {
    fn get_lock_owner(&self) -> Result<String, Thrown> {
        read(self.data().lock_owner.clone(), "lockOwner")
    }

    fn is_deep(&self) -> Result<bool, Thrown> {
        read(self.data().is_deep, "isDeep")
    }

    fn get_node(&self) -> Result<Arc<dyn NodeInterface>, Thrown> {
        let path = self.path()?;
        self.lock_manager()?.get_session()?.get_node(&path, -1)
    }

    fn get_lock_token(&self) -> Result<Option<String>, Thrown> {
        read(self.data().lock_token.clone(), "lockToken").map(Some)
    }

    fn get_seconds_remaining(&self) -> Result<i64, Thrown> {
        let Some(expire) = read(self.data().expire, "expire")? else {
            return Ok(i64::MAX);
        };
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |time| i64::try_from(time.as_secs()).unwrap_or(i64::MAX));
        Ok(expire - now)
    }

    fn is_live(&self) -> Result<bool, Thrown> {
        if self.data().is_live {
            let is_live = self.lock_manager()?.is_locked(&self.path()?)?;
            self.data().is_live = is_live;
        }
        Ok(self.data().is_live)
    }

    fn is_session_scoped(&self) -> Result<bool, Thrown> {
        read(self.data().is_session_scoped, "isSessionScoped")
    }

    fn is_lock_owning_session(&self) -> Result<bool, Thrown> {
        read(self.data().is_lock_owning_session, "isLockOwningSession")
    }

    fn refresh(&self) -> Result<(), Thrown> {
        Err(NotImplementedException::thrown(""))
    }
}
