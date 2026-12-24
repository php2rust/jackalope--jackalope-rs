//! Upstream: jackalope/jackalope src/Jackalope/Factory.php

use std::collections::HashMap;
use std::fmt;
use std::sync::{Arc, RwLock, Weak};

use php2rs_compatibility_tools::value::Thrown;
use php2rs_phpcr_phpcr::poison::IgnorePoison;

use crate::factory_interface::{FactoryInterface, Object};
use crate::support::alive;

/// Makes an object from the arguments of its constructor. The factory comes
/// first for the classes in the namespace `Jackalope`.
type Constructor =
    Arc<dyn Fn(Option<&Arc<Factory>>, &[Object]) -> Result<Object, Thrown> + Send + Sync>;

/// The factory that makes the classes of this package.
///
/// Rust cannot find a class by its name. So [`FactoryInterface::get`] knows
/// only the classes of [`Self::register`].
pub struct Factory {
    this: Weak<Self>,
    constructors: RwLock<HashMap<String, Constructor>>,
}

impl fmt::Debug for Factory {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Factory").finish_non_exhaustive()
    }
}

impl Factory {
    /// Makes the factory.
    #[must_use]
    pub fn new() -> Arc<Self> {
        Arc::new_cyclic(|this| Self {
            this: Weak::clone(this),
            constructors: RwLock::default(),
        })
    }

    /// Tells how to make an object of a class, for
    /// [`FactoryInterface::get`].
    pub fn register(
        &self,
        name: &str,
        constructor: impl Fn(Option<&Arc<Self>>, &[Object]) -> Result<Object, Thrown>
        + Send
        + Sync
        + 'static,
    ) {
        self.constructors
            .write()
            .ignore_poison()
            .insert(name.to_owned(), Arc::new(constructor));
    }

    fn constructor(&self, name: &str) -> Option<Constructor> {
        self.constructors.read().ignore_poison().get(name).cloned()
    }
}

impl FactoryInterface for Factory {
    fn get(&self, name: &str, params: &[Object]) -> Result<Object, Thrown> {
        let own_name = format!("Jackalope\\{name}");
        let (name, constructor) = self
            .constructor(&own_name)
            .map(|constructor| (own_name.as_str(), constructor))
            .or_else(|| Some((name, self.constructor(name)?)))
            .ok_or_else(|| {
                Thrown::new(
                    "InvalidArgumentException",
                    format!(
                        "Neither class Jackalope\\{name} nor class {name} found. Please check your autoloader and the spelling of {name}"
                    ),
                    0,
                )
            })?;
        if name.starts_with("Jackalope\\") {
            return constructor(Some(&alive(&self.this)?), params);
        }
        constructor(None, params)
    }
}
