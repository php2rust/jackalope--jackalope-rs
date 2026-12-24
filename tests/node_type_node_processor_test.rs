//! Upstream: jackalope/jackalope tests/Jackalope/NodeType/NodeProcessorTest.php

use std::sync::Arc;

use mockall::Sequence;
use mockall::predicate::{always, eq, function};
use php2rs_compatibility_tools::value as php_value;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_jackalope_jackalope::node_type::NodeProcessor;
use php2rs_phpcr_phpcr::mocks::{
    MockNode, MockNodeDefinition, MockNodeType, MockProperty, MockPropertyDefinition,
};
use php2rs_phpcr_phpcr::node_type::{NodeDefinitionInterface, PropertyDefinitionInterface};
use php2rs_phpcr_phpcr::{
    NamespaceException, NodeInterface, PropertyInterface, PropertyType, RepositoryException,
    ValueFormatException, named_items,
};

use crate::support::{assert_message, same, strings, throws};

fn processor(user_id: Option<&str>) -> NodeProcessor {
    let namespaces = [("ns", "Namespace"), ("dtl", "http://www.dantleech.com/ns")];
    NodeProcessor::new(
        user_id.map(str::to_owned),
        namespaces
            .map(|(prefix, uri)| (prefix.to_owned(), uri.to_owned()))
            .to_vec(),
        true,
    )
}

/// The node of a test, whose type has these definitions.
fn node(
    name: &str,
    children: Vec<Arc<dyn NodeDefinitionInterface>>,
    properties: Vec<Arc<dyn PropertyDefinitionInterface>>,
) -> MockNode {
    let mut node_type = MockNodeType::new();
    node_type
        .expect_get_declared_child_node_definitions()
        .return_const(Some(children));
    node_type
        .expect_get_declared_property_definitions()
        .return_const(Some(properties));
    node_type
        .expect_get_declared_supertypes()
        .returning(|| Ok(Vec::new()));
    node_type
        .expect_get_name()
        .return_const(Some("node-type-1".to_owned()));
    let node_type = Arc::new(node_type);

    let mut node = MockNode::new();
    node.expect_get_primary_node_type()
        .returning(move || Ok(Arc::clone(&node_type) as _));
    node.expect_get_mixin_node_types()
        .returning(|| Ok(Vec::new()));
    let name = name.to_owned();
    node.expect_get_name().returning(move || Ok(name.clone()));
    node.expect_get_path()
        .returning(|| Ok("path/to/node".to_owned()));
    node.expect_has_node().returning(|_| Ok(false));
    node
}

/// Gives the node these properties.
fn with_properties(mut node: MockNode, properties: Vec<Arc<dyn PropertyInterface>>) -> MockNode {
    node.expect_get_properties().returning(move |_| {
        let properties = properties.iter();
        Ok(named_items(
            properties
                .map(|property| ("name".to_owned(), Arc::clone(property)))
                .collect(),
        ))
    });
    node
}

/// A node without properties.
fn without_properties(mut node: MockNode) -> Arc<dyn NodeInterface> {
    node.expect_has_property().returning(|_| Ok(false));
    Arc::new(with_properties(node, Vec::new()))
}

/// What a test sets in the definition of a property.
#[expect(clippy::struct_excessive_bools, reason = "the attributes of PHPCR")]
#[derive(Clone, Copy)]
struct Property {
    name: &'static str,
    mandatory: bool,
    auto_created: bool,
    multiple: bool,
    required_type: i64,
    defaults: &'static [&'static str],
}

impl Property {
    const fn auto_created(name: &'static str) -> Self {
        Self {
            name,
            mandatory: false,
            auto_created: true,
            multiple: false,
            required_type: PropertyType::UNDEFINED,
            defaults: &[],
        }
    }

    fn definition(self) -> Arc<dyn PropertyDefinitionInterface> {
        let mut mock = MockPropertyDefinition::new();
        mock.expect_get_name()
            .return_const(Some(self.name.to_owned()));
        mock.expect_is_mandatory().return_const(self.mandatory);
        mock.expect_is_auto_created()
            .return_const(self.auto_created);
        mock.expect_is_multiple().return_const(self.multiple);
        mock.expect_get_required_type()
            .return_const(self.required_type);
        mock.expect_get_default_values()
            .returning(move || Some(self.defaults.iter().copied().map(Value::from).collect()));
        Arc::new(mock)
    }
}

#[expect(clippy::fn_params_excessive_bools, reason = "the attributes of PHPCR")]
fn child_definition(mandatory: bool, auto_created: bool) -> Arc<dyn NodeDefinitionInterface> {
    let mut mock = MockNodeDefinition::new();
    mock.expect_get_name()
        .return_const(Some("node-definition".to_owned()));
    mock.expect_is_mandatory().return_const(mandatory);
    mock.expect_is_auto_created().return_const(auto_created);
    mock.expect_get_required_primary_type_names()
        .returning(|| Some(strings(&["type1", "type2"])));
    Arc::new(mock)
}

#[test]
fn testChildDefMandatoryNotPresent() {
    let node = node("node1", vec![child_definition(true, false)], Vec::new());
    throws::<RepositoryException>(processor(Some("dtl")).process(&without_properties(node)));
}

#[test]
fn testChildDefAutoCreated() {
    let new_node: Arc<dyn NodeInterface> = Arc::new(MockNode::new());
    let mut node = node("node1", vec![child_definition(false, true)], Vec::new());
    let answer = Arc::clone(&new_node);
    node.expect_add_node()
        .withf(|name, node_type| name == "node-definition" && *node_type == Some("type1"))
        .once()
        .returning(move |_, _| Ok(Arc::clone(&answer)));
    let operations = processor(Some("dtl"))
        .process(&without_properties(node))
        .unwrap();
    assert_eq!(operations.len(), 1);
    assert!(same(operations[0].node(), &new_node));
}

#[test]
fn testPropertyDefMandatoryNotPresent() {
    let definition = Property {
        mandatory: true,
        auto_created: false,
        ..Property::auto_created("property-definition")
    };
    let node = node("node1", Vec::new(), vec![definition.definition()]);
    throws::<RepositoryException>(processor(Some("dtl")).process(&without_properties(node)));
}

#[test]
fn testPropertyDefsAutoCreated() {
    let defaults = &["one", "two"];
    let definitions = [
        Property {
            required_type: PropertyType::STRING,
            ..Property::auto_created("jcr:uuid")
        },
        Property::auto_created("jcr:createdBy"),
        Property::auto_created("jcr:lastModifiedBy"),
        Property::auto_created("jcr:created"),
        Property::auto_created("jcr:lastModified"),
        Property::auto_created("jcr:etag"),
        Property {
            defaults,
            ..Property::auto_created("dtl:single")
        },
        Property {
            multiple: true,
            defaults,
            ..Property::auto_created("dtl:multiple")
        },
    ];
    let mut node = node(
        "node1",
        Vec::new(),
        definitions.map(Property::definition).to_vec(),
    );
    let mut order = Sequence::new();
    let user = Value::from("dtl");
    let list = Value::Array(PhpArray::list(defaults.map(Value::from)));
    let expected = [
        ("jcr:uuid", None),
        ("jcr:createdBy", Some(user.clone())),
        ("jcr:lastModifiedBy", Some(user)),
        ("jcr:created", None),
        ("jcr:lastModified", None),
        (
            "jcr:etag",
            Some(Value::from(
                "TODO: generate from binary properties of this node",
            )),
        ),
        ("dtl:single", Some(Value::from("one"))),
        ("dtl:multiple", Some(list)),
    ];
    for ((name, value), definition) in expected.into_iter().zip(definitions) {
        node.expect_set_property()
            .with(
                eq(name),
                function(move |set: &Value| {
                    value.as_ref().is_none_or(|value| value.identical(set))
                }),
                eq(Some(definition.required_type)),
            )
            .once()
            .in_sequence(&mut order)
            .returning(|_, _, _| Ok(Arc::new(MockProperty::new())));
    }
    processor(Some("dtl"))
        .process(&without_properties(node))
        .unwrap();
}

#[test]
fn testPropertyDefsAutoCreatedSkipOnUseridNotSet() {
    let definition = Property::auto_created("jcr:createdBy").definition();
    let mut node = node("node1", Vec::new(), vec![definition]);
    node.expect_set_property().never();
    processor(None).process(&without_properties(node)).unwrap();
}

#[test]
fn testPropertyAutoCreatedNoDefaults() {
    let definition = Property::auto_created("dtl:single").definition();
    let node = node("node1", Vec::new(), vec![definition]);
    let error =
        throws::<RepositoryException>(processor(Some("dtl")).process(&without_properties(node)));
    assert_message(&error, "No default value for autocreated property");
}

#[test]
fn testPropertyDefsAutoCreatedUpdate() {
    let names = ["jcr:lastModifiedBy", "jcr:lastModified", "jcr:etag"];
    let mut node = node(
        "node1",
        Vec::new(),
        names
            .map(|name| Property::auto_created(name).definition())
            .to_vec(),
    );
    node.expect_has_property().returning(|_| Ok(true));
    // todo: etags
    for (name, times) in names.into_iter().zip([1, 1, 0]) {
        let mut property = MockProperty::new();
        property.expect_is_new().returning(|| Ok(false));
        property.expect_is_modified().returning(|| Ok(false));
        property
            .expect_set_value()
            .with(always(), always())
            .times(times)
            .returning(|_, _| Ok(()));
        let property = Arc::new(property);
        node.expect_get_property()
            .with(eq(name))
            .returning(move |_| Ok(Arc::clone(&property) as _));
    }
    let node: Arc<dyn NodeInterface> = Arc::new(with_properties(node, Vec::new()));
    processor(Some("dtl")).process(&node).unwrap();
}

/// Processes a node with one property.
fn process_property(r#type: i64, value: &str) -> Result<(), php_value::Thrown> {
    let mut property = MockProperty::new();
    property.expect_get_type().returning(move || Ok(r#type));
    property.expect_is_multiple().returning(|| Ok(false));
    let value = Value::from(value);
    property
        .expect_get_value()
        .returning(move || Ok(value.clone()));
    property
        .expect_get_path()
        .returning(|| Ok("/path/to".to_owned()));
    let node = with_properties(
        node("node1", Vec::new(), Vec::new()),
        vec![Arc::new(property)],
    );
    let node: Arc<dyn NodeInterface> = Arc::new(node);
    processor(Some("dtl")).process(&node).map(drop)
}

/// `providePropertyValidation()`.
#[test]
fn testPropertyValidation() {
    for (r#type, value, message) in [
        (PropertyType::NAME, "hello", None),
        (
            PropertyType::NAME,
            "foo:hello",
            Some(
                "Invalid value for NAME property type at \"/path/to\", the namespace prefix \"foo\" does not exist",
            ),
        ),
        (PropertyType::PATH, "/path/to/something", None),
        (
            PropertyType::PATH,
            "  pathto££333+_123£³[]/something[&&\"£$]/",
            Some(
                "Value \"  pathto££333+_123£³[]/something[&&\"£$]/\" for PATH property at \"/path/to\" is invalid",
            ),
        ),
        (PropertyType::URI, "http://domain.dom", None),
        (
            PropertyType::URI,
            "http://domain.dom  sd",
            Some(
                "Invalid value \"http://domain.dom  sd\" for URI property at \"/path/to\". Value has to comply with RFC 3986",
            ),
        ),
        (PropertyType::STRING, "some string", None),
    ] {
        let result = process_property(r#type, value);
        let Some(message) = message else {
            result.unwrap();
            continue;
        };
        let error = throws::<ValueFormatException>(result);
        assert_message(&error, message);
    }
}

/// `provideNamespaceValidation()`.
#[test]
fn testNamespaceValidation() {
    for (name, valid) in [
        ("no-namespace", true),
        ("ns:registered-namespace", true),
        ("dtl:registered-namespace", true),
        ("ltd:unkown-namespace", false),
    ] {
        let node = without_properties(node(name, Vec::new(), Vec::new()));
        let result = processor(Some("dtl")).process(&node);
        if valid {
            result.unwrap();
        } else {
            let error = throws::<NamespaceException>(result);
            assert_message(&error, "is not known");
        }
    }
}

/// `providePropertyValidationOutOfRangeCharacters()`. `\u10000` and
/// `\u10FFFF` are two characters in JSON, and so here.
#[test]
fn testPropertyValidationOutOfRangeCharacters() {
    for (value, valid) in [
        ("This is valid too!\u{9}", true),
        ("This is valid", true),
        ("\u{D7FF}", true),
        ("This is on the edge, but valid too.\u{FFFD}", true),
        ("\u{1000}0", true),
        ("\u{10FF}FF", true),
        ("\u{1}", false),
        ("\u{2}", false),
        ("\u{3}", false),
        ("\u{8}", false),
        ("\u{FFFF}", false),
    ] {
        let result = process_property(PropertyType::STRING, value);
        if valid {
            result.unwrap();
        } else {
            let error = throws::<ValueFormatException>(result);
            assert_message(&error, "Invalid character detected in value");
        }
    }
}
