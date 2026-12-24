//! Upstream: jackalope/jackalope tests/Jackalope/ItemTest.php

use std::any::Any;
use std::collections::HashMap;
use std::sync::Arc;

use mockall::predicate::function;
use php2rs_compatibility_tools::value::Thrown;
use php2rs_jackalope_jackalope::item::{self, ItemCore};
use php2rs_jackalope_jackalope::{Item, NodeClass, RawNode};
use php2rs_phpcr_phpcr::mocks::{MockItemVisitor, MockNode};
use php2rs_phpcr_phpcr::{
    Item as PhpcrItem, ItemInterface, ItemNotFoundException, ItemVisitorInterface, NodeInterface,
    RepositoryException, SessionInterface,
};

use crate::support::{Fixture, StubTransport, same, throws};

/// `Jackalope\TestItem`.
#[derive(Debug)]
struct TestItem {
    core: ItemCore,
    /// The object as others see it: an item is a node or a property here.
    this: Arc<dyn NodeInterface>,
}

impl Item for TestItem {
    fn core(&self) -> &ItemCore {
        &self.core
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn to_item(&self) -> Result<PhpcrItem, Thrown> {
        Ok(PhpcrItem::Node(Arc::clone(&self.this)))
    }

    fn refresh(&self, _keep_changes: bool, _internal: bool) -> Result<(), Thrown> {
        // tested in extending classes
        Ok(())
    }
}

impl ItemInterface for TestItem {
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
        Ok(item::get_parent(self)?)
    }

    fn get_depth(&self) -> Result<i64, Thrown> {
        item::get_depth(self)
    }

    fn get_session(&self) -> Result<Arc<dyn SessionInterface>, Thrown> {
        item::get_session(self)
    }

    fn is_node(&self) -> bool {
        false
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
        Item::refresh(self, false, false)
    }

    fn remove(&self) -> Result<(), Thrown> {
        item::remove(self)
    }
}

/// `getItem()`.
fn item(fixture: &Fixture, path: &str) -> TestItem {
    TestItem {
        core: ItemCore::new(
            &fixture.factory,
            path,
            &fixture.session,
            &fixture.object_manager,
            false,
        )
        .unwrap(),
        this: Arc::new(MockNode::new()),
    }
}

#[test]
fn testPath() {
    let fixture = Fixture::new();
    let item = item(&fixture, "/");
    item.set_path("/b", false).unwrap();
    assert_eq!(item.get_path().unwrap(), "/b");
}

#[test]
fn testName() {
    let fixture = Fixture::new();
    let item = item(&fixture, "/path/itemname");
    assert_eq!(item.get_name().unwrap(), "itemname");
    item.set_path("/other/name", false).unwrap();
    assert_eq!(item.get_name().unwrap(), "name");
}

/// `getObjectManagerMockWithPath()`: the ancestor must be the node that the
/// object manager has at this path.
#[track_caller]
fn assert_ancestor(fixture: &Fixture, path: &str, ancestor: &PhpcrItem) {
    assert_eq!(
        fixture.transport.calls("getNode"),
        [format!("getNode({path})")]
    );
    let node = fixture
        .object_manager
        .get_node_by_path(path, NodeClass::Node)
        .unwrap();
    assert!(same(ancestor.as_node().unwrap(), &node));
}

#[test]
fn testGetAncestor() {
    let fixture = Fixture::new();
    let item = item(&fixture, "/path/name");
    let own = item.get_ancestor(2).unwrap();
    assert!(own.same_object(&item.to_item().unwrap()));

    let ancestor = item.get_ancestor(1).unwrap();
    assert_ancestor(&fixture, "/path", &ancestor);
}

#[test]
fn testGetAncestorRoot() {
    let fixture = Fixture::new();
    let ancestor = item(&fixture, "/path/name").get_ancestor(0).unwrap();
    assert_ancestor(&fixture, "/", &ancestor);
}

#[test]
fn testGetAncestorTooDeep() {
    let fixture = Fixture::new();
    throws::<ItemNotFoundException>(item(&fixture, "/path/name").get_ancestor(3));
}

#[test]
fn testGetAncestorTooLow() {
    let fixture = Fixture::new();
    throws::<ItemNotFoundException>(item(&fixture, "/path/name").get_ancestor(-1));
}

#[test]
fn testGetParent() {
    let fixture = Fixture::new();
    let parent = item(&fixture, "/path/name").get_parent().unwrap();
    assert_ancestor(&fixture, "/path", &PhpcrItem::Node(parent));
}

#[test]
fn testGetDepth() {
    let fixture = Fixture::new();
    assert_eq!(item(&fixture, "/path/name").get_depth().unwrap(), 2);
    assert_eq!(item(&fixture, "/").get_depth().unwrap(), 0);
}

#[test]
fn testGetSession() {
    let fixture = Fixture::new();
    let session = item(&fixture, "/").get_session().unwrap();
    assert!(same(&session, &fixture.session));
}

#[test]
fn testAccept() {
    let fixture = Fixture::new();
    let item = item(&fixture, "/");
    let own = item.to_item().unwrap();
    let mut visitor = MockItemVisitor::new();
    visitor
        .expect_visit()
        .with(function(move |item: &PhpcrItem| item.same_object(&own)))
        .once()
        .returning(|_| Ok(()));
    item.accept(&mut visitor).unwrap();
}

/// Upstream expects one call of `removeItem('/path')` on a mock. Here the
/// real object manager must know the node as deleted after the call.
#[test]
fn testRemove() {
    let mut root = RawNode::new();
    root.set_node("path", RawNode::new());
    let fixture = Fixture::with(StubTransport {
        nodes: HashMap::from([("/".to_owned(), root)]),
        ..StubTransport::default()
    });
    let manager = &fixture.object_manager;
    manager.get_node_by_path("/", NodeClass::Node).unwrap();
    manager.get_node_by_path("/path", NodeClass::Node).unwrap();

    let item = item(&fixture, "/path");
    assert!(!manager.is_node_deleted("/path"));
    item.remove().unwrap();
    assert!(item.is_deleted());
    assert!(manager.is_node_deleted("/path"));
}

#[test]
fn testRemoveRoot() {
    let fixture = Fixture::new();
    throws::<RepositoryException>(item(&fixture, "/").remove());
}
