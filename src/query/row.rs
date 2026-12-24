//! Upstream: jackalope/jackalope src/Jackalope/Query/Row.php

use std::sync::Arc;

use indexmap::IndexMap;
use php2rs_compatibility_tools::value::numeric::float_cast;
use php2rs_compatibility_tools::value::{Key, PhpArray, Thrown, Value};
use php2rs_phpcr_phpcr::query::RowInterface;
use php2rs_phpcr_phpcr::{
    ExceptionClass, ItemNotFoundException, NamedIter, NodeInterface, RepositoryException,
    named_items,
};

use crate::query::RawColumn;
use crate::support::text;
use crate::{NodeClass, ObjectManager};

/// One row of a result.
#[derive(Debug)]
pub struct Row {
    object_manager: Arc<ObjectManager>,
    /// The columns without those for the path and the score.
    columns: Vec<(String, Value)>,
    /// The scores by selector.
    score: IndexMap<String, f64>,
    /// The paths by selector.
    path: IndexMap<String, Option<String>>,
    /// The values by selector and name.
    values: IndexMap<String, IndexMap<String, Value>>,
    default_selector_name: String,
}

impl Row {
    /// Makes the row from the columns of the transport.
    ///
    /// # Errors
    ///
    /// The `TypeError` of PHP when there is no column for the path.
    pub fn new(object_manager: Arc<ObjectManager>, raw: &[RawColumn]) -> Result<Self, Thrown> {
        let mut columns = Vec::new();
        let mut score = IndexMap::new();
        let mut path = IndexMap::new();
        let mut values: IndexMap<String, IndexMap<String, Value>> = IndexMap::new();
        for column in raw {
            // Some transports have the selector in the name and also in its
            // own field.
            let (selector_name, name) = column.name.split_once('.').unwrap_or_else(|| {
                (
                    column.selector_name.as_deref().unwrap_or_default(),
                    &column.name,
                )
            });
            let selector_name = selector_name.to_owned();
            match name {
                "jcr:score" => {
                    score.insert(selector_name, float_cast(&column.value));
                }
                "jcr:path" => {
                    let value = match &column.value {
                        Value::Null => None,
                        value => Some(text(value)?),
                    };
                    path.insert(selector_name, value);
                }
                name => {
                    columns.push((name.to_owned(), column.value.clone()));
                    values
                        .entry(selector_name)
                        .or_default()
                        .insert(name.to_owned(), column.value.clone());
                }
            }
        }
        let default_selector_name: String = path.keys().next().cloned().ok_or_else(|| {
            Thrown::new(
                "TypeError",
                "Cannot assign null to property Jackalope\\Query\\Row::$defaultSelectorName of type string",
                0,
            )
        })?;
        if let Some(unnamed) = values.get("").cloned() {
            values
                .entry(default_selector_name.clone())
                .or_default()
                .extend(unnamed);
            values.shift_remove("");
        }
        Ok(Self {
            object_manager,
            columns,
            score,
            path,
            values,
            default_selector_name,
        })
    }
}

impl RowInterface for Row {
    fn get_values(&self) -> Result<PhpArray, Thrown> {
        Ok(self
            .values
            .iter()
            .flat_map(|(selector_name, columns)| {
                columns.iter().map(move |(name, value)| {
                    (
                        Key::from(format!("{selector_name}.{name}").as_str()),
                        value.clone(),
                    )
                })
            })
            .collect())
    }

    fn get_value(&self, column_name: &str) -> Result<Value, Thrown> {
        let column_name = if column_name.contains('.') {
            column_name.to_owned()
        } else {
            format!("{}.{column_name}", self.default_selector_name)
        };
        let values = self.get_values()?;
        let value = values
            .get(&Key::from(column_name.as_str()))
            .ok_or_else(|| {
                ItemNotFoundException::thrown(format!("Column '{column_name}' not found"))
            })?;
        // JSR-283 6.7.39 says that a query gives only properties with one
        // value. Many texts become one text. For boolean and binary values
        // there is no such rule, so they become null.
        let Value::Array(list) = value else {
            return Ok(value.clone());
        };
        if !matches!(
            list.get(&Key::Int(0)),
            Some(Value::Int(_) | Value::Float(_) | Value::String(_))
        ) {
            return Ok(Value::Null);
        }
        let texts = list.values().map(text).collect::<Result<Vec<_>, _>>()?;
        Ok(Value::string(texts.join(" ")))
    }

    fn get_node(
        &self,
        selector_name: Option<&str>,
    ) -> Result<Option<Arc<dyn NodeInterface>>, Thrown> {
        match self.get_path(selector_name)?.as_deref() {
            // The row of an outer join can have no path.
            None | Some("" | "0") => Ok(None),
            Some(path) => {
                let node = self
                    .object_manager
                    .get_node_by_path(path, NodeClass::Node)?;
                Ok(Some(node))
            }
        }
    }

    fn get_path(&self, selector_name: Option<&str>) -> Result<Option<String>, Thrown> {
        let selector_name = selector_name.unwrap_or(&self.default_selector_name);
        self.path.get(selector_name).cloned().ok_or_else(|| {
            RepositoryException::thrown(format!(
                "Attempting to get the path for a non existent selector: {selector_name}"
            ))
        })
    }

    fn get_score(&self, selector_name: Option<&str>) -> Result<f64, Thrown> {
        let selector_name = selector_name.unwrap_or(&self.default_selector_name);
        self.score.get(selector_name).copied().ok_or_else(|| {
            RepositoryException::thrown(format!(
                "Attempting to get the score for a non existent selector: {selector_name}"
            ))
        })
    }

    fn get_iterator(&self) -> Result<NamedIter<Value>, Thrown> {
        Ok(named_items(self.columns.clone()))
    }
}
