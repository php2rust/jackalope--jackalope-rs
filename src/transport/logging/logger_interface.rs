//! Upstream: jackalope/jackalope src/Jackalope/Transport/Logging/LoggerInterface.php

use std::fmt;

use php2rs_compatibility_tools::value::PhpArray;

/// Gets the calls to a transport.
pub trait LoggerInterface: fmt::Debug + Send + Sync {
    /// A call starts: the name of the method in PHP, its arguments and
    /// information about the transport.
    fn start_call(&self, method: &str, params: Option<PhpArray>, env: Option<PhpArray>);

    /// The last call ended without an error.
    fn stop_call(&self);
}
