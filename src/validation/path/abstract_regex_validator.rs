//! Upstream: jackalope/jackalope src/Jackalope/Validation/Path/AbstractRegexValidator.php

use std::fmt;

use php2rs_compatibility_tools::regex::Pcre;
use php2rs_compatibility_tools::value::Thrown;
use php2rs_phpcr_phpcr::ExceptionClass;

use crate::validation::{InvalidPathException, PathValidatorInterface};

/// A validator with one regular expression for paths and one for names.
///
/// A type that implements this trait is a [`PathValidatorInterface`].
pub trait AbstractRegexValidator: fmt::Debug + Send + Sync {
    /// The regular expression for a path.
    fn get_path_pattern(&self) -> &Pcre;

    /// The regular expression for a name.
    fn get_name_pattern(&self) -> &Pcre;
}

impl<T: AbstractRegexValidator> PathValidatorInterface for T {
    fn validate_path(&self, path: &str) -> Result<(), Thrown> {
        if is_match(self.get_path_pattern(), path) {
            return Ok(());
        }
        Err(InvalidPathException::thrown(format!(
            "Path \"{path}\" is not valid"
        )))
    }

    fn validate_abs_path(&self, abs_path: &str) -> Result<(), Thrown> {
        if !abs_path.starts_with('/') {
            return Err(InvalidPathException::thrown(format!(
                "Path \"{abs_path}\" is not absolute"
            )));
        }
        self.validate_path(abs_path)
    }

    fn validate_dest_path(&self, dest_path: &str) -> Result<(), Thrown> {
        self.validate_abs_path(dest_path)?;
        if dest_path.ends_with(']') {
            return Err(InvalidPathException::thrown(format!(
                "Destination path \"{dest_path}\" must not end with an index"
            )));
        }
        Ok(())
    }

    fn validate_name(&self, name: &str) -> Result<(), Thrown> {
        if is_match(self.get_name_pattern(), name) {
            return Ok(());
        }
        Err(InvalidPathException::thrown(format!(
            "Name \"{name}\" is not valid"
        )))
    }
}

/// `1 === preg_match(...)`: a match that fails, for example because of its
/// limits, is no match.
fn is_match(pattern: &Pcre, text: &str) -> bool {
    pattern.is_match(text.as_bytes()).unwrap_or(false)
}
