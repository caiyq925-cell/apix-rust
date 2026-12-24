//! Import/export IPC contract DTOs, command names and domain conversions.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{KeyValue, RequestDraft, WorkspaceOpenResponse};
use crate::domain;

pub const IMPORT_PLAN_CREATE_COMMAND: &str = "import_plan_create";
pub const IMPORT_PLAN_DISCARD_COMMAND: &str = "import_plan_discard";
pub const IMPORT_APPLY_COMMAND: &str = "import_apply";
pub const REQUEST_EXPORT_CURL_COMMAND: &str = "request_export_curl";

pub const IMPORT_INVALID_ERROR_CODE: &str = domain::error_codes::IMPORT_INVALID;
pub const IMPORT_UNSUPPORTED_ERROR_CODE: &str = domain::error_codes::IMPORT_UNSUPPORTED;
pub const IMPORT_TOO_LARGE_ERROR_CODE: &str = domain::error_codes::IMPORT_TOO_LARGE;
pub const IMPORT_PLAN_NOT_FOUND_ERROR_CODE: &str = domain::error_codes::IMPORT_PLAN_NOT_FOUND;
pub const IMPORT_PLAN_EXPIRED_ERROR_CODE: &str = domain::error_codes::IMPORT_PLAN_EXPIRED;
pub const IMPORT_CONFLICT_ERROR_CODE: &str = domain::error_codes::IMPORT_CONFLICT;
pub const EXPORT_INVALID_ERROR_CODE: &str = domain::error_codes::EXPORT_INVALID;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum ImportKind {
    Auto,
    Curl,
    Har,
    PostmanV21,
    PostmanV3,
    Openapi,
}

impl From<ImportKind> for domain::ImportKind {
    fn from(value: ImportKind) -> Self {
        match value {
            ImportKind::Auto => Self::Auto,
            ImportKind::Curl => Self::Curl,
            ImportKind::Har => Self::Har,
            ImportKind::PostmanV21 => Self::PostmanV21,
            ImportKind::PostmanV3 => Self::PostmanV3,
            ImportKind::Openapi => Self::Openapi,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum ImportFormat {
    Curl,
    Har,
    PostmanV21,
    PostmanV3,
    Openapi,
}

impl From<domain::ImportFormat> for ImportFormat {
    fn from(value: domain::ImportFormat) -> Self {
        match value {
            domain::ImportFormat::Curl => Self::Curl,
            domain::ImportFormat::Har => Self::Har,
            domain::ImportFormat::PostmanV21 => Self::PostmanV21,
            domain::ImportFormat::PostmanV3 => Self::PostmanV3,
            domain::ImportFormat::Openapi => Self::Openapi,
        }
    }
}

impl From<ImportFormat> for domain::ImportFormat {
    fn from(value: ImportFormat) -> Self {
        match value {
            ImportFormat::Curl => Self::Curl,
            ImportFormat::Har => Self::Har,
            ImportFormat::PostmanV21 => Self::PostmanV21,
            ImportFormat::PostmanV3 => Self::PostmanV3,
            ImportFormat::Openapi => Self::Openapi,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum ImportConflictPolicy {
    Skip,
    KeepBoth,
}

impl From<ImportConflictPolicy> for domain::ImportConflictPolicy {
    fn from(value: ImportConflictPolicy) -> Self {
        match value {
            ImportConflictPolicy::Skip => Self::Skip,
            ImportConflictPolicy::KeepBoth => Self::KeepBoth,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum MappingCategory {
    Complete,
    Partial,
    Unsupported,
    LostScript,
    UnrecognizedAuth,
    VariableToConfirm,
    SourceConflict,
    TargetConstraint,
}

impl From<domain::MappingCategory> for MappingCategory {
    fn from(value: domain::MappingCategory) -> Self {
        match value {
            domain::MappingCategory::Complete => Self::Complete,
            domain::MappingCategory::Partial => Self::Partial,
            domain::MappingCategory::Unsupported => Self::Unsupported,
            domain::MappingCategory::LostScript => Self::LostScript,
            domain::MappingCategory::UnrecognizedAuth => Self::UnrecognizedAuth,
            domain::MappingCategory::VariableToConfirm => Self::VariableToConfirm,
            domain::MappingCategory::SourceConflict => Self::SourceConflict,
            domain::MappingCategory::TargetConstraint => Self::TargetConstraint,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ImportSourceDto {
    pub kind: ImportFormat,
    pub key: String,
}

impl From<domain::ImportSource> for ImportSourceDto {
    fn from(value: domain::ImportSource) -> Self {
        Self {
            kind: value.kind.into(),
            key: value.key,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ImportFileInput {
    pub path: String,
    pub content: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ImportPlanCreateParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub expected_kind: Option<ImportKind>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub display_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub text: Option<String>,
    #[serde(default)]
    pub files: Vec<ImportFileInput>,
}

impl From<ImportPlanCreateParams> for domain::ImportPlanInput {
    fn from(value: ImportPlanCreateParams) -> Self {
        Self {
            kind: value.expected_kind.unwrap_or(ImportKind::Auto).into(),
            display_name: value.display_name,
            text: value.text,
            files: value
                .files
                .into_iter()
                .map(|file| domain::ImportInputFile {
                    path: file.path,
                    content: file.content,
                })
                .collect(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ImportDiagnosticDto {
    pub category: MappingCategory,
    pub source_path: String,
    pub message: String,
    pub preserved: bool,
}

impl From<domain::ImportDiagnostic> for ImportDiagnosticDto {
    fn from(value: domain::ImportDiagnostic) -> Self {
        Self {
            category: value.category.into(),
            source_path: value.source_path,
            message: value.message,
            preserved: value.preserved,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ImportMappingCountsDto {
    pub total: u32,
    pub complete: u32,
    pub partial: u32,
    pub unsupported: u32,
    pub lost_script: u32,
    pub unrecognized_auth: u32,
    pub variable_to_confirm: u32,
    pub source_conflict: u32,
    pub target_constraint: u32,
}

impl From<domain::MappingCounts> for ImportMappingCountsDto {
    fn from(value: domain::MappingCounts) -> Self {
        Self {
            total: value.total as u32,
            complete: value.complete as u32,
            partial: value.partial as u32,
            unsupported: value.unsupported as u32,
            lost_script: value.lost_script as u32,
            unrecognized_auth: value.unrecognized_auth as u32,
            variable_to_confirm: value.variable_to_confirm as u32,
            source_conflict: value.source_conflict as u32,
            target_constraint: value.target_constraint as u32,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ImportMappingReportDto {
    pub summary: ImportMappingCountsDto,
    pub entries: Vec<ImportDiagnosticDto>,
}

impl From<domain::MappingReport> for ImportMappingReportDto {
    fn from(value: domain::MappingReport) -> Self {
        Self {
            summary: value.summary.into(),
            entries: value.entries.into_iter().map(Into::into).collect(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ImportVariableToConfirmDto {
    pub key: String,
    pub suggested_value: String,
    pub source_path: String,
}

impl From<domain::ImportVariableToConfirm> for ImportVariableToConfirmDto {
    fn from(value: domain::ImportVariableToConfirm) -> Self {
        Self {
            key: value.key,
            suggested_value: value.suggested_value,
            source_path: value.source_path,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ImportPlanItem {
    pub item_id: String,
    pub source_path: String,
    pub folder_path: Vec<String>,
    pub name: String,
    pub method: String,
    pub url: String,
    pub selected: bool,
    pub status: MappingCategory,
    pub diagnostics: Vec<ImportDiagnosticDto>,
}

impl From<domain::ImportPlanItemView> for ImportPlanItem {
    fn from(value: domain::ImportPlanItemView) -> Self {
        Self {
            item_id: value.item_id,
            source_path: value.source_path,
            folder_path: value.folder_path,
            name: value.name,
            method: value.method,
            url: value.url,
            selected: value.selected,
            status: value.status.into(),
            diagnostics: value.diagnostics.into_iter().map(Into::into).collect(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ImportConflictDto {
    pub item_id: String,
    pub source_path: String,
    pub source_kind: ImportFormat,
    pub source_key: String,
    pub existing_request_id: String,
    pub action: String,
}

impl From<domain::ImportConflict> for ImportConflictDto {
    fn from(value: domain::ImportConflict) -> Self {
        Self {
            item_id: value.item_id,
            source_path: value.source_path,
            source_kind: value.source_kind.into(),
            source_key: value.source_key,
            existing_request_id: value.existing_request_id.0,
            action: value.action,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ImportPlanResponse {
    pub plan_id: String,
    pub format: ImportFormat,
    pub version: String,
    pub source_name: String,
    pub collection_name: String,
    pub collection_name_exists: bool,
    pub items: Vec<ImportPlanItem>,
    pub collection_variables: Vec<KeyValue>,
    pub variables_to_confirm: Vec<ImportVariableToConfirmDto>,
    pub mapping_report: ImportMappingReportDto,
    pub conflicts: Vec<ImportConflictDto>,
}

impl From<domain::ImportPlanView> for ImportPlanResponse {
    fn from(value: domain::ImportPlanView) -> Self {
        Self {
            plan_id: value.plan_id,
            format: value.format.into(),
            version: value.version,
            source_name: value.source_name,
            collection_name: value.collection_name,
            collection_name_exists: value.collection_name_exists,
            items: value.items.into_iter().map(Into::into).collect(),
            collection_variables: value
                .collection_variables
                .into_iter()
                .map(Into::into)
                .collect(),
            variables_to_confirm: value
                .variables_to_confirm
                .into_iter()
                .map(Into::into)
                .collect(),
            mapping_report: value.report.into(),
            conflicts: value.conflicts.into_iter().map(Into::into).collect(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ImportPlanDiscardParams {
    pub plan_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ImportPlanDiscardResponse {
    pub discarded: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ImportApplyParams {
    pub plan_id: String,
    pub selected_item_ids: Vec<String>,
    pub collection_name: String,
    pub conflict_policy: ImportConflictPolicy,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub variables: Option<Vec<KeyValue>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ImportCreatedRequestDto {
    pub item_id: String,
    pub request_id: String,
    pub name: String,
    pub source_path: String,
}

impl From<domain::ImportCreatedRequest> for ImportCreatedRequestDto {
    fn from(value: domain::ImportCreatedRequest) -> Self {
        Self {
            item_id: value.item_id,
            request_id: value.request_id.0,
            name: value.name,
            source_path: value.source_path,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ImportSkippedItemDto {
    pub item_id: String,
    pub source_path: String,
    pub reason: String,
    pub existing_request_id: Option<String>,
}

impl From<domain::ImportSkippedItem> for ImportSkippedItemDto {
    fn from(value: domain::ImportSkippedItem) -> Self {
        Self {
            item_id: value.item_id,
            source_path: value.source_path,
            reason: value.reason,
            existing_request_id: value.existing_request_id.map(|id| id.0),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ImportApplyResponse {
    pub collection_id: String,
    pub collection_name: String,
    pub created: Vec<ImportCreatedRequestDto>,
    pub skipped: Vec<ImportSkippedItemDto>,
    pub conflicts: Vec<ImportConflictDto>,
    pub mapping_report: ImportMappingReportDto,
    pub workspace: WorkspaceOpenResponse,
    pub first_request_id: Option<String>,
}

impl From<domain::ImportApplyResult> for ImportApplyResponse {
    fn from(value: domain::ImportApplyResult) -> Self {
        let first_request_id = value
            .created
            .first()
            .map(|created| created.request_id.0.clone());
        Self {
            collection_id: value.collection_id,
            collection_name: value.collection_name,
            created: value.created.into_iter().map(Into::into).collect(),
            skipped: value.skipped.into_iter().map(Into::into).collect(),
            conflicts: value.conflicts.into_iter().map(Into::into).collect(),
            mapping_report: value.report.into(),
            workspace: value.workspace.into(),
            first_request_id,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct RequestExportCurlParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub request_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub draft: Option<RequestDraft>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct RequestExportCurlResponse {
    pub curl: String,
    pub redacted_fields: Vec<String>,
    pub diagnostics: Vec<ImportDiagnosticDto>,
    pub auth_not_exported: bool,
}

impl From<domain::CurlExport> for RequestExportCurlResponse {
    fn from(value: domain::CurlExport) -> Self {
        Self {
            curl: value.curl,
            redacted_fields: value.redacted_fields,
            diagnostics: value.diagnostics.into_iter().map(Into::into).collect(),
            auth_not_exported: value.auth_not_exported,
        }
    }
}
