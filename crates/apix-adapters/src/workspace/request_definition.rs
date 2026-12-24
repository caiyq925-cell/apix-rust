//! RequestFile to domain RequestDefinition mapping.

use super::*;

pub(super) fn definition_from_file(
    request_id: String,
    revision: String,
    file: RequestFile,
) -> Result<RequestDefinition, AppError> {
    let network = network::request_network_from_file(file.network)?;
    Ok(RequestDefinition {
        id: RequestId(request_id),
        revision,
        name: file.name,
        method: normalize_method(&file.method),
        url: file.url,
        query: file.query.into_iter().map(Into::into).collect(),
        headers: file.headers.into_iter().map(Into::into).collect(),
        body_kind: file.body_kind.into(),
        body: file.body,
        form_fields: file.form_fields.into_iter().map(Into::into).collect(),
        path_params: file.path_params.into_iter().map(Into::into).collect(),
        multipart_fields: file.multipart_fields.into_iter().map(Into::into).collect(),
        body_file_name: file.body_file_name,
        graphql_variables: file.graphql_variables,
        graphql_operation_name: file.graphql_operation_name,
        variables: file.variables.into_iter().map(Into::into).collect(),
        hooks: RequestHooks {
            pre_request: file.pre_request_script,
            post_response: file.post_response_script,
        },
        timeout_ms: file.timeout_ms,
        auth_mode: file.auth_mode.map(Into::into),
        auth_ref: file.auth_ref,
        network,
        import_source: match file.import_source {
            Some(source) => Some(source.into_domain()?),
            None => None,
        },
    })
}
