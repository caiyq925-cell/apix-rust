use super::instance_tests::{entry, issue_paths, map, object_schema, property};
use super::*;

#[test]
fn combinators_arrays_and_numeric_bounds_are_checked() {
    let one_of = JsonSchema::OneOf {
        variants: vec![
            JsonSchema::String_ {
                pattern: None,
                min_length: None,
                max_length: None,
                enum_: None,
            },
            JsonSchema::Integer_ {
                minimum: None,
                maximum: None,
                multiple_of: None,
            },
        ],
    };
    let one_of_map = map(vec![entry(vec![200], JsonSchema::Null, one_of)]);
    assert!(
        validate_response_payload(&one_of_map, 200, "{}", r#""ok""#, &DataModelCatalog::new())
            .passed
    );
    assert!(
        validate_response_payload(&one_of_map, 200, "{}", "7", &DataModelCatalog::new()).passed
    );
    let one_of_bad =
        validate_response_payload(&one_of_map, 200, "{}", "true", &DataModelCatalog::new());
    assert!(!one_of_bad.passed);
    assert!(one_of_bad
        .issues
        .iter()
        .any(|issue| issue.message.contains("oneOf")));

    let all_of = JsonSchema::AllOf {
        all_of: vec![
            object_schema(
                vec![property(
                    "a",
                    JsonSchema::Integer_ {
                        minimum: None,
                        maximum: None,
                        multiple_of: None,
                    },
                    true,
                )],
                vec!["a".into()],
                true,
            ),
            object_schema(
                vec![property(
                    "b",
                    JsonSchema::Integer_ {
                        minimum: None,
                        maximum: None,
                        multiple_of: None,
                    },
                    true,
                )],
                vec!["b".into()],
                true,
            ),
        ],
    };
    let all_of_map = map(vec![entry(vec![200], JsonSchema::Null, all_of)]);
    assert!(
        validate_response_payload(
            &all_of_map,
            200,
            "{}",
            r#"{"a":1,"b":2}"#,
            &DataModelCatalog::new()
        )
        .passed
    );
    let all_of_bad = validate_response_payload(
        &all_of_map,
        200,
        "{}",
        r#"{"a":1}"#,
        &DataModelCatalog::new(),
    );
    assert!(issue_paths(&all_of_bad.issues).contains(&"body.b"));

    let body = object_schema(
        vec![
            property(
                "items",
                JsonSchema::Array_ {
                    items: Box::new(JsonSchema::Integer_ {
                        minimum: Some(1),
                        maximum: Some(5),
                        multiple_of: Some(2),
                    }),
                    min_items: Some(2),
                    max_items: Some(4),
                },
                false,
            ),
            property(
                "ratio",
                JsonSchema::Number_ {
                    minimum: Some(0.0),
                    maximum: Some(1.0),
                    multiple_of: Some(0.25),
                },
                false,
            ),
        ],
        vec![],
        true,
    );
    let response_map = map(vec![entry(vec![200], JsonSchema::Null, body)]);
    let result = validate_response_payload(
        &response_map,
        200,
        "{}",
        r#"{"items":[1,4,7,"x"],"ratio":1.3}"#,
        &DataModelCatalog::new(),
    );
    assert!(!result.passed);
    let paths = issue_paths(&result.issues);
    assert!(paths.contains(&"body.items[0]"), "{paths:?}");
    assert!(paths.contains(&"body.items[2]"), "{paths:?}");
    assert!(paths.contains(&"body.items[3]"), "{paths:?}");
    assert!(paths.contains(&"body.ratio"), "{paths:?}");
}
