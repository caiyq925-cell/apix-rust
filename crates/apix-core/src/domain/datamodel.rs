//! Workspace formatVersion 2 DataModel, JSON Schema subset and multi-status response maps.
//! Pure domain types and validation; no filesystem or IPC dependencies.

#[path = "datamodel/instance.rs"]
mod instance;
#[path = "datamodel/instance_schema.rs"]
mod instance_schema;
#[path = "datamodel/resolve.rs"]
mod resolve;
#[path = "datamodel/schema.rs"]
mod schema;
#[path = "datamodel/validate.rs"]
mod validate;

pub use instance::*;
pub use resolve::*;
pub use schema::*;
pub use validate::*;

use super::*;

pub const DATAMODEL_NOT_FOUND: &str = "DATAMODEL_NOT_FOUND";
pub const RESPONSE_MAP_NOT_FOUND: &str = "RESPONSE_MAP_NOT_FOUND";

pub const MAX_DATAMODEL_NAME_BYTES: usize = 128;
pub const MAX_DATAMODEL_DESCRIPTION_BYTES: usize = 4096;
pub const MAX_DATAMODEL_EXAMPLES: usize = 32;
pub const MAX_DATA_EXAMPLE_LABEL_BYTES: usize = 128;
pub const MAX_MOCK_HINT_BYTES: usize = 256;
pub const MAX_SCHEMA_DEPTH: usize = 16;
pub const MAX_SCHEMA_PROPERTIES: usize = 256;
pub const MAX_SCHEMA_ENUM_ITEMS: usize = 100;
pub const MAX_SCHEMA_PATTERN_BYTES: usize = 256;
pub const MAX_SCHEMA_COMBINATOR_VARIANTS: usize = 16;
pub const MIN_HTTP_STATUS_CODE: u16 = 1;
pub const MAX_HTTP_STATUS_CODE: u16 = 599;

/// Stable DataModel identifier grammar: exactly `dm-<32 lowercase hex>`.
pub fn is_safe_datamodel_id(value: &str) -> bool {
    let Some(hex) = value.strip_prefix("dm-") else {
        return false;
    };
    hex.len() == 32
        && hex
            .bytes()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct DataModelId(pub String);

/// Project-level reusable schema asset stored under a collection directory.
#[derive(Debug, Clone, PartialEq)]
pub struct DataModelV2 {
    pub id: DataModelId,
    pub revision: String,
    pub name: String,
    pub description: Option<String>,
    pub schema: JsonSchema,
    pub examples: Vec<DataExample>,
    pub metadata: MetadataV2,
}

/// Draft used to create a DataModel; the store assigns the stable id and revision.
#[derive(Debug, Clone, PartialEq)]
pub struct DataModelDraft {
    pub name: String,
    pub description: Option<String>,
    pub schema: JsonSchema,
    pub examples: Vec<DataExample>,
    pub metadata: MetadataV2,
}

impl DataModelDraft {
    pub fn into_datamodel(self, id: DataModelId, revision: String) -> DataModelV2 {
        DataModelV2 {
            id,
            revision,
            name: self.name,
            description: self.description,
            schema: self.schema,
            examples: self.examples,
            metadata: self.metadata,
        }
    }
}

/// One HTTP status (or status set) mapped to header/body schemas and examples.
#[derive(Debug, Clone, PartialEq)]
pub struct EndpointResponseEntry {
    pub status_code: Vec<u16>,
    pub headers_schema: JsonSchema,
    pub body_schema: JsonSchema,
    pub description: Option<String>,
    pub examples: Vec<DataExample>,
}

/// Optional 0–1 multi-status response map bound to an Endpoint by `endpoint_id`.
#[derive(Debug, Clone, PartialEq)]
pub struct EndpointResponseMapV2 {
    pub endpoint_id: EndpointId,
    pub revision: String,
    pub responses: Vec<EndpointResponseEntry>,
}

/// Draft used to create or replace a response map; the store assigns the revision.
#[derive(Debug, Clone, PartialEq)]
pub struct EndpointResponseMapDraft {
    pub responses: Vec<EndpointResponseEntry>,
}

impl AppError {
    pub fn datamodel_not_found() -> Self {
        Self::new(DATAMODEL_NOT_FOUND, "DataModel was not found", false)
    }

    pub fn response_map_not_found() -> Self {
        Self::new(
            RESPONSE_MAP_NOT_FOUND,
            "Endpoint response map was not found",
            false,
        )
    }

    pub fn datamodel_conflict(current_revision: &str) -> Self {
        let mut details = std::collections::BTreeMap::new();
        details.insert("currentRevision".to_owned(), current_revision.to_owned());
        Self {
            code: error_codes::SAVE_CONFLICT.to_owned(),
            message: "The DataModel was changed after this draft was loaded".to_owned(),
            retryable: false,
            field_errors: Vec::new(),
            details,
        }
    }

    pub fn response_map_conflict(current_revision: &str) -> Self {
        let mut details = std::collections::BTreeMap::new();
        details.insert("currentRevision".to_owned(), current_revision.to_owned());
        Self {
            code: error_codes::SAVE_CONFLICT.to_owned(),
            message: "The endpoint response map was changed after this draft was loaded".to_owned(),
            retryable: false,
            field_errors: Vec::new(),
            details,
        }
    }
}

#[cfg(test)]
#[path = "datamodel/instance_schema_tests.rs"]
mod instance_schema_tests;
#[cfg(test)]
#[path = "datamodel/instance_tests.rs"]
mod instance_tests;
#[cfg(test)]
#[path = "datamodel/tests.rs"]
mod tests;
