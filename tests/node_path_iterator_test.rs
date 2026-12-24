//! Upstream: jackalope/jackalope tests/Jackalope/NodePathIteratorTest.php

use std::sync::{Arc, Mutex};

use indexmap::IndexMap;
use php2rs_compatibility_tools::value::Thrown;
use php2rs_jackalope_jackalope::{NodeClass, NodePathIterator, NodesByPath};
use php2rs_phpcr_phpcr::NodeInterface;
use php2rs_phpcr_phpcr::mocks::MockNode;

use crate::support::{same, strings};

/// The paths, the class and the type filter of a call.
type Fetch = (Vec<String>, NodeClass, Vec<String>);

/// The mock of the object manager: has a node at each path, and keeps the
/// paths of each call.
#[derive(Debug, Default)]
struct ObjectManager {
    nodes: Mutex<IndexMap<String, Arc<dyn NodeInterface>>>,
    fetches: Mutex<Vec<Fetch>>,
}

impl ObjectManager {
    fn fetched_paths(&self) -> Vec<Vec<String>> {
        let fetches = self.fetches.lock().unwrap();
        fetches.iter().map(|(paths, ..)| paths.clone()).collect()
    }
}

impl NodesByPath for ObjectManager {
    fn get_nodes_by_path_as_array(
        &self,
        paths: &[String],
        class: NodeClass,
        type_filter: &[String],
    ) -> Result<IndexMap<String, Arc<dyn NodeInterface>>, Thrown> {
        let fetch = (paths.to_vec(), class, type_filter.to_vec());
        self.fetches.lock().unwrap().push(fetch);
        let mut nodes = self.nodes.lock().unwrap();
        Ok(paths
            .iter()
            .map(|path| {
                let node = nodes
                    .entry(path.clone())
                    .or_insert_with(|| Arc::new(MockNode::new()));
                (path.clone(), Arc::clone(node))
            })
            .collect())
    }
}

fn iterator(
    object_manager: &Arc<ObjectManager>,
    paths: &[&str],
    batch_size: usize,
) -> NodePathIterator {
    NodePathIterator::with_batch_size(
        Arc::clone(object_manager) as _,
        strings(paths),
        NodeClass::Node,
        Vec::new(),
        batch_size,
    )
    .unwrap()
}

/// `provideIterator()`.
#[test]
fn testIterator() {
    let cases: [(&[&str], usize); 4] = [
        (&["/foo1"], 2),
        (&["/foo1", "/foo2", "/foo3", "/foo4"], 2),
        (&["/foo1", "/foo2", "/foo3", "/foo4", "/foo5"], 2),
        (&["/foo1", "/foo2", "/foo3", "/foo4"], 10),
    ];
    for (paths, batch_size) in cases {
        let object_manager = Arc::new(ObjectManager::default());
        let filter = strings(&["nt:foo"]);
        let nodes = NodePathIterator::with_batch_size(
            Arc::clone(&object_manager) as _,
            strings(paths),
            NodeClass::Node,
            filter.clone(),
            batch_size,
        )
        .unwrap();
        let found: Vec<_> = nodes.map(|node| node.unwrap().0).collect();
        assert_eq!(found, paths);

        let fetches = object_manager.fetches.lock().unwrap();
        assert_eq!(fetches.len(), paths.len().div_ceil(batch_size));
        for (fetched, class, type_filter) in fetches.iter() {
            assert!(fetched.len() <= batch_size);
            assert_eq!(*class, NodeClass::Node);
            assert_eq!(*type_filter, filter);
        }
    }
}

/// One set of `provideArrayAccess()`.
struct ArrayAccess {
    paths: &'static [&'static str],
    batch_size: usize,
    /// How many times the paths must be read.
    fetches: usize,
    targets: &'static [&'static str],
    /// How many steps the iterator makes first.
    steps: usize,
}

const PATHS: &[&str] = &["p1", "p2", "p3", "p4", "p5", "p6", "p7", "p8"];

const fn access(
    batch_size: usize,
    fetches: usize,
    targets: &'static [&'static str],
    steps: usize,
) -> ArrayAccess {
    ArrayAccess {
        paths: PATHS,
        batch_size,
        fetches,
        targets,
        steps,
    }
}

#[test]
fn testArrayAccess() {
    let cases = [
        // 1st target, batch size 2, 1 fetch
        access(2, 1, &["p1"], 0),
        // 3rd target, batch size 2, 2 fetches
        access(2, 2, &["p3"], 0),
        // 3rd target, batch size 1, 3 fetches
        access(1, 3, &["p3"], 0),
        // test 0 paths
        ArrayAccess {
            paths: &[],
            ..access(2, 0, &[], 0)
        },
        // test partial iteration
        access(2, 2, &["p4"], 3),
        access(2, 4, &["p4"], 8),
        // multiple targets
        access(2, 3, &["p1", "p2", "p3", "p4", "p5"], 0),
        access(2, 4, &["p8", "p1"], 0),
        access(100, 1, &["p8", "p1"], 0),
    ];
    for case in cases {
        let object_manager = Arc::new(ObjectManager::default());
        let mut nodes = iterator(&object_manager, case.paths, case.batch_size);
        for _ in 0..case.steps {
            nodes.next().transpose().unwrap();
        }
        for target in case.targets {
            assert!(nodes.get(target).unwrap().is_some());
        }
        assert_eq!(
            object_manager.fetched_paths().len(),
            case.fetches,
            "batches of {}, {:?}",
            case.batch_size,
            case.targets
        );
    }
}

#[test]
fn testCount() {
    let object_manager = Arc::new(ObjectManager::default());
    let mut iterator = iterator(&object_manager, PATHS, 7);
    assert_eq!(NodePathIterator::count(&mut iterator).unwrap(), 8);
    assert_eq!(
        object_manager.fetched_paths(),
        [strings(&PATHS[..7]), strings(&["p8"])]
    );
}

#[test]
fn testSeek() {
    let object_manager = Arc::new(ObjectManager::default());
    let paths = [PATHS, &["p9"]].concat();
    let mut iterator = iterator(&object_manager, &paths, 3);
    iterator.seek(7);
    assert!(iterator.valid().unwrap());
    let current = iterator.current().unwrap();
    assert!(same(&current, &object_manager.nodes.lock().unwrap()["p8"]));
    assert_eq!(
        object_manager.fetched_paths(),
        [strings(&["p1", "p2", "p3"]), strings(&["p8", "p9"])]
    );
}
