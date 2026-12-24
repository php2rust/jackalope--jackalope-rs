//! Upstream: jackalope/jackalope tests/Jackalope/Validation/Path/JackrabbitPathValidatorTest.php

use php2rs_jackalope_jackalope::validation::JackrabbitPathValidator;

use crate::validation_support as cases;

#[test]
fn testValidatePath() {
    let mut paths = [true; 14];
    paths[9..].fill(false);
    cases::validate_path(&JackrabbitPathValidator, [true, false, false], paths);
}

#[test]
fn testValidateName() {
    cases::validate_name(
        &JackrabbitPathValidator,
        [false, false, true, true, false, true],
        [true, true, true, true, false, false, false, false, false],
        [true; 5],
    );
}

#[test]
fn testDestPath() {
    cases::dest_path(&JackrabbitPathValidator);
}
