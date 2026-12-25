use super::*;
use crate::domain::{error_codes, MetadataV2};

const DM_A: &str = "dm-aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const DM_B: &str = "dm-bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
const DM_C: &str = "dm-cccccccccccccccccccccccccccccccc";
const REV: &str = "rev-0123456789abcdef0123456789abcdef";
const EP_ID: &str = "ep-0123456789abcdef0123456789abcdef";

fn object_with(properties: Vec<DataModelProperty>, required: Vec<String>) -> JsonSchema {
    JsonSchema::Object_ {
        properties,
        required,
        additional_properties: true,
    }
}

fn property(key: &str, schema: JsonSchema, required: bool) -> DataModelProperty {
    DataModelProperty {
        key: key.into(),
        schema,
        description: None,
        example: None,
        mock_hint: None,
        required,
    }
}

fn sample_model(id: &str, schema: JsonSchema) -> DataModelV2 {
    DataModelV2 {
        id: DataModelId(id.into()),
        revision: REV.into(),
        name: "User".into(),
        description: Some("A user".into()),
        schema,
        examples: vec![DataExample {
            label: "sample".into(),
            value: serde_json::json!({"id": "1"}),
        }],
        metadata: MetadataV2::default(),
    }
}

#[test]
fn datamodel_id_grammar_accepts_only_lowercase_dm_hex() {
    assert!(is_safe_datamodel_id(DM_A));
    assert!(!is_safe_datamodel_id("ep-aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"));
    assert!(!is_safe_datamodel_id("dm-AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA"));
    assert!(!is_safe_datamodel_id("dm-aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"));
    assert!(!is_safe_datamodel_id(
        "dm-aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
    ));
}

#[test]
fn valid_object_schema_and_model_pass_validation() {
    let schema = object_with(
        vec![property("id", JsonSchema::string(), true)],
        vec!["id".into()],
    );
    assert!(validate_json_schema(&schema, "schema").is_empty());
    assert!(validate_datamodel_v2(&sample_model(DM_A, schema)).is_empty());
}

#[test]
fn schema_rejects_depth_properties_enum_pattern_and_ref_grammar() {
    let mut nested = JsonSchema::string();
    for _ in 0..MAX_SCHEMA_DEPTH {
        nested = JsonSchema::Array_ {
            items: Box::new(nested),
            min_items: None,
            max_items: None,
        };
    }
    assert!(validate_json_schema(&nested, "schema")
        .iter()
        .any(|issue| issue.message.contains("depth")));

    let properties = (0..=MAX_SCHEMA_PROPERTIES)
        .map(|index| property(&format!("k{index}"), JsonSchema::Boolean, false))
        .collect();
    assert!(
        validate_json_schema(&object_with(properties, vec![]), "schema")
            .iter()
            .any(|issue| issue.field == "schema.properties")
    );

    let too_many_enum = JsonSchema::String_ {
        pattern: None,
        min_length: None,
        max_length: None,
        enum_: Some((0..=MAX_SCHEMA_ENUM_ITEMS).map(|n| n.to_string()).collect()),
    };
    assert!(validate_json_schema(&too_many_enum, "schema")
        .iter()
        .any(|issue| issue.field == "schema.enum"));

    let bad_pattern = JsonSchema::String_ {
        pattern: Some("(".into()),
        min_length: None,
        max_length: None,
        enum_: None,
    };
    assert!(validate_json_schema(&bad_pattern, "schema")
        .iter()
        .any(|issue| issue.field == "schema.pattern"));

    let long_pattern = JsonSchema::String_ {
        pattern: Some("a".repeat(MAX_SCHEMA_PATTERN_BYTES + 1)),
        min_length: None,
        max_length: None,
        enum_: None,
    };
    assert!(validate_json_schema(&long_pattern, "schema")
        .iter()
        .any(|issue| issue.field == "schema.pattern"));

    let bad_ref = JsonSchema::Ref_ {
        path: "#/defs/User".into(),
    };
    assert!(validate_json_schema(&bad_ref, "schema")
        .iter()
        .any(|issue| issue.field == "schema.$ref"));
}

#[test]
fn schema_rejects_empty_combinators_duplicate_keys_and_required_mismatch() {
    assert!(
        validate_json_schema(&JsonSchema::OneOf { variants: vec![] }, "schema")
            .iter()
            .any(|issue| issue.field == "schema.oneOf")
    );
    assert!(
        validate_json_schema(&JsonSchema::AllOf { all_of: vec![] }, "schema")
            .iter()
            .any(|issue| issue.field == "schema.allOf")
    );

    let duplicate = object_with(
        vec![
            property("id", JsonSchema::string(), false),
            property("id", JsonSchema::Boolean, false),
        ],
        vec![],
    );
    assert!(validate_json_schema(&duplicate, "schema")
        .iter()
        .any(|issue| issue.message.contains("unique")));

    let mismatch = object_with(
        vec![property("id", JsonSchema::string(), false)],
        vec!["id".into()],
    );
    assert!(validate_json_schema(&mismatch, "schema")
        .iter()
        .any(|issue| issue.message.contains("required")));
}

#[test]
fn response_map_rejects_overlapping_status_codes_and_non_object_headers() {
    let overlapping = EndpointResponseMapV2 {
        endpoint_id: EndpointId(EP_ID.into()),
        revision: REV.into(),
        responses: vec![
            EndpointResponseEntry {
                status_code: vec![200, 201],
                headers_schema: JsonSchema::Null,
                body_schema: JsonSchema::string(),
                description: None,
                examples: vec![],
            },
            EndpointResponseEntry {
                status_code: vec![201],
                headers_schema: JsonSchema::object(vec![], vec![]),
                body_schema: JsonSchema::Null,
                description: None,
                examples: vec![],
            },
        ],
    };
    assert!(validate_response_map_v2(&overlapping)
        .iter()
        .any(|issue| issue.message.contains("overlap")));

    let bad_headers = EndpointResponseMapV2 {
        endpoint_id: EndpointId(EP_ID.into()),
        revision: REV.into(),
        responses: vec![EndpointResponseEntry {
            status_code: vec![200],
            headers_schema: JsonSchema::string(),
            body_schema: JsonSchema::Null,
            description: None,
            examples: vec![],
        }],
    };
    assert!(validate_response_map_v2(&bad_headers)
        .iter()
        .any(|issue| issue.field == "responses[0].headersSchema"));

    let bad_status = EndpointResponseMapV2 {
        endpoint_id: EndpointId(EP_ID.into()),
        revision: REV.into(),
        responses: vec![EndpointResponseEntry {
            status_code: vec![0, 600],
            headers_schema: JsonSchema::Null,
            body_schema: JsonSchema::Null,
            description: None,
            examples: vec![],
        }],
    };
    assert!(validate_response_map_v2(&bad_status)
        .iter()
        .any(|issue| issue.field.starts_with("responses[0].statusCode")));
}

#[test]
fn resolve_expands_cross_model_refs_and_rejects_unknown_or_cyclic_refs() {
    let mut catalog = DataModelCatalog::new();
    catalog
        .insert(
            DM_B,
            object_with(
                vec![property("name", JsonSchema::string(), true)],
                vec!["name".into()],
            ),
        )
        .unwrap();
    catalog
        .insert(
            DM_A,
            object_with(
                vec![property(
                    "user",
                    JsonSchema::Ref_ { path: DM_B.into() },
                    true,
                )],
                vec!["user".into()],
            ),
        )
        .unwrap();
    let resolved = resolve_json_schema(catalog.get(DM_A).unwrap(), &catalog).unwrap();
    match resolved {
        JsonSchema::Object_ { properties, .. } => {
            assert!(properties[0].schema.is_object());
        }
        other => panic!("expected object, got {other:?}"),
    }

    let mut unknown = DataModelCatalog::new();
    unknown
        .insert(DM_A, JsonSchema::Ref_ { path: DM_C.into() })
        .unwrap();
    let error = resolve_json_schema(unknown.get(DM_A).unwrap(), &unknown).unwrap_err();
    assert_eq!(error.code, error_codes::STORAGE_ERROR);

    let mut cyclic = DataModelCatalog::new();
    cyclic
        .insert(DM_A, JsonSchema::Ref_ { path: DM_B.into() })
        .unwrap();
    cyclic
        .insert(DM_B, JsonSchema::Ref_ { path: DM_A.into() })
        .unwrap();
    let error = validate_catalog_refs(&cyclic).unwrap_err();
    assert_eq!(error.code, error_codes::STORAGE_ERROR);
}

#[test]
fn catalog_detects_duplicate_ids_and_referencing_models() {
    let mut catalog = DataModelCatalog::new();
    catalog.insert(DM_A, JsonSchema::Boolean).unwrap();
    assert!(catalog.insert(DM_A, JsonSchema::Null).is_err());
    catalog
        .insert(DM_B, JsonSchema::Ref_ { path: DM_A.into() })
        .unwrap();
    assert_eq!(catalog.referencing_ids(DM_A), vec![DM_B.to_string()]);
}
