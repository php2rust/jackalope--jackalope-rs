//! Upstream: jackalope/jackalope src/Jackalope/Validation/Path/SimplePathValidator.php

use std::sync::LazyLock;

use php2rs_compatibility_tools::regex::Pcre;

use crate::validation::AbstractRegexValidator;

const NAMESPACE: &str = "[-a-zA-Z0-9_]+";
const LOCAL_NAME: &str = "([-a-zA-Z0-9_\\s]+)?([-a-zA-Z0-9_])";

#[expect(
    clippy::expect_used,
    reason = "a constant pattern, which the tests of the validator compile"
)]
static NAME: LazyLock<Pcre> = LazyLock::new(|| {
    Pcre::new(format!("{{^(({NAMESPACE}):)?{LOCAL_NAME}$}}u").as_bytes()).expect("a valid pattern")
});

#[expect(
    clippy::expect_used,
    reason = "a constant pattern, which the tests of the validator compile"
)]
static PATH: LazyLock<Pcre> = LazyLock::new(|| {
    Pcre::new(format!("{{^((/|\\.\\./)?(({NAMESPACE}):)?{LOCAL_NAME})+$}}u").as_bytes())
        .expect("a valid pattern")
});

/// Accepts names of letters, digits, `-` and `_`, also with a space inside.
///
/// These paths work with every backend.
#[derive(Debug, Clone, Copy, Default)]
pub struct SimplePathValidator;

impl AbstractRegexValidator for SimplePathValidator {
    fn get_path_pattern(&self) -> &Pcre {
        &PATH
    }

    fn get_name_pattern(&self) -> &Pcre {
        &NAME
    }
}
