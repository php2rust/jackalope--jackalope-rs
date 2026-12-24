//! Upstream: jackalope/jackalope src/Jackalope/Validation/PathValidatorInterface.php

use std::fmt;

use php2rs_compatibility_tools::value::Thrown;

/// Checks whether paths and names are valid.
///
/// A path can be valid for one backend and not for another, so there can be
/// many validators. Each method gives an `InvalidPathException` for a path
/// or a name that is not valid.
pub trait PathValidatorInterface: fmt::Debug + Send + Sync {
    /// Checks a path, relative or absolute.
    fn validate_path(&self, path: &str) -> Result<(), Thrown>;

    /// Checks an absolute path.
    fn validate_abs_path(&self, abs_path: &str) -> Result<(), Thrown>;

    /// Checks the path of a destination: it is absolute and does not end
    /// with an index.
    fn validate_dest_path(&self, dest_path: &str) -> Result<(), Thrown>;

    /// Checks the name of a node or a property.
    fn validate_name(&self, name: &str) -> Result<(), Thrown>;
}
