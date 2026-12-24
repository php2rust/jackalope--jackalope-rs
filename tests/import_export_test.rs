//! Upstream: jackalope/jackalope tests/Jackalope/ImportExport/ImportExportTest.php

use php2rs_jackalope_jackalope::import_export::ImportExport;

/// `escapeDataProvider()`: the name, and the name in the XML.
const NAMES: [(&str, &str); 12] = [
    // The escaped characters
    (" ", "_x0020_"),
    ("<", "_x003c_"),
    (">", "_x003e_"),
    ("\"", "_x0022_"),
    ("'", "_x0027_"),
    // Some test data from the JCR-specs
    ("My Documents", "My_x0020_Documents"),
    ("My_Documents", "My_Documents"),
    ("My_x0020Documents", "My_x005f_x0020Documents"),
    ("My_x0020_Documents", "My_x005f_x0020_Documents"),
    ("My_x0020 Documents", "My_x005f_x0020_x0020_Documents"),
    // Some combinations
    ("My \"Documents\"", "My_x0020__x0022_Documents_x0022_"),
    (
        "<My 'Documents'>",
        "_x003c_My_x0020__x0027_Documents_x0027__x003e_",
    ),
];

#[test]
fn testEscapeXmlName() {
    for (name, escaped) in NAMES {
        assert_eq!(ImportExport::escape_xml_name(name), escaped);
    }
}

#[test]
fn testUnescapeXmlName() {
    for (name, escaped) in NAMES {
        assert_eq!(ImportExport::unescape_xml_name(escaped), name);
    }
}
