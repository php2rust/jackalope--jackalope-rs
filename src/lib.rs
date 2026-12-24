//! Port of `jackalope/jackalope`: an implementation of the PHP Content
//! Repository API that keeps its data with a transport. See `docs/port.md`
//! for the contract.
//!
//! Upstream: none

#![forbid(unsafe_code)]

#[cfg(doctest)]
#[doc = include_str!("../docs/port.md")]
struct PortExample;

mod binary_stream_wrapper;
mod factory;
mod factory_interface;
mod helper;
pub mod import_export;
pub mod item;
pub mod lock;
mod namespace_registry;
mod node;
mod node_path_iterator;
pub mod node_type;
mod not_implemented_exception;
mod object_manager;
pub mod observation;
mod property;
pub mod query;
mod raw_node;
pub mod repository;
pub mod session;
mod support;
pub mod transaction;
pub mod transport;
pub mod validation;
pub mod version;
mod workspace;

pub use binary_stream_wrapper::BinaryStreamWrapper;
pub use factory::Factory;
pub use factory_interface::{FactoryInterface, Object};
pub use helper::Helper;
pub use item::Item;
pub use namespace_registry::NamespaceRegistry;
pub use node::{Node, NodeClass};
pub use node_path_iterator::{NodePathIterator, NodesByPath};
pub use not_implemented_exception::NotImplementedException;
pub use object_manager::{NamedProperties, ObjectManager};
pub use property::Property;
pub use raw_node::{RawNode, RawValue};
pub use repository::{Repository, RepositoryOptions};
pub use session::Session;
pub use workspace::Workspace;
