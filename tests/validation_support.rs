//! Upstream: jackalope/jackalope tests/Jackalope/Validation/PathValidatorTestCase.php

use std::iter;

use php2rs_compatibility_tools::value::Thrown;
use php2rs_jackalope_jackalope::validation::{InvalidPathException, PathValidatorInterface};
use php2rs_phpcr_phpcr::{ExceptionClass, ValueFormatException};

use crate::support::throws;

#[track_caller]
fn assert_valid<E: ExceptionClass>(result: Result<(), Thrown>, valid: bool, text: &str) {
    if valid {
        assert!(result.is_ok(), "{text:?} is valid: {result:?}");
    } else {
        assert!(result.is_err(), "{text:?} is not valid");
        throws::<E>(result);
    }
}

/// `testValidatePath()` with `provideValidatePath()`: first the three
/// absolute paths, then the others.
pub fn validate_path(
    validator: &dyn PathValidatorInterface,
    absolute: [bool; 3],
    paths: [bool; 14],
) {
    for (path, valid) in iter::zip(["/foo/bar", "foo/bar", "foo"], absolute) {
        assert_valid::<ValueFormatException>(validator.validate_abs_path(path), valid, path);
    }
    let texts = [
        "../foo/bar",
        ".../foo/bar",
        "foo ",
        "foo/",
        "foo/bar[2]",
        "foo[1]/bar[2]",
        "12345/6789",
        "foo:bar/bar:foo",
        "foo:!bar/bar:foo",
        " /foo",
        "[]foo",
        "    ",
        "/",
        "!foo:!bar/bar:foo",
    ];
    for (path, valid) in iter::zip(texts, paths) {
        assert_valid::<ValueFormatException>(validator.validate_path(path), valid, path);
    }
}

/// `testValidateName()` with `provideValidateName()`: the answers for the
/// normal names, for the characters in a namespace, and for the ones in a
/// local name. `\u10000` and `\u10FFFF` are two characters in JSON.
pub fn validate_name(
    validator: &dyn PathValidatorInterface,
    normal: [bool; 6],
    namespaces: [bool; 9],
    local_names: [bool; 5],
) {
    let texts = [
        "this is invalid:foobar",
        "/this/is/a/path", // path charaters
        "this:is valid",
        "Thisisvalidtoo!",
        "Thisisvalidtoo!:foobar", // ! not allowed in namespace
        "this is something",
    ];
    for (name, valid) in iter::zip(texts, normal) {
        assert_valid::<ValueFormatException>(validator.validate_name(name), valid, name);
    }
    // strange characters in namespace
    let texts = [
        "\u{D7FF}:foo",
        "\u{FFFD}:foo",
        "\u{1000}0:foo",
        "\u{10FF}FF:foo",
        "\u{1}:foo",
        "\u{2}:foo",
        "\u{3}:foo",
        "\u{8}:foo",
        "\u{FFFF}:foo",
    ];
    for (name, valid) in iter::zip(texts, namespaces) {
        assert_valid::<ValueFormatException>(validator.validate_name(name), valid, name);
    }
    // strange characters in name
    let texts = [
        "foo:\u{1}",
        "foo:\u{2}",
        "foo:\u{3}",
        "foo:\u{8}",
        "foo:\u{FFFD}",
    ];
    for (name, valid) in iter::zip(texts, local_names) {
        assert_valid::<ValueFormatException>(validator.validate_name(name), valid, name);
    }
}

/// `testDestPath()` with `provideDestPath()`.
pub fn dest_path(validator: &dyn PathValidatorInterface) {
    for (path, valid) in [
        ("/path/to[0]", false),
        ("path/to/something", false),
        ("", false),
        ("/path/to/this", true),
    ] {
        assert_valid::<InvalidPathException>(validator.validate_dest_path(path), valid, path);
    }
}
