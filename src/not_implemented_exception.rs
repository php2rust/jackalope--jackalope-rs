//! Upstream: jackalope/jackalope src/Jackalope/NotImplementedException.php

use php2rs_phpcr_phpcr::ExceptionClass;

/// A part of the specification that Jackalope does not have yet.
///
/// Upstream throws it for the same methods.
#[derive(Debug, Clone, Copy)]
pub struct NotImplementedException;

impl ExceptionClass for NotImplementedException {
    const CLASS: &str = "Jackalope\\NotImplementedException";
    const PARENT: &str = "RuntimeException";
}
