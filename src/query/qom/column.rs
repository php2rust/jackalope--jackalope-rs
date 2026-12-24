//! Upstream: jackalope/jackalope src/Jackalope/Query/QOM/Column.php

use php2rs_compatibility_tools::value::Thrown;
use php2rs_phpcr_phpcr::query::qom::ColumnInterface;

/// A column of the query result.
#[expect(clippy::struct_field_names, reason = "the names of upstream")]
#[derive(Debug, Clone)]
pub struct Column {
    selector_name: String,
    property_name: Option<String>,
    column_name: Option<String>,
}

impl Column {
    /// Makes a column. Without a property name it has all the properties of
    /// the selector.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` when only one of the two names is given.
    pub fn new(
        selector_name: &str,
        property_name: Option<&str>,
        column_name: Option<&str>,
    ) -> Result<Self, Thrown> {
        if property_name.is_none() != column_name.is_none() {
            return Err(Thrown::new(
                "InvalidArgumentException",
                "Either both propertyName and columnName must be both null, or both non-null.",
                0,
            ));
        }
        Ok(Self {
            selector_name: selector_name.to_owned(),
            property_name: property_name.map(str::to_owned),
            column_name: column_name.map(str::to_owned),
        })
    }
}

impl ColumnInterface for Column {
    fn get_selector_name(&self) -> &str {
        &self.selector_name
    }

    fn get_property_name(&self) -> Option<&str> {
        self.property_name.as_deref()
    }

    fn get_column_name(&self) -> Option<&str> {
        self.column_name.as_deref()
    }
}
