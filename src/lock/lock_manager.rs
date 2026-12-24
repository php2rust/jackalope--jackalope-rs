//! Upstream: jackalope/jackalope src/Jackalope/Lock/LockManager.php

use std::any::Any;
use std::sync::{Arc, Mutex, Weak};

use indexmap::IndexMap;
use php2rs_compatibility_tools::value::Thrown;
use php2rs_phpcr_phpcr::lock::{
    LockException, LockInfoInterface, LockInterface, LockManagerInterface,
};
use php2rs_phpcr_phpcr::poison::IgnorePoison;
use php2rs_phpcr_phpcr::{
    ExceptionClass, InvalidItemStateException, Iter, NodeInterface, PathNotFoundException,
    SessionInterface, items,
};

use crate::item::{Item, State};
use crate::lock::{Lock, LockInfo};
use crate::support::{alive, is_exception};
use crate::transport::{LockingInterface, TransportInterface, undefined_method};
use crate::{Node, NotImplementedException};

/// Locks and unlocks nodes for a session.
#[derive(Debug)]
pub struct LockManager {
    this: Weak<Self>,
    session: Weak<dyn SessionInterface>,
    transport: Arc<dyn TransportInterface>,
    /// The locks that this object made, by the path of the node.
    locks: Mutex<IndexMap<String, Arc<Lock>>>,
}

impl LockManager {
    /// Makes the lock manager of a session. The transport must be a
    /// [`LockingInterface`].
    #[must_use]
    pub fn new(
        session: Weak<dyn SessionInterface>,
        transport: Arc<dyn TransportInterface>,
    ) -> Arc<Self> {
        Arc::new_cyclic(|this| Self {
            this: Weak::clone(this),
            session,
            transport,
            locks: Mutex::default(),
        })
    }

    /// The session of the locks.
    pub fn get_session(&self) -> Result<Arc<dyn SessionInterface>, Thrown> {
        alive(&self.session)
    }

    /// Removes the locks that end with the session.
    pub fn logout(&self) -> Result<(), Thrown> {
        let locks = self.locks.lock().ignore_poison().clone();
        for (path, lock) in locks {
            if lock.is_session_scoped()? && lock.is_lock_owning_session()? {
                match self.unlock(&path) {
                    // It is too late to do anything about it.
                    Err(error) if is_exception(&error) => {}
                    result => result?,
                }
            }
        }
        Ok(())
    }

    fn locking(&self) -> Result<&dyn LockingInterface, Thrown> {
        self.transport
            .as_locking()
            .ok_or_else(|| undefined_method("LockingInterface"))
    }

    /// The node at this path. `message` is the text of the error when there
    /// is none.
    fn node(&self, abs_path: &str, message: String) -> Result<Arc<dyn NodeInterface>, Thrown> {
        let session = self.get_session()?;
        if !session.node_exists(abs_path)? {
            return Err(PathNotFoundException::thrown(message));
        }
        session.get_node(abs_path, -1)
    }
}

/// The error of a node with changes that are not saved.
fn assert_clean(node: &dyn NodeInterface, action: &str, abs_path: &str) -> Result<(), Thrown> {
    let node: &dyn Any = node;
    let state = node
        .downcast_ref::<Node>()
        .ok_or_else(|| Thrown::new("Error", "Call to undefined method getState()", 0))?
        .get_state();
    if matches!(state, State::New | State::Modified) {
        return Err(InvalidItemStateException::thrown(format!(
            "Cannot {action} the non-clean node '{abs_path}': current state = {}",
            state as i64
        )));
    }
    Ok(())
}

impl LockManagerInterface for LockManager {
    fn add_lock_token(&self, _lock_token: &str) -> Result<(), Thrown> {
        Err(NotImplementedException::thrown(""))
    }

    fn get_lock(&self, _abs_path: &str) -> Result<Arc<dyn LockInterface>, Thrown> {
        Err(NotImplementedException::thrown(""))
    }

    fn get_lock_tokens(&self) -> Result<Vec<String>, Thrown> {
        Err(NotImplementedException::thrown(""))
    }

    fn holds_lock(&self, abs_path: &str) -> Result<bool, Thrown> {
        let node = self.node(abs_path, format!("The node '{abs_path}' does not exist"))?;
        Ok(node.is_node_type("mix:lockable")?
            && node.has_property("jcr:lockIsDeep")?
            && node.has_property("jcr:lockOwner")?)
    }

    fn lock(
        &self,
        abs_path: &str,
        is_deep: bool,
        is_session_scoped: bool,
        timeout_hint: i64,
        owner_info: Option<&str>,
    ) -> Result<Arc<dyn LockInterface>, Thrown> {
        if !is_session_scoped {
            return Err(NotImplementedException::thrown(
                "Global scoped locks are not yet implemented in Jackalope. If you create such a lock you might not be able to remove it afterward. For now we deactivated this feature.",
            ));
        }
        // Jackrabbit gives the same error for a node that does not exist and
        // for one without the type mix:lockable.
        let node = self.node(
            abs_path,
            format!("Unable to lock unexisting node '{abs_path}'"),
        )?;
        assert_clean(node.as_ref(), "lock", abs_path)?;
        let lock = self.locking()?.lock_node(
            abs_path,
            is_deep,
            is_session_scoped,
            timeout_hint,
            owner_info,
        )?;
        lock.set_lock_manager(Weak::clone(&self.this));
        self.locks
            .lock()
            .ignore_poison()
            .insert(abs_path.to_owned(), Arc::clone(&lock));
        Ok(lock)
    }

    fn lock_with_info(
        &self,
        abs_path: &str,
        lock_info: &Arc<dyn LockInfoInterface>,
    ) -> Result<Arc<dyn LockInterface>, Thrown> {
        self.lock(
            abs_path,
            lock_info.get_is_deep(),
            lock_info.get_is_session_scoped(),
            lock_info.get_timeout_hint(),
            lock_info.get_owner_info().as_deref(),
        )
    }

    fn is_locked(&self, abs_path: &str) -> Result<bool, Thrown> {
        if !self.get_session()?.node_exists(abs_path)? {
            return Err(PathNotFoundException::thrown(format!(
                "There is no node at '{abs_path}'"
            )));
        }
        self.locking()?.is_locked(abs_path)
    }

    fn remove_lock_token(&self, _lock_token: &str) -> Result<(), Thrown> {
        Err(NotImplementedException::thrown(""))
    }

    fn unlock(&self, abs_path: &str) -> Result<(), Thrown> {
        if !self.get_session()?.node_exists(abs_path)? {
            return Err(PathNotFoundException::thrown(format!(
                "Unable to unlock unexisting node '{abs_path}'"
            )));
        }
        let lock = self
            .locks
            .lock()
            .ignore_poison()
            .get(abs_path)
            .cloned()
            .ok_or_else(|| {
                LockException::thrown(format!(
                    "Unable to find an active lock for the node '{abs_path}'"
                ))
            })?;
        let node = self.get_session()?.get_node(abs_path, -1)?;
        assert_clean(node.as_ref(), "unlock", abs_path)?;
        let token = lock.get_lock_token()?.unwrap_or_default();
        self.locking()?.unlock(abs_path, &token)?;
        lock.set_is_live(false);
        Ok(())
    }

    fn create_lock_info(&self) -> Result<Arc<dyn LockInfoInterface>, Thrown> {
        Ok(Arc::new(LockInfo::new()))
    }

    fn get_iterator(&self) -> Result<Iter<String>, Thrown> {
        self.get_lock_tokens().map(items)
    }
}
