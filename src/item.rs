//! Upstream: jackalope/jackalope src/Jackalope/Item.php

use std::any::Any;
use std::ptr;
use std::sync::{Arc, Mutex, MutexGuard, Weak};

use php2rs_compatibility_tools::value::Thrown;
use php2rs_phpcr_phpcr::node_type::{ItemDefinitionInterface, NodeTypeInterface};
use php2rs_phpcr_phpcr::poison::IgnorePoison;
use php2rs_phpcr_phpcr::repository_interface::OPTION_TRANSACTIONS_SUPPORTED;
use php2rs_phpcr_phpcr::{
    ExceptionClass, InvalidItemStateException, Item as PhpcrItem, ItemInterface,
    ItemNotFoundException, ItemVisitorInterface, NodeInterface, RepositoryException,
    SessionInterface,
};
use php2rs_phpcr_phpcr_utils::PathHelper;

use crate::node::NodeClass;
use crate::support::alive;
use crate::{FactoryInterface, Node, NotImplementedException, ObjectManager, Property};

/// What the session knows about an item.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    /// The item is not in the backend yet.
    New = 0,
    /// The item must be read from the backend before its next use.
    Dirty = 1,
    /// The item is as in the backend.
    Clean = 2,
    /// The item has changes that are not saved.
    Modified = 3,
    /// The item is deleted, and cannot be used.
    Deleted = 4,
}

/// The data that each item has.
#[derive(Debug)]
pub struct ItemCore {
    factory: Arc<dyn FactoryInterface>,
    session: Weak<dyn SessionInterface>,
    object_manager: Weak<ObjectManager>,
    data: Mutex<ItemData>,
}

#[derive(Debug)]
struct ItemData {
    state: State,
    /// The state after the item was read again.
    post_dirty: Option<State>,
    /// The state at the start of the transaction.
    saved: Option<State>,
    keep_changes: bool,
    name: String,
    path: String,
    /// The path in the backend when the item is moved and not saved.
    old_path: Option<String>,
    parent_path: Option<String>,
    depth: i64,
}

impl ItemData {
    /// The states of a transaction are described at
    /// [`Item::rollback_transaction`].
    fn set_state(&mut self, state: State) {
        self.state = state;
        // An item that was clean and is changed in the transaction must be
        // modified after a rollback.
        if state == State::Modified && self.saved == Some(State::Clean) {
            self.saved = Some(State::Modified);
        }
    }

    fn set_path(&mut self, path: &str) -> Result<(), Thrown> {
        self.depth = if path == "/" {
            0
        } else {
            i64::try_from(path.matches('/').count()).unwrap_or(i64::MAX)
        };
        self.name = PathHelper::get_node_name(path)?;
        self.parent_path = if self.depth == 0 {
            None
        } else {
            Some(PathHelper::get_parent_path(path)?)
        };
        path.clone_into(&mut self.path);
        Ok(())
    }
}

impl ItemCore {
    /// Makes the data of an item at this path. A `new` item is not in the
    /// backend yet.
    pub fn new(
        factory: &Arc<dyn FactoryInterface>,
        path: &str,
        session: &Arc<dyn SessionInterface>,
        object_manager: &Arc<ObjectManager>,
        new: bool,
    ) -> Result<Self, Thrown> {
        let mut data = ItemData {
            state: if new { State::New } else { State::Clean },
            post_dirty: None,
            saved: None,
            keep_changes: false,
            name: String::new(),
            path: String::new(),
            old_path: None,
            parent_path: None,
            depth: 0,
        };
        if !new
            && session
                .get_repository()?
                .get_descriptor(OPTION_TRANSACTIONS_SUPPORTED)?
                .is_truthy()
            && session
                .get_workspace()?
                .get_transaction_manager()?
                .in_transaction()?
        {
            // The state for a rollback.
            data.saved = Some(State::Clean);
        }
        data.set_path(path)?;
        Ok(Self {
            factory: Arc::clone(factory),
            session: Arc::downgrade(session),
            object_manager: Arc::downgrade(object_manager),
            data: Mutex::new(data),
        })
    }

    fn data(&self) -> MutexGuard<'_, ItemData> {
        self.data.lock().ignore_poison()
    }

    /// The factory that made the item.
    #[must_use]
    pub const fn factory(&self) -> &Arc<dyn FactoryInterface> {
        &self.factory
    }

    /// The session of the item.
    pub fn session(&self) -> Result<Arc<dyn SessionInterface>, Thrown> {
        alive(&self.session)
    }

    /// The object manager of the session.
    pub fn object_manager(&self) -> Result<Arc<ObjectManager>, Thrown> {
        alive(&self.object_manager)
    }

    /// The path, also of an item that is dirty or deleted.
    #[must_use]
    pub fn path(&self) -> String {
        self.data().path.clone()
    }

    /// The name, also of an item that is dirty or deleted.
    #[must_use]
    pub fn name(&self) -> String {
        self.data().name.clone()
    }

    /// The path of the parent. The root node has none.
    #[must_use]
    pub fn parent_path(&self) -> Option<String> {
        self.data().parent_path.clone()
    }

    /// The path in the backend, when the item is moved and not saved.
    #[must_use]
    pub fn old_path(&self) -> Option<String> {
        self.data().old_path.clone()
    }

    /// The state of the item.
    #[must_use]
    pub fn state(&self) -> State {
        self.data().state
    }

    pub(crate) fn set_state(&self, state: State) {
        self.data().set_state(state);
    }

    pub(crate) fn set_dirty(
        &self,
        keep_changes: bool,
        target: Option<State>,
    ) -> Result<(), Thrown> {
        let mut data = self.data();
        let target = target.unwrap_or(if keep_changes {
            data.state
        } else {
            State::Clean
        });
        match target {
            State::Dirty => {}
            State::Clean | State::Modified => data.post_dirty = Some(target),
            State::New | State::Deleted => {
                return Err(RepositoryException::thrown(format!(
                    "Setting item {} dirty in state {} is not expected",
                    data.path, data.state as i64
                )));
            }
        }
        data.keep_changes = keep_changes;
        data.set_state(State::Dirty);
        drop(data);
        Ok(())
    }

    fn is_modified(&self) -> bool {
        let data = self.data();
        data.state == State::Modified
            || data.state == State::Dirty && data.post_dirty == Some(State::Modified)
    }

    fn rollback_transaction(&self) {
        let mut data = self.data();
        let saved = data.saved.take().unwrap_or(State::New);
        data.state = match (saved, data.state) {
            // Cases 1 and 2.
            (State::Deleted, _) | (_, State::Deleted) => State::Deleted,
            // Case 3.
            (State::New, _) => State::New,
            // Cases 4 and 5.
            (State::Modified, _) | (_, State::Modified) => State::Modified,
            // Cases 6 and 7, see `ItemData::set_state()`, and case 8. A new
            // item cannot be clean before; upstream keeps its state.
            (State::Clean, state) => state,
            // Case 9.
            (State::Dirty, _) => State::Dirty,
        };
    }
}

/// An item of the tree: a node or a property.
///
/// Upstream has an abstract class. Here each kind of item has an
/// [`ItemCore`] with the common data, and the methods that a subclass
/// replaces can be replaced here too.
pub trait Item: ItemInterface {
    /// The common data.
    fn core(&self) -> &ItemCore;

    /// The item for a test of its type.
    fn as_any(&self) -> &dyn Any;

    /// The item itself.
    fn to_item(&self) -> Result<PhpcrItem, Thrown>;

    /// Reads the item from the backend again.
    ///
    /// `internal` tells that the object manager asks for it, and not the
    /// user.
    #[expect(
        clippy::fn_params_excessive_bools,
        reason = "the parameters of upstream"
    )]
    fn refresh(&self, keep_changes: bool, internal: bool) -> Result<(), Thrown>;

    /// Sets the path. `is_move` tells that the item is moved in the session.
    fn set_path(&self, path: &str, is_move: bool) -> Result<(), Thrown> {
        set_path(self, path, is_move)
    }

    /// Whether the item is moved and not saved.
    fn is_moved(&self) -> bool {
        self.core().data().old_path.is_some()
    }

    /// Whether the item must be read again before its next use.
    fn is_dirty(&self) -> bool {
        self.core().state() == State::Dirty
    }

    /// Whether the item is deleted.
    fn is_deleted(&self) -> bool {
        self.core().state() == State::Deleted
    }

    /// Whether the item is as in the backend.
    fn is_clean(&self) -> bool {
        self.core().state() == State::Clean
    }

    /// The state of the item.
    fn get_state(&self) -> State {
        self.core().state()
    }

    /// Tells that the item has changes. A new item stays new.
    fn set_modified(&self) -> Result<(), Thrown> {
        set_modified(self);
        Ok(())
    }

    /// Tells that the item must be read again before its next use.
    ///
    /// After that it has the state `target_state`. Without one, it is clean,
    /// or has its present state when the changes are kept.
    ///
    /// # Errors
    ///
    /// `RepositoryException` for a new or deleted item with `keep_changes`.
    fn set_dirty(&self, keep_changes: bool, target_state: Option<State>) -> Result<(), Thrown> {
        self.core().set_dirty(keep_changes, target_state)
    }

    /// Tells that the item is deleted.
    fn set_deleted(&self) {
        self.core().set_state(State::Deleted);
    }

    /// Tells that the item is as in the backend.
    fn set_clean(&self) {
        self.core().set_state(State::Clean);
    }

    /// Tells that the changes of the item are in the backend.
    fn confirm_saved(&self) -> Result<(), Thrown> {
        confirm_saved(self)
    }

    /// Reads a dirty item from the backend again.
    ///
    /// # Errors
    ///
    /// `InvalidItemStateException` for a deleted item.
    fn check_state(&self) -> Result<(), Thrown> {
        let core = self.core();
        if self.is_dirty() {
            let keep_changes = core.data().keep_changes;
            self.refresh(keep_changes, false)?;
            let mut data = core.data();
            if data.state == State::Dirty {
                let state = data
                    .post_dirty
                    .ok_or_else(|| RepositoryException::thrown("Invalid state [-1]"))?;
                data.set_state(state);
            }
            data.keep_changes = false;
            data.post_dirty = None;
        }
        if self.is_deleted() {
            return Err(InvalidItemStateException::thrown(format!(
                "Item {} is deleted",
                core.path()
            )));
        }
        Ok(())
    }

    /// Keeps the state for a rollback.
    fn begin_transaction(&self) {
        begin_transaction(self);
    }

    /// Forgets the state for a rollback.
    fn commit_transaction(&self) {
        commit_transaction(self);
    }

    /// Sets the state after a rollback.
    ///
    /// The state follows from the one before the transaction and the one at
    /// its end:
    ///
    /// | case | before   | at the end | after the rollback |
    /// |------|----------|------------|--------------------|
    /// | 1    | any      | deleted    | deleted            |
    /// | 2    | deleted  | any        | deleted            |
    /// | 3    | new      | any        | new                |
    /// | 4    | any      | modified   | modified           |
    /// | 5    | modified | any        | modified           |
    /// | 6    | clean    | clean      | clean, when the item did not change in the transaction |
    /// | 7    | clean    | clean      | modified, when the item changed in the transaction |
    /// | 8    | clean    | dirty      | dirty              |
    /// | 9    | dirty    | clean      | dirty              |
    fn rollback_transaction(&self) {
        rollback_transaction(self);
    }
}

/// `Item::setPath()`, for the classes that replace it.
pub fn set_path<T: Item + ?Sized>(item: &T, path: &str, is_move: bool) -> Result<(), Thrown> {
    if is_move && !item.is_moved() {
        match item.check_state() {
            // The item can be a child that was removed in the backend.
            Err(error) if InvalidItemStateException::is_class_of(&error) => return Ok(()),
            result => result?,
        }
        let mut data = item.core().data();
        data.old_path = Some(data.path.clone());
    }
    item.core().data().set_path(path)
}

/// `Item::setModified()`, for the classes that replace it.
pub fn set_modified<T: Item + ?Sized>(item: &T) {
    let mut data = item.core().data();
    if data.state != State::New {
        data.set_state(State::Modified);
    }
}

/// `Item::confirmSaved()`, for the classes that replace it.
pub fn confirm_saved<T: Item + ?Sized>(item: &T) -> Result<(), Thrown> {
    item.core().data().old_path = None;
    item.set_dirty(false, Some(State::Clean))
}

/// `Item::beginTransaction()`, for the classes that replace it.
pub fn begin_transaction<T: Item + ?Sized>(item: &T) {
    let mut data = item.core().data();
    data.saved = Some(data.state);
}

/// `Item::commitTransaction()`, for the classes that replace it.
pub fn commit_transaction<T: Item + ?Sized>(item: &T) {
    item.core().data().saved = None;
}

/// `Item::rollbackTransaction()`, for the classes that replace it.
pub fn rollback_transaction<T: Item + ?Sized>(item: &T) {
    item.core().rollback_transaction();
}

/// `Item::getPath()`.
pub fn get_path<T: Item + ?Sized>(item: &T) -> Result<String, Thrown> {
    item.check_state()?;
    Ok(item.core().path())
}

/// `Item::getName()`.
pub fn get_name<T: Item + ?Sized>(item: &T) -> Result<String, Thrown> {
    item.check_state()?;
    Ok(item.core().name())
}

/// `Item::getAncestor()`.
pub fn get_ancestor<T: Item + ?Sized>(item: &T, depth: i64) -> Result<PhpcrItem, Thrown> {
    item.check_state()?;
    let own_depth = item.core().data().depth;
    if depth < 0 || depth > own_depth {
        return Err(ItemNotFoundException::thrown(format!(
            "Depth must be between 0 and {own_depth} for this Item"
        )));
    }
    if depth == own_depth {
        return item.to_item();
    }
    let path = item.core().path();
    let segments: Vec<&str> = path
        .split('/')
        .skip(1)
        .take(usize::try_from(depth).unwrap_or_default())
        .collect();
    let ancestor = item
        .core()
        .object_manager()?
        .get_node_by_path(&format!("/{}", segments.join("/")), NodeClass::Node)?;
    Ok(PhpcrItem::Node(ancestor))
}

/// `Item::getParent()`.
pub fn get_parent<T: Item + ?Sized>(item: &T) -> Result<Arc<Node>, Thrown> {
    item.check_state()?;
    let path = item
        .core()
        .parent_path()
        .ok_or_else(|| ItemNotFoundException::thrown("The root node has no parent"))?;
    item.core()
        .object_manager()?
        .get_node_by_path(&path, NodeClass::Node)
}

/// `Item::getDepth()`.
pub fn get_depth<T: Item + ?Sized>(item: &T) -> Result<i64, Thrown> {
    item.check_state()?;
    Ok(item.core().data().depth)
}

/// `Item::getSession()`.
pub fn get_session<T: Item + ?Sized>(item: &T) -> Result<Arc<dyn SessionInterface>, Thrown> {
    item.check_state()?;
    item.core().session()
}

/// `Item::isNew()`.
pub fn is_new<T: Item + ?Sized>(item: &T) -> bool {
    item.core().state() == State::New
}

/// `Item::isModified()`.
pub fn is_modified<T: Item + ?Sized>(item: &T) -> bool {
    item.core().is_modified()
}

/// `Item::isSame()`.
///
/// # Errors
///
/// `NotImplementedException` for an item that is no [`Node`](crate::Node)
/// and no [`Property`](crate::Property).
pub fn is_same<T: Item + ?Sized>(item: &T, other: &PhpcrItem) -> Result<bool, Thrown> {
    item.check_state()?;
    let this = item.to_item()?;
    if this.same_object(other) {
        return Ok(true);
    }
    if item.class() != other.as_item().class() {
        return Ok(false);
    }
    let (session, other_session) = (item.core().session()?, other.as_item().get_session()?);
    if !ptr::addr_eq(
        Arc::as_ptr(&session.get_repository()?),
        Arc::as_ptr(&other_session.get_repository()?),
    ) || !ptr::addr_eq(
        Arc::as_ptr(&session.get_workspace()?),
        Arc::as_ptr(&other_session.get_workspace()?),
    ) {
        return Ok(false);
    }
    let own: &dyn Any = item.as_any();
    if let (true, Some(node), Some(other)) = (own.is::<Node>(), this.as_node(), other.as_node()) {
        return Ok(node.get_identifier()? == other.get_identifier()?);
    }
    if own.is::<Property>() {
        let other = other.as_item();
        return Ok(item.core().name() == other.get_name()?
            && get_parent(item)?.is_same(&PhpcrItem::Node(other.get_parent()?))?);
    }
    Err(NotImplementedException::thrown(format!(
        "Item::isSame for Item of class {} is not implemented",
        item.class()
    )))
}

/// `Item::accept()`.
pub fn accept<T: Item + ?Sized>(
    item: &T,
    visitor: &mut dyn ItemVisitorInterface,
) -> Result<(), Thrown> {
    item.check_state()?;
    visitor.visit(&item.to_item()?)
}

/// `Item::remove()`, for the classes that replace it.
pub fn remove<T: Item + ?Sized>(item: &T) -> Result<(), Thrown> {
    item.check_state()?;
    if get_depth(item)? == 0 {
        return Err(RepositoryException::thrown("Cannot remove root node"));
    }
    let core = item.core();
    let object_manager = core.object_manager()?;
    match item.to_item()? {
        PhpcrItem::Property(property) => {
            let parent_path = core.parent_path().unwrap_or_default();
            object_manager.remove_item(&parent_path, Some(&property))?;
        }
        PhpcrItem::Node(_) => object_manager.remove_item(&core.path(), None)?,
    }
    item.set_deleted();
    Ok(())
}

/// `Item::findItemDefinition()`: the definition of this item in the types
/// of the parent. `definitions` gives the definitions of one type.
pub(crate) fn find_item_definition<T, D>(
    item: &T,
    definitions: impl Fn(&dyn NodeTypeInterface) -> Result<Vec<Arc<D>>, Thrown>,
) -> Result<Arc<D>, Thrown>
where
    T: Item + ?Sized,
    D: ItemDefinitionInterface + ?Sized,
{
    let mut fallback = None;
    let mut types = get_parent(item)?.get_mixin_node_types()?;
    types.push(get_parent(item)?.get_primary_node_type()?);
    let name = item.core().name();
    for node_type in types {
        for candidate in definitions(node_type.as_ref())? {
            match candidate.get_name() {
                Some(candidate_name) if candidate_name == name => return Ok(candidate),
                // Two wildcards are hopefully the same. Look further for a
                // definition with the name.
                Some(candidate_name) if candidate_name == "*" => {
                    fallback.get_or_insert(candidate);
                }
                _ => {}
            }
        }
    }
    fallback.ok_or_else(|| {
        RepositoryException::thrown(format!(
            "Found no definition for item {}, this should not be possible",
            item.core().path()
        ))
    })
}

/// `ItemInterface` without `remove()`, `isNode()` and the name of the class,
/// which the kinds of items have themselves.
macro_rules! forward_item {
    () => {
        fn get_path(&self) -> Result<String, Thrown> {
            item::get_path(self)
        }

        fn get_name(&self) -> Result<String, Thrown> {
            item::get_name(self)
        }

        fn get_ancestor(&self, depth: i64) -> Result<PhpcrItem, Thrown> {
            item::get_ancestor(self, depth)
        }

        fn get_parent(&self) -> Result<Arc<dyn NodeInterface>, Thrown> {
            item::get_parent(self).map(|parent| parent as _)
        }

        fn get_depth(&self) -> Result<i64, Thrown> {
            item::get_depth(self)
        }

        fn get_session(&self) -> Result<Arc<dyn SessionInterface>, Thrown> {
            item::get_session(self)
        }

        fn is_new(&self) -> Result<bool, Thrown> {
            Ok(item::is_new(self))
        }

        fn is_modified(&self) -> Result<bool, Thrown> {
            Ok(item::is_modified(self))
        }

        fn is_same(&self, other_item: &PhpcrItem) -> Result<bool, Thrown> {
            item::is_same(self, other_item)
        }

        fn accept(&self, visitor: &mut dyn ItemVisitorInterface) -> Result<(), Thrown> {
            item::accept(self, visitor)
        }

        fn revert(&self) -> Result<(), Thrown> {
            self.refresh(false, false)
        }
    };
}
pub(crate) use forward_item;
