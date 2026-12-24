//! Upstream: jackalope/jackalope src/Jackalope/Query/RowIterator.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Thrown;
use php2rs_phpcr_phpcr::query::RowInterface;

use crate::query::RawRow;
use crate::{FactoryInterface, ObjectManager};

/// Goes through the rows of a result.
#[derive(Debug, Clone)]
pub struct RowIterator {
    factory: Arc<dyn FactoryInterface>,
    object_manager: Arc<ObjectManager>,
    rows: Arc<Vec<RawRow>>,
    offset: usize,
}

impl RowIterator {
    /// Starts at the first row.
    #[must_use]
    pub const fn new(
        factory: Arc<dyn FactoryInterface>,
        object_manager: Arc<ObjectManager>,
        rows: Arc<Vec<RawRow>>,
    ) -> Self {
        Self {
            factory,
            object_manager,
            rows,
            offset: 0,
        }
    }

    /// Goes to the row with this number.
    ///
    /// # Errors
    ///
    /// `OutOfBoundsException` when there is no such row.
    pub fn seek(&mut self, offset: usize) -> Result<(), Thrown> {
        self.offset = offset;
        if self.valid() {
            return Ok(());
        }
        Err(Thrown::new(
            "OutOfBoundsException",
            format!("invalid seek position ({offset})"),
            0,
        ))
    }

    /// The number of rows.
    #[must_use]
    pub fn len(&self) -> usize {
        self.rows.len()
    }

    /// Whether there are no rows.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }

    /// Goes to the first row.
    pub const fn rewind(&mut self) {
        self.offset = 0;
    }

    /// The present row, `None` after the last one.
    pub fn current(&self) -> Result<Option<Arc<dyn RowInterface>>, Thrown> {
        self.rows
            .get(self.offset)
            .map(|columns| self.factory.row(Arc::clone(&self.object_manager), columns))
            .transpose()
    }

    /// The number of the present row.
    #[must_use]
    pub const fn key(&self) -> usize {
        self.offset
    }

    /// Whether there is a present row.
    #[must_use]
    pub fn valid(&self) -> bool {
        self.offset < self.rows.len()
    }
}

impl Iterator for RowIterator {
    type Item = Result<Arc<dyn RowInterface>, Thrown>;

    fn next(&mut self) -> Option<Self::Item> {
        let row = self.current().transpose()?;
        self.offset += 1;
        Some(row)
    }
}
