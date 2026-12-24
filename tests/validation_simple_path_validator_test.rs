//! Upstream: jackalope/jackalope tests/Jackalope/Validation/Path/SimplePathValidatorTest.php

use php2rs_jackalope_jackalope::validation::SimplePathValidator;

use crate::validation_support as cases;

#[test]
fn testValidatePath() {
    let mut paths = [false; 14];
    for valid in [0, 6, 7] {
        paths[valid] = true;
    }
    cases::validate_path(&SimplePathValidator, [true, false, false], paths);
}

#[test]
fn testValidateName() {
    cases::validate_name(
        &SimplePathValidator,
        [false, false, true, false, false, true],
        [false; 9],
        [false; 5],
    );
}

#[test]
fn testDestPath() {
    cases::dest_path(&SimplePathValidator);
}
