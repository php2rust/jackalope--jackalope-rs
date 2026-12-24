//! Upstream: jackalope/jackalope src/Jackalope/Validation/Exception/InvalidPathException.php

use php2rs_compatibility_tools::value::{PhpString, Thrown};
use php2rs_phpcr_phpcr::{ExceptionClass, exception};

/// A path or a name is not valid.
#[derive(Debug, Clone, Copy)]
pub struct InvalidPathException;

impl ExceptionClass for InvalidPathException {
    const CLASS: &str = "Jackalope\\Validation\\Exception\\InvalidPathException";
    const PARENT: &str = "PHPCR\\ValueFormatException";

    fn thrown(message: impl Into<PhpString>) -> Thrown {
        exception::register(Self::CLASS, Self::PARENT);
        Thrown::new(Self::CLASS, message, 0)
    }
}
