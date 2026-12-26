use super::*;

const DM_A: &str = "dm-aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const DM_B: &str = "dm-bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
const REV: &str = "rev-0123456789abcdef0123456789abcdef";
const EP_ID: &str = "ep-0123456789abcdef0123456789abcdef";

pub(super) fn property(key: &str, schema: JsonSchema, required: bool) -> DataModelProperty {
    DataModelProperty {
        key: key.into(),
        schema,
        description: None,
        example: None,
        mock_hint: None,
        required,
    }
}

pub(super) fn object_schema(
    properties: Vec<DataModelProperty>,
    required: Vec<String>,
    additional_properties: bool,
) -> JsonSchema {
    JsonSchema::Object_ {
        properties,
        required,
        additional_properties,
    }
}

fn string_schema(
    pattern: Option<&str>,
    min_length: Option<u64>,
    max_length: Option<u64>,
    enum_: Option<Vec<&str>>,
) -> JsonSchema {
    JsonSchema::String_ {
        pattern: pattern.map(str::to_owned),
        min_length,
        max_length,
        enum_: enum_.map(|values| values.into_iter().map(str::to_owned).collect()),
    }
}

pub(super) fn entry(
    status_code: Vec<u16>,
    headers_schema: JsonSchema,
    body_schema: JsonSchema,
) -> EndpointResponseEntry {
    EndpointResponseEntry {
        status_code,
        headers_schema,
        body_schema,
        description: None,
        examples: vec![],
    }
}

pub(super) fn map(entries: Vec<EndpointResponseEntry>) -> EndpointResponseMapV2 {
    EndpointResponseMapV2 {
        endpoint_id: EndpointId(EP_ID.into()),
        revision: REV.into(),
        responses: entries,
    }
}

pub(super) fn issue_paths(issues: &[ResponseInstanceIssue]) -> Vec<&str> {
    issues.iter().map(|issue| issue.path.as_str()).collect()
}

#[test]
fn matching_entry_validates_headers_and_body_with_pattern_enum_and_required() {
    let headers = object_schema(
        vec![property(
            "x-request-id",
            string_schema(Some("^[a-z0-9-]+$"), Some(1), Some(32), None),
            true,
        )],
        vec!["x-request-id".into()],
        false,
    );
    let body = object_schema(
        vec![
            property(
                "id",
                string_schema(Some("^[a-z0-9]+$"), Some(1), Some(16), None),
                true,
            ),
            property(
                "role",
                string_schema(None, None, None, Some(vec!["admin", "user"])),
                true,
            ),
            property(
                "tags",
                JsonSchema::Array_ {
                    items: Box::new(string_schema(None, Some(1), None, None)),
                    min_items: Some(1),
                    max_items: Some(3),
                },
                false,
            ),
        ],
        vec!["id".into(), "role".into()],
        false,
    );
    let response_map = map(vec![entry(vec![200], headers, body)]);
    let result = validate_response_payload(
        &response_map,
        200,
        r#"{"x-request-id":"req-42"}"#,
        r#"{"id":"u1","role":"admin","tags":["a"]}"#,
        &DataModelCatalog::new(),
    );
    assert!(result.passed, "issues: {:?}", result.issues);
    assert_eq!(result.matched_entry_index, Some(0));
    assert_eq!(result.status_code, 200);
}

#[test]
fn failures_list_required_type_additional_property_pattern_and_enum_paths() {
    let body = object_schema(
        vec![
            property(
                "id",
                string_schema(Some("^[a-z]+$"), None, None, None),
                true,
            ),
            property(
                "role",
                string_schema(None, None, None, Some(vec!["admin"])),
                true,
            ),
            property(
                "age",
                JsonSchema::Integer_ {
                    minimum: None,
                    maximum: None,
                    multiple_of: None,
                },
                false,
            ),
            property(
                "tags",
                JsonSchema::Array_ {
                    items: Box::new(JsonSchema::String_ {
                        pattern: None,
                        min_length: None,
                        max_length: None,
                        enum_: None,
                    }),
                    min_items: Some(1),
                    max_items: None,
                },
                false,
            ),
        ],
        vec!["id".into(), "role".into(), "missing".into()],
        false,
    );
    let response_map = map(vec![entry(vec![200], JsonSchema::Null, body)]);
    let result = validate_response_payload(
        &response_map,
        200,
        "{}",
        r#"{"id":"BAD","role":"guest","age":"old","tags":[],"extra":true}"#,
        &DataModelCatalog::new(),
    );
    assert!(!result.passed);
    assert_eq!(result.matched_entry_index, Some(0));
    let paths = issue_paths(&result.issues);
    assert!(paths.contains(&"body.missing"), "{paths:?}");
    assert!(paths.contains(&"body.id"), "{paths:?}");
    assert!(paths.contains(&"body.role"), "{paths:?}");
    assert!(paths.contains(&"body.age"), "{paths:?}");
    assert!(paths.contains(&"body.tags"), "{paths:?}");
    assert!(paths.contains(&"body.extra"), "{paths:?}");
    assert!(result
        .issues
        .iter()
        .any(|issue| issue.path == "body.age" && issue.message.contains("Expected integer")));
    assert!(result
        .issues
        .iter()
        .any(|issue| issue.path == "body.extra" && issue.message.contains("Additional property")));
    assert!(result
        .issues
        .iter()
        .any(|issue| issue.path == "body.id" && issue.message.contains("pattern")));
    assert!(result
        .issues
        .iter()
        .any(|issue| issue.path == "body.role" && issue.message.contains("enum")));
}

#[test]
fn additional_properties_true_allows_extra_keys() {
    let body = object_schema(
        vec![property(
            "id",
            JsonSchema::String_ {
                pattern: None,
                min_length: None,
                max_length: None,
                enum_: None,
            },
            false,
        )],
        vec![],
        true,
    );
    let response_map = map(vec![entry(vec![200], JsonSchema::Null, body)]);
    let result = validate_response_payload(
        &response_map,
        200,
        "{}",
        r#"{"id":"u1","extra":{"nested":true}}"#,
        &DataModelCatalog::new(),
    );
    assert!(result.passed, "issues: {:?}", result.issues);
}

#[test]
fn unmatched_status_targets_status_and_never_applies_another_entry() {
    let strict_body = object_schema(
        vec![property(
            "id",
            JsonSchema::String_ {
                pattern: None,
                min_length: None,
                max_length: None,
                enum_: None,
            },
            true,
        )],
        vec!["id".into()],
        false,
    );
    let response_map = map(vec![entry(vec![200], JsonSchema::Null, strict_body)]);
    let result =
        validate_response_payload(&response_map, 404, "{}", "{}", &DataModelCatalog::new());
    assert!(!result.passed);
    assert_eq!(result.matched_entry_index, None);
    assert_eq!(result.issues.len(), 1, "{:?}", result.issues);
    assert_eq!(result.issues[0].target, ResponseValidationTarget::Status);
    assert_eq!(result.issues[0].path, "statusCode");
    assert!(result.issues[0].message.contains("404"));
}

#[test]
fn status_out_of_range_fails_with_status_issue() {
    let response_map = map(vec![entry(vec![200], JsonSchema::Null, JsonSchema::Null)]);
    for status in [0, 600] {
        let result =
            validate_response_payload(&response_map, status, "{}", "{}", &DataModelCatalog::new());
        assert!(!result.passed);
        assert_eq!(result.matched_entry_index, None);
        assert!(result
            .issues
            .iter()
            .any(|issue| issue.target == ResponseValidationTarget::Status));
    }
}

#[test]
fn null_contracts_skip_validation_but_invalid_json_still_fails() {
    let response_map = map(vec![entry(vec![200], JsonSchema::Null, JsonSchema::Null)]);
    let passed = validate_response_payload(
        &response_map,
        200,
        r#"{"anything":1}"#,
        "[1,2,3]",
        &DataModelCatalog::new(),
    );
    assert!(passed.passed, "issues: {:?}", passed.issues);

    let empty_headers =
        validate_response_payload(&response_map, 200, "", "null", &DataModelCatalog::new());
    assert!(empty_headers.passed, "issues: {:?}", empty_headers.issues);

    let bad_body =
        validate_response_payload(&response_map, 200, "{}", "{", &DataModelCatalog::new());
    assert!(!bad_body.passed);
    assert_eq!(bad_body.issues.len(), 1);
    assert_eq!(bad_body.issues[0].target, ResponseValidationTarget::Body);
    assert_eq!(bad_body.issues[0].path, "body");

    let bad_headers =
        validate_response_payload(&response_map, 200, "[]", "{}", &DataModelCatalog::new());
    assert!(!bad_headers.passed);
    assert_eq!(
        bad_headers.issues[0].target,
        ResponseValidationTarget::Headers
    );
    assert_eq!(bad_headers.issues[0].path, "headers");
}

#[test]
fn ref_target_is_validated_and_unknown_or_cyclic_refs_fail() {
    let target = object_schema(
        vec![property(
            "name",
            JsonSchema::String_ {
                pattern: None,
                min_length: Some(1),
                max_length: None,
                enum_: None,
            },
            true,
        )],
        vec!["name".into()],
        false,
    );
    let mut catalog = DataModelCatalog::new();
    catalog.insert(DM_B, target).unwrap();
    let body = object_schema(
        vec![property(
            "user",
            JsonSchema::Ref_ { path: DM_B.into() },
            true,
        )],
        vec!["user".into()],
        false,
    );
    let response_map = map(vec![entry(
        vec![200],
        JsonSchema::Null,
        JsonSchema::Ref_ { path: DM_B.into() },
    )]);
    let passed = validate_response_payload(&response_map, 200, "{}", r#"{"name":"Ada"}"#, &catalog);
    assert!(passed.passed, "issues: {:?}", passed.issues);

    let response_with_nested = map(vec![entry(vec![200], JsonSchema::Null, body)]);
    let nested_bad =
        validate_response_payload(&response_with_nested, 200, "{}", r#"{"user":{}}"#, &catalog);
    assert!(!nested_bad.passed);
    assert!(issue_paths(&nested_bad.issues).contains(&"body.user.name"));

    let unknown = map(vec![entry(
        vec![200],
        JsonSchema::Null,
        JsonSchema::Ref_ { path: DM_A.into() },
    )]);
    let unknown_result = validate_response_payload(&unknown, 200, "{}", "{}", &catalog);
    assert!(!unknown_result.passed);
    assert!(unknown_result.issues.iter().any(|issue| {
        issue.target == ResponseValidationTarget::Contract && issue.path == "bodySchema"
    }));

    let mut cyclic = DataModelCatalog::new();
    cyclic
        .insert(DM_A, JsonSchema::Ref_ { path: DM_B.into() })
        .unwrap();
    cyclic
        .insert(DM_B, JsonSchema::Ref_ { path: DM_A.into() })
        .unwrap();
    let cyclic_result = validate_response_payload(&unknown, 200, "{}", "{}", &cyclic);
    assert!(!cyclic_result.passed);
    assert!(cyclic_result.issues.iter().any(|issue| {
        issue.target == ResponseValidationTarget::Contract && issue.message.contains("Cyclic")
    }));
}
