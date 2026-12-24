//! Upstream: jackalope/jackalope src/Jackalope/Validation/Path/JackrabbitPathValidator.php

use std::sync::LazyLock;

use php2rs_compatibility_tools::regex::Pcre;

use crate::validation::AbstractRegexValidator;

const PREFIX_START_CHAR: &str = "[:A-Z_a-z\\xC0-\\xD6\\xD8-\\xF6\\xF8-\\x{2FF}\\x{370}-\\x{37D}\\x{37F}-\\x{1FFF}\\x{200C}-\\x{200D}\\x{2070}-\\x{218F}\\x{2C00}-\\x{2FEF}\\x{3001}-\\x{D7FF}\\x{F900}-\\x{FDCF}\\x{FDF0}-\\x{FFFD}\\x{10000}-\\x{EFFFF}]";
const SIMPLE_CHAR_NEGATION: &str = "^/:\\[\\]\\*'\"";

/// The pattern of a name: an optional prefix and the local name.
fn name() -> String {
    let prefix = format!(
        "({PREFIX_START_CHAR}|[.\\-0-9\\xB7\\x{{0300}}-\\x{{036F}}\\x{{203F}}-\\x{{2040}}])*"
    );
    let simple_char = format!("[{SIMPLE_CHAR_NEGATION}]");
    let simple_char_no_space = format!("[{SIMPLE_CHAR_NEGATION}\\s]");
    format!("(({prefix}):)?{simple_char_no_space}({simple_char}*{simple_char})?")
}

#[expect(
    clippy::expect_used,
    reason = "a constant pattern, which the tests of the validator compile"
)]
static NAME: LazyLock<Pcre> =
    LazyLock::new(|| Pcre::new(format!("{{^{}$}}u", name()).as_bytes()).expect("a valid pattern"));

#[expect(
    clippy::expect_used,
    reason = "a constant pattern, which the tests of the validator compile"
)]
static PATH: LazyLock<Pcre> = LazyLock::new(|| {
    let element = format!("{}(\\[[1-9]\\d*\\])?", name());
    Pcre::new(format!("{{^(\\./|\\.\\./|/)?({element}/)*{element}/?$}}u").as_bytes())
        .expect("a valid pattern")
});

/// Accepts the paths that Jackrabbit accepts.
///
/// The patterns come from the class `PathParser` of Jackrabbit.
#[derive(Debug, Clone, Copy, Default)]
pub struct JackrabbitPathValidator;

impl AbstractRegexValidator for JackrabbitPathValidator {
    fn get_path_pattern(&self) -> &Pcre {
        &PATH
    }

    fn get_name_pattern(&self) -> &Pcre {
        &NAME
    }
}
