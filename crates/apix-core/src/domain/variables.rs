//! Five-layer variable lookup, single-pass interpolation and request scope resolution.

use super::*;

/// First enabled row with the matching key wins; disabled rows are ignored. Duplicate keys are
/// preserved in storage but resolution is deterministic.
pub fn lookup_variable<'a>(variables: &'a [KeyValue], name: &str) -> Option<&'a str> {
    variables
        .iter()
        .find(|row| row.enabled && row.key == name)
        .map(|row| row.value.as_str())
}

enum LookupFailure {
    Text(VariableTextError),
    Keychain(AppError),
}

/// Single-pass variable interpolation shared by plain and secret resolution:
/// - `{{name}}` is replaced once (values are never re-scanned);
/// - `{{$guid}}`/`{{$timestamp}}`/`{{$isoTimestamp}}`/`{{$randomInt}}`/`{{$randomAlphaNumeric}}`
///   are the only reserved dynamic tokens; unknown `{{$foo}}` fails as unresolved;
/// - `\{{` and `\}}` emit literal `{{` and `}}`; an unclosed `{{` is an error;
/// - empty or invalid names are errors; unmatched `}}` stays literal text.
fn interpolate_with<F>(text: &str, mut lookup: F) -> Result<String, LookupFailure>
where
    F: FnMut(&str) -> Result<String, LookupFailure>,
{
    let bytes = text.as_bytes();
    let mut output = String::with_capacity(text.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'\\' && bytes[index + 1..].starts_with(b"{{") {
            output.push_str("{{");
            index += 3;
        } else if bytes[index] == b'\\' && bytes[index + 1..].starts_with(b"}}") {
            output.push_str("}}");
            index += 3;
        } else if bytes[index..].starts_with(b"{{") {
            let name_start = index + 2;
            let Some(relative_end) = text[name_start..].find("}}") else {
                return Err(LookupFailure::Text(VariableTextError::Unclosed));
            };
            let name_end = name_start + relative_end;
            let name = &text[name_start..name_end];
            if name.is_empty() {
                return Err(LookupFailure::Text(VariableTextError::EmptyName));
            }
            let valid = match name.strip_prefix('$') {
                Some(rest) => !rest.is_empty() && is_valid_variable_name(rest),
                None => is_valid_variable_name(name),
            };
            if !valid {
                return Err(LookupFailure::Text(VariableTextError::InvalidName));
            }
            match lookup(name) {
                Ok(value) => output.push_str(&value),
                Err(error) => return Err(error),
            }
            index = name_end + 2;
        } else {
            let ch = text[index..]
                .chars()
                .next()
                .expect("index is always on a UTF-8 boundary");
            output.push(ch);
            index += ch.len_utf8();
        }
    }
    Ok(output)
}

fn dynamic_value(
    token: &str,
    provider: &dyn DynamicValueProvider,
    cache: &mut BTreeMap<String, String>,
) -> Result<String, VariableTextError> {
    if let Some(value) = cache.get(token) {
        return Ok(value.clone());
    }
    let value = match token {
        "$guid" => provider.guid(),
        "$timestamp" => provider.timestamp_seconds(),
        "$isoTimestamp" => provider.iso_timestamp(),
        "$randomInt" => provider.random_int().min(1000).to_string(),
        "$randomAlphaNumeric" => provider
            .random_alpha_numeric()
            .to_string()
            .chars()
            .find(|ch| ch.is_ascii_alphanumeric())
            .unwrap_or('A')
            .to_string(),
        _ => return Err(VariableTextError::Undefined(token.to_owned())),
    };
    cache.insert(token.to_owned(), value.clone());
    Ok(value)
}

/// Single-pass plaintext variable interpolation (V0.1-002 behavior plus deterministic dynamic
/// tokens).
pub fn interpolate_variables(
    text: &str,
    variables: &[KeyValue],
) -> Result<String, VariableTextError> {
    let mut dynamic_cache = BTreeMap::new();
    let provider = DeterministicDynamicValues;
    interpolate_with(text, |name| {
        if name.starts_with('$') {
            return dynamic_value(name, &provider, &mut dynamic_cache).map_err(LookupFailure::Text);
        }
        match lookup_variable(variables, name) {
            Some(value) => Ok(value.to_owned()),
            None => Err(LookupFailure::Text(VariableTextError::Undefined(
                name.to_owned(),
            ))),
        }
    })
    .map_err(|failure| match failure {
        LookupFailure::Text(error) => error,
        LookupFailure::Keychain(_) => {
            unreachable!("plain variable lookup never touches the keychain")
        }
    })
}

/// Five-layer variable scopes frozen for V0.1-008:
/// Temporary > current Environment > Request (draft.variables) > Collection > Global.
/// Request variables are read directly from the draft so save validation, Example save and
/// execution share one assembly path.
#[derive(Debug, Clone, Copy, Default)]
pub struct VariableScopes<'a> {
    pub temporary: &'a [KeyValue],
    pub environment: &'a [EnvironmentVariable],
    pub collection: &'a [KeyValue],
    pub global: &'a [KeyValue],
}

struct VariableLookup<'a> {
    request: &'a [KeyValue],
    scopes: VariableScopes<'a>,
    keychain: &'a dyn KeychainPort,
    dynamic: &'a dyn DynamicValueProvider,
    secret_cache: BTreeMap<String, String>,
    dynamic_cache: BTreeMap<String, String>,
    secret_values: Vec<String>,
}

impl VariableLookup<'_> {
    fn remember_sensitive(&mut self, value: &str) {
        if !value.is_empty() && !self.secret_values.iter().any(|item| item == value) {
            self.secret_values.push(value.to_owned());
        }
    }

    fn lookup(&mut self, name: &str) -> Result<String, LookupFailure> {
        if name.starts_with('$') {
            return dynamic_value(name, self.dynamic, &mut self.dynamic_cache)
                .map_err(LookupFailure::Text);
        }
        if let Some(row) = self
            .scopes
            .temporary
            .iter()
            .find(|row| row.enabled && row.key == name)
        {
            // Temporary values only participate in this resolution call. Treat them as
            // sensitive so persisted history/debug digests never echo them.
            let value = row.value.clone();
            self.remember_sensitive(&value);
            return Ok(value);
        }
        if let Some(variable) = self
            .scopes
            .environment
            .iter()
            .find(|row| row.enabled && row.key == name)
        {
            return match variable.value_kind {
                EnvironmentVariableKind::Plain => Ok(variable.value.clone().unwrap_or_default()),
                EnvironmentVariableKind::Secret => {
                    if let Some(value) = self.secret_cache.get(name) {
                        return Ok(value.clone());
                    }
                    let Some(secret_ref) = variable.secret_ref.as_ref() else {
                        return Err(LookupFailure::Keychain(AppError::secret_not_found()));
                    };
                    let value = self
                        .keychain
                        .get_secret(secret_ref.account())
                        .map_err(|error| LookupFailure::Keychain(keychain_error_to_app(error)))?;
                    self.secret_cache.insert(name.to_owned(), value.clone());
                    self.remember_sensitive(&value);
                    Ok(value)
                }
            };
        }
        for scope in [self.request, self.scopes.collection, self.scopes.global] {
            if let Some(row) = scope.iter().find(|row| row.enabled && row.key == name) {
                return Ok(row.value.clone());
            }
        }
        Err(LookupFailure::Text(VariableTextError::Undefined(
            name.to_owned(),
        )))
    }
}

fn resolve_field_text_lookup(
    field: &str,
    text: &str,
    lookup: &mut VariableLookup<'_>,
    issues: &mut Vec<FieldIssue>,
) -> Result<String, AppError> {
    match interpolate_with(text, |name| lookup.lookup(name)) {
        Ok(resolved) => Ok(resolved),
        Err(LookupFailure::Text(error)) => {
            issues.push(FieldIssue::new(field, error.field_message()));
            Ok(String::new())
        }
        Err(LookupFailure::Keychain(error)) => Err(error),
    }
}

fn resolve_key_values_lookup(
    prefix: &str,
    rows: &[KeyValue],
    lookup: &mut VariableLookup<'_>,
    issues: &mut Vec<FieldIssue>,
) -> Result<Vec<KeyValue>, AppError> {
    let mut resolved = Vec::with_capacity(rows.len());
    for (index, row) in rows.iter().enumerate() {
        let key =
            resolve_field_text_lookup(&format!("{prefix}[{index}].key"), &row.key, lookup, issues)?;
        let value = resolve_field_text_lookup(
            &format!("{prefix}[{index}].value"),
            &row.value,
            lookup,
            issues,
        )?;
        resolved.push(KeyValue {
            key,
            value,
            enabled: row.enabled,
        });
    }
    Ok(resolved)
}

/// Result of resolving a request draft: the interpolated draft plus every distinct plaintext
/// secret value read from the keychain during this resolution (in memory only, for redaction).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedRequestDraft {
    pub draft: RequestDraft,
    pub secret_values: Vec<String>,
}

/// Resolves all request fields that participate in execution, in one non-recursive pass, using
/// the frozen five-layer precedence (Temporary > Environment > Request > Collection > Global).
/// Within one scope the first enabled matching row wins; higher scopes shadow lower ones.
/// Environment secrets are read from the keychain only when they win and are actually referenced.
/// Any unresolved reference returns `VARIABLE_UNRESOLVED` with field paths and variable names
/// only; errors never carry values, URLs or query strings.
pub fn resolve_request_draft_variables_with_scopes(
    draft: &RequestDraft,
    scopes: VariableScopes<'_>,
    keychain: &dyn KeychainPort,
    dynamic: &dyn DynamicValueProvider,
) -> Result<ResolvedRequestDraft, AppError> {
    let mut issues = Vec::new();
    let mut lookup = VariableLookup {
        request: &draft.variables,
        scopes,
        keychain,
        dynamic,
        secret_cache: BTreeMap::new(),
        dynamic_cache: BTreeMap::new(),
        secret_values: Vec::new(),
    };
    let url = resolve_field_text_lookup("url", &draft.url, &mut lookup, &mut issues)?;
    let query = resolve_key_values_lookup("query", &draft.query, &mut lookup, &mut issues)?;
    let headers = resolve_key_values_lookup("headers", &draft.headers, &mut lookup, &mut issues)?;
    let path_params =
        resolve_key_values_lookup("pathParams", &draft.path_params, &mut lookup, &mut issues)?;
    let body = match draft.body_kind {
        BodyKind::Json | BodyKind::Raw | BodyKind::Xml | BodyKind::Graphql => {
            resolve_field_text_lookup("body", &draft.body, &mut lookup, &mut issues)?
        }
        BodyKind::None | BodyKind::FormUrlEncoded | BodyKind::Binary | BodyKind::FormData => {
            draft.body.clone()
        }
    };
    let form_fields = match draft.body_kind {
        BodyKind::FormUrlEncoded => {
            resolve_key_values_lookup("formFields", &draft.form_fields, &mut lookup, &mut issues)?
        }
        _ => draft.form_fields.clone(),
    };
    let mut multipart_fields = draft.multipart_fields.clone();
    if draft.body_kind == BodyKind::FormData {
        for (index, field) in multipart_fields.iter_mut().enumerate() {
            if field.enabled && field.kind == MultipartFieldKind::Text {
                field.value = resolve_field_text_lookup(
                    &format!("multipartFields[{index}].value"),
                    &field.value,
                    &mut lookup,
                    &mut issues,
                )?;
            }
        }
    }
    let graphql_variables = if draft.body_kind == BodyKind::Graphql {
        resolve_field_text_lookup(
            "graphqlVariables",
            &draft.graphql_variables,
            &mut lookup,
            &mut issues,
        )?
    } else {
        draft.graphql_variables.clone()
    };
    let graphql_operation_name = if draft.body_kind == BodyKind::Graphql {
        match draft.graphql_operation_name.as_deref() {
            Some(value) => Some(resolve_field_text_lookup(
                "graphqlOperationName",
                value,
                &mut lookup,
                &mut issues,
            )?),
            None => None,
        }
    } else {
        draft.graphql_operation_name.clone()
    };
    if !issues.is_empty() {
        return Err(AppError::variable_unresolved(issues));
    }
    Ok(ResolvedRequestDraft {
        draft: RequestDraft {
            id: draft.id.clone(),
            name: draft.name.clone(),
            method: draft.method.clone(),
            url,
            query,
            headers,
            body_kind: draft.body_kind,
            body,
            form_fields,
            path_params,
            multipart_fields,
            body_file_name: draft.body_file_name.clone(),
            graphql_variables,
            graphql_operation_name,
            variables: draft.variables.clone(),
            hooks: draft.hooks.clone(),
            timeout_ms: draft.timeout_ms,
            base_revision: draft.base_revision.clone(),
            auth_mode: draft.auth_mode,
            auth_ref: draft.auth_ref.clone(),
            network: draft.network.clone(),
        },
        secret_values: lookup.secret_values,
    })
}

/// Compatibility wrapper for V0.1-002..007 callers: environment scope only plus draft-local
/// Request variables, with deterministic dynamic values.
pub fn resolve_request_draft_variables(
    draft: &RequestDraft,
    variables: &[EnvironmentVariable],
    keychain: &dyn KeychainPort,
) -> Result<ResolvedRequestDraft, AppError> {
    resolve_request_draft_variables_with_scopes(
        draft,
        VariableScopes {
            environment: variables,
            ..VariableScopes::default()
        },
        keychain,
        &DeterministicDynamicValues,
    )
}
