//! Upstream: jackalope/jackalope src/Jackalope/Lock/LockInfo.php

use std::sync::{Mutex, MutexGuard};

use php2rs_phpcr_phpcr::lock::LockInfoInterface;
use php2rs_phpcr_phpcr::poison::IgnorePoison;

/// What a new lock must be.
#[derive(Debug, Default)]
pub struct LockInfo(Mutex<Data>);

#[expect(clippy::struct_excessive_bools, reason = "the options of a lock")]
#[derive(Debug)]
struct Data {
    is_deep: bool,
    is_session_scoped: bool,
    timeout_hint: i64,
    owner_info: Option<String>,
}

impl Default for Data {
    fn default() -> Self {
        Self {
            is_deep: true,
            is_session_scoped: false,
            timeout_hint: i64::MAX,
            owner_info: None,
        }
    }
}

impl LockInfo {
    /// Makes the data of a deep lock without an end, which is not only for
    /// the session.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    fn data(&self) -> MutexGuard<'_, Data> {
        self.0.lock().ignore_poison()
    }
}

impl LockInfoInterface for LockInfo {
    fn set_is_deep(&self, is_deep: bool) {
        self.data().is_deep = is_deep;
    }

    fn get_is_deep(&self) -> bool {
        self.data().is_deep
    }

    fn set_is_session_scoped(&self, is_session_scoped: bool) {
        self.data().is_session_scoped = is_session_scoped;
    }

    fn get_is_session_scoped(&self) -> bool {
        self.data().is_session_scoped
    }

    fn set_timeout_hint(&self, timeout_hint: i64) {
        self.data().timeout_hint = timeout_hint;
    }

    fn get_timeout_hint(&self) -> i64 {
        self.data().timeout_hint
    }

    fn set_owner_info(&self, owner_info: &str) {
        self.data().owner_info = Some(owner_info.to_owned());
    }

    fn get_owner_info(&self) -> Option<String> {
        self.data().owner_info.clone()
    }
}
