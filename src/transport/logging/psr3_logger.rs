//! Upstream: jackalope/jackalope src/Jackalope/Transport/Logging/Psr3Logger.php

use std::sync::{Arc, LazyLock};
use std::{fmt, str};

use php2rs_compatibility_tools::regex::Pcre;
use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value};
use psr_log::{ContextValue, LoggerInterface as Psr3LoggerInterface};

use crate::transport::logging::LoggerInterface;

const MAX_STRING_LENGTH: usize = 32;
const BINARY_DATA_VALUE: &str = "(binary value)";

/// A letter, a digit or a space.
static READABLE: LazyLock<Option<Pcre>> = LazyLock::new(|| Pcre::new(b"/[\\p{L}\\p{N} ]/u").ok());

/// Gives the calls to a PSR-3 logger, with the level "info".
#[derive(Clone)]
pub struct Psr3Logger {
    logger: Option<Arc<dyn Psr3LoggerInterface>>,
}

impl fmt::Debug for Psr3Logger {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Psr3Logger").finish_non_exhaustive()
    }
}

impl Psr3Logger {
    /// Makes a logger; without a PSR-3 logger it does nothing.
    #[must_use]
    pub fn new(logger: Option<Arc<dyn Psr3LoggerInterface>>) -> Self {
        Self { logger }
    }
}

impl LoggerInterface for Psr3Logger {
    fn start_call(&self, method: &str, params: Option<PhpArray>, env: Option<PhpArray>) {
        let Some(logger) = &self.logger else {
            return;
        };
        let params = params.map(|params| {
            params
                .iter()
                .map(|(key, value)| (key.clone(), short(value)))
                .collect::<PhpArray>()
        });
        let value =
            |array: Option<PhpArray>| ContextValue::Value(array.map_or(Value::Null, Value::Array));
        logger.info(
            method,
            vec![
                ("params".to_owned(), value(params)),
                ("env".to_owned(), value(env)),
            ],
        );
    }

    fn stop_call(&self) {}
}

/// Cuts a long text, and replaces a text without letters, digits and spaces
/// or with invalid UTF-8.
fn short(value: &Value) -> Value {
    let Value::String(text) = value else {
        return value.clone();
    };
    let is_readable = READABLE
        .as_ref()
        .is_some_and(|pattern| pattern.is_match(text.as_bytes()).unwrap_or(false));
    let Some(readable) = str::from_utf8(text.as_bytes()).ok().filter(|_| is_readable) else {
        return Value::from(BINARY_DATA_VALUE);
    };
    if readable.chars().count() <= MAX_STRING_LENGTH {
        return value.clone();
    }
    let start: String = readable.chars().take(MAX_STRING_LENGTH - 6).collect();
    Value::String(PhpString::from(format!("{start} [...]")))
}
