//! Upstream: jackalope/jackalope src/Jackalope/Transport/StandardNodeTypes.php

use php2rs_compatibility_tools::value::Value;
use php2rs_phpcr_phpcr::PropertyType;
use php2rs_phpcr_phpcr::query::qom::query_object_model_constants_interface::{
    JCR_OPERATOR_EQUAL_TO, JCR_OPERATOR_GREATER_THAN, JCR_OPERATOR_GREATER_THAN_OR_EQUAL_TO,
    JCR_OPERATOR_LESS_THAN, JCR_OPERATOR_LESS_THAN_OR_EQUAL_TO, JCR_OPERATOR_LIKE,
    JCR_OPERATOR_NOT_EQUAL_TO,
};
use php2rs_phpcr_phpcr::version::OnParentVersionAction;

use crate::node_type::{
    ItemDefinitionData, NodeDefinitionData, NodeTypeData, PropertyDefinitionData,
};

/// The node types of the specification, for transports whose backend does
/// not have them.
#[derive(Debug, Clone, Copy)]
pub struct StandardNodeTypes;

impl StandardNodeTypes {
    /// The node types of JCR 2.0 and PHPCR, in the form that
    /// `TransportInterface::get_node_types()` gives.
    #[must_use]
    pub fn get_node_type_data() -> Vec<NodeTypeData> {
        NODE_TYPES.iter().map(NodeType::data).collect()
    }
}

/// One node type of the table. All of them are queryable.
struct NodeType {
    name: &'static str,
    kind: Kind,
    has_orderable_child_nodes: bool,
    primary_item_name: Option<&'static str>,
    supertypes: &'static [&'static str],
    properties: &'static [Property],
    child_nodes: &'static [ChildNode],
}

#[derive(PartialEq, Eq)]
enum Kind {
    Primary,
    Abstract,
    Mixin,
}

/// Who creates a property or a child node, and who may change it.
#[derive(Clone, Copy)]
struct Item {
    name: &'static str,
    created: Created,
    is_protected: bool,
    on_parent_version: i64,
}

/// Whether an item must exist, and whether the repository creates it.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Created {
    Optional,
    Mandatory,
    Auto,
    MandatoryAuto,
}

/// One property of a node type. All of them have full text search, all
/// operators and an order.
struct Property {
    item: Item,
    required_type: i64,
    is_multiple: bool,
    value_constraints: &'static [&'static str],
    default_value: Option<&'static str>,
}

struct ChildNode {
    item: Item,
    required_primary_type: &'static str,
    default_primary_type: Option<&'static str>,
    allows_same_name_siblings: bool,
}

impl NodeType {
    fn data(&self) -> NodeTypeData {
        NodeTypeData {
            name: self.name.to_owned(),
            is_abstract: self.kind == Kind::Abstract,
            is_mixin: self.kind == Kind::Mixin,
            is_queryable: true,
            has_orderable_child_nodes: self.has_orderable_child_nodes,
            primary_item_name: self.primary_item_name.map(str::to_owned),
            declared_super_type_names: strings(self.supertypes),
            declared_property_definitions: self
                .properties
                .iter()
                .map(|property| property.data(self.name))
                .collect(),
            declared_node_definitions: self
                .child_nodes
                .iter()
                .map(|node| node.data(self.name))
                .collect(),
        }
    }
}

impl Item {
    fn data(self, node_type: &str) -> ItemDefinitionData {
        ItemDefinitionData {
            declaring_node_type: Some(node_type.to_owned()),
            name: Some(self.name.to_owned()),
            is_auto_created: matches!(self.created, Created::Auto | Created::MandatoryAuto),
            is_mandatory: matches!(self.created, Created::Mandatory | Created::MandatoryAuto),
            is_protected: self.is_protected,
            on_parent_version: self.on_parent_version,
        }
    }
}

impl Property {
    fn data(&self, node_type: &str) -> PropertyDefinitionData {
        PropertyDefinitionData {
            item: self.item.data(node_type),
            required_type: self.required_type,
            value_constraints: strings(self.value_constraints),
            default_values: self.default_value.into_iter().map(Value::from).collect(),
            is_multiple: self.is_multiple,
            available_query_operators: strings(OPERATORS),
            is_full_text_searchable: true,
            is_query_orderable: true,
        }
    }
}

impl ChildNode {
    fn data(&self, node_type: &str) -> NodeDefinitionData {
        NodeDefinitionData {
            item: self.item.data(node_type),
            required_primary_type_names: Some(vec![self.required_primary_type.to_owned()]),
            default_primary_type_name: self.default_primary_type.map(str::to_owned),
            allows_same_name_siblings: self.allows_same_name_siblings,
        }
    }
}

fn strings(texts: &[&str]) -> Vec<String> {
    texts.iter().map(|&text| text.to_owned()).collect()
}

const OPERATORS: &[&str] = &[
    JCR_OPERATOR_EQUAL_TO,
    JCR_OPERATOR_NOT_EQUAL_TO,
    JCR_OPERATOR_GREATER_THAN,
    JCR_OPERATOR_GREATER_THAN_OR_EQUAL_TO,
    JCR_OPERATOR_LESS_THAN,
    JCR_OPERATOR_LESS_THAN_OR_EQUAL_TO,
    JCR_OPERATOR_LIKE,
];

/// The values that most of the rows have.
const NODE_TYPE: NodeType = NodeType {
    name: "",
    kind: Kind::Primary,
    has_orderable_child_nodes: false,
    primary_item_name: None,
    supertypes: &[],
    properties: &[],
    child_nodes: &[],
};
const PROPERTY: Property = Property {
    item: item("", OnParentVersionAction::COPY),
    required_type: PropertyType::STRING,
    is_multiple: false,
    value_constraints: &[],
    default_value: None,
};

/// An optional item that the user can change.
const fn item(name: &'static str, on_parent_version: i64) -> Item {
    Item {
        name,
        created: Created::Optional,
        is_protected: false,
        on_parent_version,
    }
}

impl Item {
    const fn mandatory(mut self) -> Self {
        self.created = Created::Mandatory;
        self
    }

    const fn auto(mut self) -> Self {
        self.created = Created::Auto;
        self
    }

    const fn mandatory_auto(mut self) -> Self {
        self.created = Created::MandatoryAuto;
        self
    }

    /// Only the repository changes the item.
    const fn protected(mut self) -> Self {
        self.is_protected = true;
        self
    }
}

const NODE_TYPES: &[NodeType] = &[
    NodeType {
        name: "mix:created",
        kind: Kind::Mixin,
        properties: &[
            Property {
                item: item("jcr:createdBy", OnParentVersionAction::COPY)
                    .auto()
                    .protected(),
                ..PROPERTY
            },
            Property {
                item: item("jcr:created", OnParentVersionAction::COPY)
                    .auto()
                    .protected(),
                required_type: PropertyType::DATE,
                ..PROPERTY
            },
        ],
        ..NODE_TYPE
    },
    NodeType {
        name: "mix:etag",
        kind: Kind::Mixin,
        properties: &[Property {
            item: item("jcr:etag", OnParentVersionAction::COPY)
                .auto()
                .protected(),
            ..PROPERTY
        }],
        ..NODE_TYPE
    },
    NodeType {
        name: "mix:language",
        kind: Kind::Mixin,
        properties: &[Property {
            item: item("jcr:language", OnParentVersionAction::COPY),
            ..PROPERTY
        }],
        ..NODE_TYPE
    },
    NodeType {
        name: "mix:lastModified",
        kind: Kind::Mixin,
        properties: &[
            Property {
                item: item("jcr:lastModifiedBy", OnParentVersionAction::COPY).auto(),
                ..PROPERTY
            },
            Property {
                item: item("jcr:lastModified", OnParentVersionAction::COPY).auto(),
                required_type: PropertyType::DATE,
                ..PROPERTY
            },
        ],
        ..NODE_TYPE
    },
    NodeType {
        name: "mix:lifecycle",
        kind: Kind::Mixin,
        properties: &[
            Property {
                item: item("jcr:lifecyclePolicy", OnParentVersionAction::INITIALIZE).protected(),
                required_type: PropertyType::REFERENCE,
                ..PROPERTY
            },
            Property {
                item: item(
                    "jcr:currentLifecycleState",
                    OnParentVersionAction::INITIALIZE,
                )
                .protected(),
                ..PROPERTY
            },
        ],
        ..NODE_TYPE
    },
    NodeType {
        name: "mix:lockable",
        kind: Kind::Mixin,
        properties: &[
            Property {
                item: item("jcr:lockIsDeep", OnParentVersionAction::IGNORE).protected(),
                required_type: PropertyType::BOOLEAN,
                ..PROPERTY
            },
            Property {
                item: item("jcr:lockOwner", OnParentVersionAction::IGNORE).protected(),
                ..PROPERTY
            },
        ],
        ..NODE_TYPE
    },
    NodeType {
        name: "mix:mimeType",
        kind: Kind::Mixin,
        properties: &[
            Property {
                item: item("jcr:encoding", OnParentVersionAction::COPY),
                ..PROPERTY
            },
            Property {
                item: item("jcr:mimeType", OnParentVersionAction::COPY),
                ..PROPERTY
            },
        ],
        ..NODE_TYPE
    },
    NodeType {
        name: "mix:referenceable",
        kind: Kind::Mixin,
        properties: &[Property {
            item: item("jcr:uuid", OnParentVersionAction::INITIALIZE)
                .mandatory_auto()
                .protected(),
            ..PROPERTY
        }],
        ..NODE_TYPE
    },
    NodeType {
        name: "mix:shareable",
        kind: Kind::Mixin,
        supertypes: &["mix:referenceable"],
        ..NODE_TYPE
    },
    NodeType {
        name: "mix:simpleVersionable",
        kind: Kind::Mixin,
        properties: &[Property {
            item: item("jcr:isCheckedOut", OnParentVersionAction::IGNORE)
                .mandatory_auto()
                .protected(),
            required_type: PropertyType::BOOLEAN,
            default_value: Some("true"),
            ..PROPERTY
        }],
        ..NODE_TYPE
    },
    NodeType {
        name: "mix:title",
        kind: Kind::Mixin,
        properties: &[
            Property {
                item: item("jcr:description", OnParentVersionAction::COPY),
                ..PROPERTY
            },
            Property {
                item: item("jcr:title", OnParentVersionAction::COPY),
                ..PROPERTY
            },
        ],
        ..NODE_TYPE
    },
    NodeType {
        name: "mix:versionable",
        kind: Kind::Mixin,
        supertypes: &["mix:referenceable", "mix:simpleVersionable"],
        properties: &[
            Property {
                item: item("jcr:predecessors", OnParentVersionAction::IGNORE)
                    .mandatory()
                    .protected(),
                required_type: PropertyType::REFERENCE,
                is_multiple: true,
                value_constraints: &["nt:version"],
                ..PROPERTY
            },
            Property {
                item: item("jcr:mergeFailed", OnParentVersionAction::ABORT).protected(),
                required_type: PropertyType::REFERENCE,
                is_multiple: true,
                value_constraints: &["nt:version"],
                ..PROPERTY
            },
            Property {
                item: item("jcr:activity", OnParentVersionAction::COPY).protected(),
                required_type: PropertyType::REFERENCE,
                value_constraints: &["nt:activity"],
                ..PROPERTY
            },
            Property {
                item: item("jcr:configuration", OnParentVersionAction::IGNORE).protected(),
                required_type: PropertyType::REFERENCE,
                value_constraints: &["nt:configuration"],
                ..PROPERTY
            },
            Property {
                item: item("jcr:versionHistory", OnParentVersionAction::IGNORE)
                    .mandatory()
                    .protected(),
                required_type: PropertyType::REFERENCE,
                value_constraints: &["nt:versionHistory"],
                ..PROPERTY
            },
            Property {
                item: item("jcr:baseVersion", OnParentVersionAction::IGNORE)
                    .mandatory()
                    .protected(),
                required_type: PropertyType::REFERENCE,
                value_constraints: &["nt:version"],
                ..PROPERTY
            },
        ],
        ..NODE_TYPE
    },
    NodeType {
        name: "nt:activity",
        supertypes: &["mix:referenceable", "nt:base"],
        properties: &[Property {
            item: item("jcr:activityTitle", OnParentVersionAction::COPY)
                .mandatory_auto()
                .protected(),
            ..PROPERTY
        }],
        ..NODE_TYPE
    },
    NodeType {
        name: "nt:address",
        supertypes: &["nt:base"],
        properties: &[
            Property {
                item: item("jcr:workspace", OnParentVersionAction::COPY),
                ..PROPERTY
            },
            Property {
                item: item("jcr:path", OnParentVersionAction::COPY),
                required_type: PropertyType::PATH,
                ..PROPERTY
            },
            Property {
                item: item("jcr:host", OnParentVersionAction::COPY),
                ..PROPERTY
            },
            Property {
                item: item("jcr:port", OnParentVersionAction::COPY),
                ..PROPERTY
            },
            Property {
                item: item("jcr:protocol", OnParentVersionAction::COPY),
                ..PROPERTY
            },
            Property {
                item: item("jcr:repository", OnParentVersionAction::COPY),
                ..PROPERTY
            },
            Property {
                item: item("jcr:id", OnParentVersionAction::COPY),
                required_type: PropertyType::WEAKREFERENCE,
                ..PROPERTY
            },
        ],
        ..NODE_TYPE
    },
    NodeType {
        name: "nt:base",
        kind: Kind::Abstract,
        properties: &[
            Property {
                item: item("jcr:mixinTypes", OnParentVersionAction::COMPUTE).protected(),
                required_type: PropertyType::NAME,
                is_multiple: true,
                ..PROPERTY
            },
            Property {
                item: item("jcr:primaryType", OnParentVersionAction::COMPUTE)
                    .mandatory_auto()
                    .protected(),
                required_type: PropertyType::NAME,
                ..PROPERTY
            },
        ],
        ..NODE_TYPE
    },
    NodeType {
        name: "nt:childNodeDefinition",
        supertypes: &["nt:base"],
        properties: &[
            Property {
                item: item("jcr:requiredPrimaryTypes", OnParentVersionAction::COPY)
                    .mandatory()
                    .protected(),
                required_type: PropertyType::NAME,
                is_multiple: true,
                default_value: Some("nt:base"),
                ..PROPERTY
            },
            Property {
                item: item("jcr:autoCreated", OnParentVersionAction::COPY)
                    .mandatory()
                    .protected(),
                required_type: PropertyType::BOOLEAN,
                ..PROPERTY
            },
            Property {
                item: item("jcr:defaultPrimaryType", OnParentVersionAction::COPY).protected(),
                required_type: PropertyType::NAME,
                ..PROPERTY
            },
            Property {
                item: item("jcr:protected", OnParentVersionAction::COPY)
                    .mandatory()
                    .protected(),
                required_type: PropertyType::BOOLEAN,
                ..PROPERTY
            },
            Property {
                item: item("jcr:name", OnParentVersionAction::COPY).protected(),
                required_type: PropertyType::NAME,
                ..PROPERTY
            },
            Property {
                item: item("jcr:mandatory", OnParentVersionAction::COPY)
                    .mandatory()
                    .protected(),
                required_type: PropertyType::BOOLEAN,
                ..PROPERTY
            },
            Property {
                item: item("jcr:sameNameSiblings", OnParentVersionAction::COPY)
                    .mandatory()
                    .protected(),
                required_type: PropertyType::BOOLEAN,
                ..PROPERTY
            },
            Property {
                item: item("jcr:onParentVersion", OnParentVersionAction::COPY)
                    .mandatory()
                    .protected(),
                value_constraints: &[
                    "COPY",
                    "VERSION",
                    "INITIALIZE",
                    "COMPUTE",
                    "IGNORE",
                    "ABORT",
                ],
                ..PROPERTY
            },
        ],
        ..NODE_TYPE
    },
    NodeType {
        name: "nt:configuration",
        supertypes: &["mix:versionable", "nt:base"],
        properties: &[Property {
            item: item("jcr:root", OnParentVersionAction::COPY)
                .mandatory_auto()
                .protected(),
            required_type: PropertyType::REFERENCE,
            ..PROPERTY
        }],
        ..NODE_TYPE
    },
    NodeType {
        name: "nt:file",
        primary_item_name: Some("jcr:content"),
        supertypes: &["nt:hierarchyNode"],
        child_nodes: &[ChildNode {
            item: item("jcr:content", OnParentVersionAction::COPY).mandatory(),
            required_primary_type: "nt:base",
            default_primary_type: None,
            allows_same_name_siblings: false,
        }],
        ..NODE_TYPE
    },
    NodeType {
        name: "nt:folder",
        supertypes: &["nt:hierarchyNode"],
        child_nodes: &[ChildNode {
            item: item("*", OnParentVersionAction::VERSION),
            required_primary_type: "nt:hierarchyNode",
            default_primary_type: None,
            allows_same_name_siblings: false,
        }],
        ..NODE_TYPE
    },
    NodeType {
        name: "nt:frozenNode",
        has_orderable_child_nodes: true,
        supertypes: &["mix:referenceable", "nt:base"],
        properties: &[
            Property {
                item: item("*", OnParentVersionAction::ABORT).protected(),
                required_type: PropertyType::UNDEFINED,
                ..PROPERTY
            },
            Property {
                item: item("*", OnParentVersionAction::ABORT).protected(),
                required_type: PropertyType::UNDEFINED,
                is_multiple: true,
                ..PROPERTY
            },
            Property {
                item: item("jcr:frozenUuid", OnParentVersionAction::ABORT)
                    .mandatory_auto()
                    .protected(),
                ..PROPERTY
            },
            Property {
                item: item("jcr:frozenPrimaryType", OnParentVersionAction::ABORT)
                    .mandatory_auto()
                    .protected(),
                required_type: PropertyType::NAME,
                ..PROPERTY
            },
            Property {
                item: item("jcr:frozenMixinTypes", OnParentVersionAction::ABORT).protected(),
                required_type: PropertyType::NAME,
                is_multiple: true,
                ..PROPERTY
            },
        ],
        child_nodes: &[ChildNode {
            item: item("*", OnParentVersionAction::ABORT).protected(),
            required_primary_type: "nt:base",
            default_primary_type: None,
            allows_same_name_siblings: true,
        }],
        ..NODE_TYPE
    },
    NodeType {
        name: "nt:hierarchyNode",
        kind: Kind::Abstract,
        supertypes: &["mix:created", "nt:base"],
        ..NODE_TYPE
    },
    NodeType {
        name: "nt:linkedFile",
        primary_item_name: Some("jcr:content"),
        supertypes: &["nt:hierarchyNode"],
        properties: &[Property {
            item: item("jcr:content", OnParentVersionAction::COPY).mandatory(),
            required_type: PropertyType::REFERENCE,
            ..PROPERTY
        }],
        ..NODE_TYPE
    },
    NodeType {
        name: "nt:nodeType",
        supertypes: &["nt:base"],
        properties: &[
            Property {
                item: item("jcr:hasOrderableChildNodes", OnParentVersionAction::COPY)
                    .mandatory()
                    .protected(),
                required_type: PropertyType::BOOLEAN,
                ..PROPERTY
            },
            Property {
                item: item("jcr:isQueryable", OnParentVersionAction::COPY)
                    .mandatory()
                    .protected(),
                required_type: PropertyType::BOOLEAN,
                ..PROPERTY
            },
            Property {
                item: item("jcr:isMixin", OnParentVersionAction::COPY)
                    .mandatory()
                    .protected(),
                required_type: PropertyType::BOOLEAN,
                ..PROPERTY
            },
            Property {
                item: item("jcr:nodeTypeName", OnParentVersionAction::COPY)
                    .mandatory()
                    .protected(),
                required_type: PropertyType::NAME,
                ..PROPERTY
            },
            Property {
                item: item("jcr:isAbstract", OnParentVersionAction::COPY)
                    .mandatory()
                    .protected(),
                required_type: PropertyType::BOOLEAN,
                ..PROPERTY
            },
            Property {
                item: item("jcr:primaryItemName", OnParentVersionAction::COPY).protected(),
                required_type: PropertyType::NAME,
                ..PROPERTY
            },
            Property {
                item: item("jcr:supertypes", OnParentVersionAction::COPY).protected(),
                required_type: PropertyType::NAME,
                is_multiple: true,
                ..PROPERTY
            },
        ],
        child_nodes: &[
            ChildNode {
                item: item("jcr:childNodeDefinition", OnParentVersionAction::COPY).protected(),
                required_primary_type: "nt:childNodeDefinition",
                default_primary_type: Some("nt:childNodeDefinition"),
                allows_same_name_siblings: true,
            },
            ChildNode {
                item: item("jcr:propertyDefinition", OnParentVersionAction::COPY).protected(),
                required_primary_type: "nt:propertyDefinition",
                default_primary_type: Some("nt:propertyDefinition"),
                allows_same_name_siblings: true,
            },
        ],
        ..NODE_TYPE
    },
    NodeType {
        name: "nt:propertyDefinition",
        supertypes: &["nt:base"],
        properties: &[
            Property {
                item: item("jcr:autoCreated", OnParentVersionAction::COPY)
                    .mandatory()
                    .protected(),
                required_type: PropertyType::BOOLEAN,
                ..PROPERTY
            },
            Property {
                item: item("jcr:isQueryOrderable", OnParentVersionAction::COPY)
                    .mandatory()
                    .protected(),
                required_type: PropertyType::BOOLEAN,
                ..PROPERTY
            },
            Property {
                item: item("jcr:protected", OnParentVersionAction::COPY)
                    .mandatory()
                    .protected(),
                required_type: PropertyType::BOOLEAN,
                ..PROPERTY
            },
            Property {
                item: item("jcr:name", OnParentVersionAction::COPY).protected(),
                required_type: PropertyType::NAME,
                ..PROPERTY
            },
            Property {
                item: item("jcr:valueConstraints", OnParentVersionAction::COPY).protected(),
                is_multiple: true,
                ..PROPERTY
            },
            Property {
                item: item("jcr:isFullTextSearchable", OnParentVersionAction::COPY)
                    .mandatory()
                    .protected(),
                required_type: PropertyType::BOOLEAN,
                ..PROPERTY
            },
            Property {
                item: item("jcr:onParentVersion", OnParentVersionAction::COPY)
                    .mandatory()
                    .protected(),
                value_constraints: &[
                    "COPY",
                    "VERSION",
                    "INITIALIZE",
                    "COMPUTE",
                    "IGNORE",
                    "ABORT",
                ],
                ..PROPERTY
            },
            Property {
                item: item("jcr:requiredType", OnParentVersionAction::COPY)
                    .mandatory()
                    .protected(),
                value_constraints: &[
                    "STRING",
                    "URI",
                    "BINARY",
                    "LONG",
                    "DOUBLE",
                    "DECIMAL",
                    "BOOLEAN",
                    "DATE",
                    "NAME",
                    "PATH",
                    "REFERENCE",
                    "WEAKREFERENCE",
                    "UNDEFINED",
                ],
                ..PROPERTY
            },
            Property {
                item: item("jcr:multiple", OnParentVersionAction::COPY)
                    .mandatory()
                    .protected(),
                required_type: PropertyType::BOOLEAN,
                ..PROPERTY
            },
            Property {
                item: item("jcr:availableQueryOperators", OnParentVersionAction::COPY)
                    .mandatory()
                    .protected(),
                required_type: PropertyType::NAME,
                is_multiple: true,
                ..PROPERTY
            },
            Property {
                item: item("jcr:defaultValues", OnParentVersionAction::COPY).protected(),
                required_type: PropertyType::UNDEFINED,
                is_multiple: true,
                ..PROPERTY
            },
            Property {
                item: item("jcr:mandatory", OnParentVersionAction::COPY)
                    .mandatory()
                    .protected(),
                required_type: PropertyType::BOOLEAN,
                ..PROPERTY
            },
        ],
        ..NODE_TYPE
    },
    NodeType {
        name: "nt:query",
        supertypes: &["nt:base"],
        properties: &[
            Property {
                item: item("jcr:statement", OnParentVersionAction::COPY),
                ..PROPERTY
            },
            Property {
                item: item("jcr:language", OnParentVersionAction::COPY),
                ..PROPERTY
            },
        ],
        ..NODE_TYPE
    },
    NodeType {
        name: "nt:resource",
        primary_item_name: Some("jcr:data"),
        supertypes: &[
            "mix:lastModified",
            "mix:mimeType",
            "mix:referenceable",
            "nt:base",
        ],
        properties: &[Property {
            item: item("jcr:data", OnParentVersionAction::COPY).mandatory(),
            required_type: PropertyType::BINARY,
            ..PROPERTY
        }],
        ..NODE_TYPE
    },
    NodeType {
        name: "nt:unstructured",
        has_orderable_child_nodes: true,
        supertypes: &["nt:base"],
        properties: &[
            Property {
                item: item("*", OnParentVersionAction::COPY),
                required_type: PropertyType::UNDEFINED,
                is_multiple: true,
                ..PROPERTY
            },
            Property {
                item: item("*", OnParentVersionAction::COPY),
                required_type: PropertyType::UNDEFINED,
                ..PROPERTY
            },
        ],
        child_nodes: &[ChildNode {
            item: item("*", OnParentVersionAction::VERSION),
            required_primary_type: "nt:base",
            default_primary_type: Some("nt:unstructured"),
            allows_same_name_siblings: true,
        }],
        ..NODE_TYPE
    },
    NodeType {
        name: "nt:version",
        supertypes: &["mix:referenceable", "nt:base"],
        properties: &[
            Property {
                item: item("jcr:predecessors", OnParentVersionAction::ABORT).protected(),
                required_type: PropertyType::REFERENCE,
                is_multiple: true,
                value_constraints: &["nt:version"],
                ..PROPERTY
            },
            Property {
                item: item("jcr:activity", OnParentVersionAction::ABORT).protected(),
                required_type: PropertyType::REFERENCE,
                value_constraints: &["nt:activity"],
                ..PROPERTY
            },
            Property {
                item: item("jcr:created", OnParentVersionAction::ABORT)
                    .mandatory_auto()
                    .protected(),
                required_type: PropertyType::DATE,
                ..PROPERTY
            },
            Property {
                item: item("jcr:successors", OnParentVersionAction::ABORT).protected(),
                required_type: PropertyType::REFERENCE,
                is_multiple: true,
                value_constraints: &["nt:version"],
                ..PROPERTY
            },
        ],
        child_nodes: &[ChildNode {
            item: item("jcr:frozenNode", OnParentVersionAction::ABORT).protected(),
            required_primary_type: "nt:frozenNode",
            default_primary_type: None,
            allows_same_name_siblings: false,
        }],
        ..NODE_TYPE
    },
    NodeType {
        name: "nt:versionHistory",
        supertypes: &["mix:referenceable", "nt:base"],
        properties: &[
            Property {
                item: item("jcr:copiedFrom", OnParentVersionAction::ABORT).protected(),
                required_type: PropertyType::WEAKREFERENCE,
                value_constraints: &["nt:version"],
                ..PROPERTY
            },
            Property {
                item: item("jcr:versionableUuid", OnParentVersionAction::ABORT)
                    .mandatory_auto()
                    .protected(),
                ..PROPERTY
            },
        ],
        child_nodes: &[
            ChildNode {
                item: item("*", OnParentVersionAction::ABORT).protected(),
                required_primary_type: "nt:version",
                default_primary_type: Some("nt:version"),
                allows_same_name_siblings: false,
            },
            ChildNode {
                item: item("jcr:versionLabels", OnParentVersionAction::ABORT)
                    .mandatory_auto()
                    .protected(),
                required_primary_type: "nt:versionLabels",
                default_primary_type: Some("nt:versionLabels"),
                allows_same_name_siblings: false,
            },
            ChildNode {
                item: item("jcr:rootVersion", OnParentVersionAction::ABORT)
                    .mandatory_auto()
                    .protected(),
                required_primary_type: "nt:version",
                default_primary_type: Some("nt:version"),
                allows_same_name_siblings: false,
            },
        ],
        ..NODE_TYPE
    },
    NodeType {
        name: "nt:versionLabels",
        supertypes: &["nt:base"],
        properties: &[Property {
            item: item("*", OnParentVersionAction::ABORT).protected(),
            required_type: PropertyType::REFERENCE,
            value_constraints: &["nt:version"],
            ..PROPERTY
        }],
        ..NODE_TYPE
    },
    NodeType {
        name: "nt:versionedChild",
        supertypes: &["nt:base"],
        properties: &[Property {
            item: item("jcr:childVersionHistory", OnParentVersionAction::ABORT)
                .mandatory_auto()
                .protected(),
            required_type: PropertyType::REFERENCE,
            value_constraints: &["nt:versionHistory"],
            ..PROPERTY
        }],
        ..NODE_TYPE
    },
    NodeType {
        name: "rep:ACE",
        supertypes: &["nt:base"],
        properties: &[
            Property {
                item: item("*", OnParentVersionAction::ABORT).protected(),
                required_type: PropertyType::UNDEFINED,
                ..PROPERTY
            },
            Property {
                item: item("rep:privileges", OnParentVersionAction::COPY)
                    .mandatory()
                    .protected(),
                required_type: PropertyType::NAME,
                is_multiple: true,
                ..PROPERTY
            },
            Property {
                item: item("rep:glob", OnParentVersionAction::COPY).protected(),
                ..PROPERTY
            },
            Property {
                item: item("rep:nodePath", OnParentVersionAction::COPY).protected(),
                required_type: PropertyType::PATH,
                ..PROPERTY
            },
            Property {
                item: item("rep:principalName", OnParentVersionAction::COPY)
                    .mandatory()
                    .protected(),
                ..PROPERTY
            },
        ],
        ..NODE_TYPE
    },
    NodeType {
        name: "rep:ACL",
        has_orderable_child_nodes: true,
        supertypes: &["rep:Policy"],
        child_nodes: &[ChildNode {
            item: item("*", OnParentVersionAction::IGNORE).protected(),
            required_primary_type: "rep:ACE",
            default_primary_type: Some("rep:GrantACE"),
            allows_same_name_siblings: false,
        }],
        ..NODE_TYPE
    },
    NodeType {
        name: "rep:AccessControl",
        supertypes: &["nt:base"],
        child_nodes: &[
            ChildNode {
                item: item("*", OnParentVersionAction::IGNORE).protected(),
                required_primary_type: "rep:AccessControl",
                default_primary_type: None,
                allows_same_name_siblings: false,
            },
            ChildNode {
                item: item("*", OnParentVersionAction::IGNORE).protected(),
                required_primary_type: "rep:PrincipalAccessControl",
                default_primary_type: None,
                allows_same_name_siblings: false,
            },
        ],
        ..NODE_TYPE
    },
    NodeType {
        name: "rep:AccessControllable",
        kind: Kind::Mixin,
        child_nodes: &[ChildNode {
            item: item("rep:policy", OnParentVersionAction::IGNORE).protected(),
            required_primary_type: "rep:Policy",
            default_primary_type: None,
            allows_same_name_siblings: false,
        }],
        ..NODE_TYPE
    },
    NodeType {
        name: "rep:Activities",
        supertypes: &["nt:base"],
        child_nodes: &[
            ChildNode {
                item: item("*", OnParentVersionAction::ABORT).protected(),
                required_primary_type: "rep:Activities",
                default_primary_type: Some("rep:Activities"),
                allows_same_name_siblings: false,
            },
            ChildNode {
                item: item("*", OnParentVersionAction::ABORT).protected(),
                required_primary_type: "nt:activity",
                default_primary_type: Some("nt:activity"),
                allows_same_name_siblings: false,
            },
        ],
        ..NODE_TYPE
    },
    NodeType {
        name: "rep:Authorizable",
        kind: Kind::Abstract,
        supertypes: &["mix:referenceable", "nt:hierarchyNode"],
        properties: &[
            Property {
                item: item("*", OnParentVersionAction::COPY),
                required_type: PropertyType::UNDEFINED,
                ..PROPERTY
            },
            Property {
                item: item("*", OnParentVersionAction::COPY),
                required_type: PropertyType::UNDEFINED,
                is_multiple: true,
                ..PROPERTY
            },
            Property {
                item: item("rep:principalName", OnParentVersionAction::COPY)
                    .mandatory()
                    .protected(),
                ..PROPERTY
            },
        ],
        child_nodes: &[ChildNode {
            item: item("*", OnParentVersionAction::VERSION),
            required_primary_type: "nt:base",
            default_primary_type: Some("nt:unstructured"),
            allows_same_name_siblings: false,
        }],
        ..NODE_TYPE
    },
    NodeType {
        name: "rep:AuthorizableFolder",
        supertypes: &["nt:hierarchyNode"],
        child_nodes: &[
            ChildNode {
                item: item("*", OnParentVersionAction::VERSION),
                required_primary_type: "rep:AuthorizableFolder",
                default_primary_type: Some("rep:AuthorizableFolder"),
                allows_same_name_siblings: false,
            },
            ChildNode {
                item: item("*", OnParentVersionAction::VERSION),
                required_primary_type: "rep:Authorizable",
                default_primary_type: Some("rep:User"),
                allows_same_name_siblings: false,
            },
        ],
        ..NODE_TYPE
    },
    NodeType {
        name: "rep:Configurations",
        supertypes: &["nt:base"],
        child_nodes: &[
            ChildNode {
                item: item("*", OnParentVersionAction::ABORT),
                required_primary_type: "rep:Configurations",
                default_primary_type: Some("rep:Configurations"),
                allows_same_name_siblings: false,
            },
            ChildNode {
                item: item("*", OnParentVersionAction::ABORT),
                required_primary_type: "nt:configuration",
                default_primary_type: Some("nt:configuration"),
                allows_same_name_siblings: false,
            },
        ],
        ..NODE_TYPE
    },
    NodeType {
        name: "rep:DenyACE",
        supertypes: &["rep:ACE"],
        ..NODE_TYPE
    },
    NodeType {
        name: "rep:GrantACE",
        supertypes: &["rep:ACE"],
        ..NODE_TYPE
    },
    NodeType {
        name: "rep:Group",
        supertypes: &["rep:Authorizable"],
        properties: &[Property {
            item: item("rep:members", OnParentVersionAction::COPY).protected(),
            required_type: PropertyType::WEAKREFERENCE,
            is_multiple: true,
            value_constraints: &["rep:Authorizable"],
            ..PROPERTY
        }],
        child_nodes: &[ChildNode {
            item: item("rep:members", OnParentVersionAction::VERSION).protected(),
            required_primary_type: "rep:Members",
            default_primary_type: Some("rep:Members"),
            allows_same_name_siblings: true,
        }],
        ..NODE_TYPE
    },
    NodeType {
        name: "rep:Impersonatable",
        kind: Kind::Mixin,
        properties: &[Property {
            item: item("rep:impersonators", OnParentVersionAction::COPY).protected(),
            is_multiple: true,
            ..PROPERTY
        }],
        ..NODE_TYPE
    },
    NodeType {
        name: "rep:Members",
        has_orderable_child_nodes: true,
        supertypes: &["nt:base"],
        properties: &[Property {
            item: item("*", OnParentVersionAction::COPY).protected(),
            required_type: PropertyType::WEAKREFERENCE,
            value_constraints: &["rep:Authorizable"],
            ..PROPERTY
        }],
        child_nodes: &[ChildNode {
            item: item("*", OnParentVersionAction::COPY).protected(),
            required_primary_type: "rep:Members",
            default_primary_type: Some("rep:Members"),
            allows_same_name_siblings: true,
        }],
        ..NODE_TYPE
    },
    NodeType {
        name: "rep:Policy",
        kind: Kind::Abstract,
        supertypes: &["nt:base"],
        ..NODE_TYPE
    },
    NodeType {
        name: "rep:PrincipalAccessControl",
        supertypes: &["rep:AccessControl"],
        child_nodes: &[ChildNode {
            item: item("rep:policy", OnParentVersionAction::IGNORE).protected(),
            required_primary_type: "rep:Policy",
            default_primary_type: None,
            allows_same_name_siblings: false,
        }],
        ..NODE_TYPE
    },
    NodeType {
        name: "rep:RepoAccessControllable",
        kind: Kind::Mixin,
        child_nodes: &[ChildNode {
            item: item("rep:repoPolicy", OnParentVersionAction::IGNORE).protected(),
            required_primary_type: "rep:Policy",
            default_primary_type: None,
            allows_same_name_siblings: false,
        }],
        ..NODE_TYPE
    },
    NodeType {
        name: "rep:RetentionManageable",
        kind: Kind::Mixin,
        properties: &[
            Property {
                item: item("rep:retentionPolicy", OnParentVersionAction::IGNORE).protected(),
                required_type: PropertyType::UNDEFINED,
                ..PROPERTY
            },
            Property {
                item: item("rep:hold", OnParentVersionAction::IGNORE).protected(),
                required_type: PropertyType::UNDEFINED,
                is_multiple: true,
                ..PROPERTY
            },
        ],
        ..NODE_TYPE
    },
    NodeType {
        name: "rep:User",
        supertypes: &["rep:Authorizable", "rep:Impersonatable"],
        properties: &[
            Property {
                item: item("rep:password", OnParentVersionAction::COPY)
                    .mandatory()
                    .protected(),
                ..PROPERTY
            },
            Property {
                item: item("rep:disabled", OnParentVersionAction::COPY).protected(),
                ..PROPERTY
            },
        ],
        ..NODE_TYPE
    },
    NodeType {
        name: "rep:VersionReference",
        kind: Kind::Mixin,
        properties: &[Property {
            item: item("rep:versions", OnParentVersionAction::COPY).protected(),
            required_type: PropertyType::REFERENCE,
            is_multiple: true,
            ..PROPERTY
        }],
        ..NODE_TYPE
    },
    NodeType {
        name: "rep:nodeTypes",
        supertypes: &["nt:base"],
        child_nodes: &[ChildNode {
            item: item("*", OnParentVersionAction::ABORT).protected(),
            required_primary_type: "nt:nodeType",
            default_primary_type: Some("nt:nodeType"),
            allows_same_name_siblings: false,
        }],
        ..NODE_TYPE
    },
    NodeType {
        name: "rep:root",
        has_orderable_child_nodes: true,
        supertypes: &["nt:unstructured"],
        child_nodes: &[ChildNode {
            item: item("jcr:system", OnParentVersionAction::IGNORE).mandatory(),
            required_primary_type: "rep:system",
            default_primary_type: Some("rep:system"),
            allows_same_name_siblings: false,
        }],
        ..NODE_TYPE
    },
    NodeType {
        name: "rep:system",
        has_orderable_child_nodes: true,
        supertypes: &["nt:base"],
        child_nodes: &[
            ChildNode {
                item: item("*", OnParentVersionAction::IGNORE),
                required_primary_type: "nt:base",
                default_primary_type: Some("nt:base"),
                allows_same_name_siblings: false,
            },
            ChildNode {
                item: item("jcr:versionStorage", OnParentVersionAction::ABORT)
                    .mandatory()
                    .protected(),
                required_primary_type: "rep:versionStorage",
                default_primary_type: Some("rep:versionStorage"),
                allows_same_name_siblings: false,
            },
            ChildNode {
                item: item("jcr:activities", OnParentVersionAction::ABORT)
                    .mandatory()
                    .protected(),
                required_primary_type: "rep:Activities",
                default_primary_type: Some("rep:Activities"),
                allows_same_name_siblings: false,
            },
            ChildNode {
                item: item("jcr:configurations", OnParentVersionAction::ABORT).protected(),
                required_primary_type: "rep:Configurations",
                default_primary_type: Some("rep:Configurations"),
                allows_same_name_siblings: false,
            },
            ChildNode {
                item: item("jcr:nodeTypes", OnParentVersionAction::ABORT)
                    .mandatory()
                    .protected(),
                required_primary_type: "rep:nodeTypes",
                default_primary_type: Some("rep:nodeTypes"),
                allows_same_name_siblings: false,
            },
        ],
        ..NODE_TYPE
    },
    NodeType {
        name: "rep:versionStorage",
        supertypes: &["nt:base"],
        child_nodes: &[
            ChildNode {
                item: item("*", OnParentVersionAction::ABORT).protected(),
                required_primary_type: "nt:versionHistory",
                default_primary_type: Some("nt:versionHistory"),
                allows_same_name_siblings: false,
            },
            ChildNode {
                item: item("*", OnParentVersionAction::ABORT).protected(),
                required_primary_type: "rep:versionStorage",
                default_primary_type: Some("rep:versionStorage"),
                allows_same_name_siblings: false,
            },
        ],
        ..NODE_TYPE
    },
];
