//! Endpoint inheritance resolution: Endpoint → parent Folder → ancestor folders → Collection →
//! global defaults. Field-level overrides; explicit `null` (`Override::Clear`) blocks outer layers.

use std::collections::BTreeSet;

use crate::domain::limits::DEFAULT_TIMEOUT_MS;
use crate::domain::*;

use super::endpoint_tree_endpoint_ids;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EndpointAuthSource {
    Endpoint,
    Folder,
    Collection,
    None,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EffectiveEndpointAuth {
    pub auth_id: Option<AuthId>,
    pub source: EndpointAuthSource,
}

impl EffectiveEndpointAuth {
    pub fn none() -> Self {
        Self {
            auth_id: None,
            source: EndpointAuthSource::None,
        }
    }
}

/// Fully resolved endpoint settings after walking the inheritance chain.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EffectiveEndpoint {
    pub auth: EffectiveEndpointAuth,
    pub variables: Vec<KeyValue>,
    pub scripts: ScriptsV2,
    pub execution: ExecutionV2,
    pub network_settings: NetworkSettings,
}

/// Inputs required for resolution. `folder_chain` is nearest parent first.
#[derive(Debug, Clone, Copy)]
pub struct EndpointInheritanceContext<'a> {
    pub folder_chain: &'a [&'a EndpointFolder],
    pub collection_auth: &'a AuthSetting,
    pub collection_variables: &'a [KeyValue],
    pub global_variables: &'a [KeyValue],
    pub workspace_network: &'a NetworkSettings,
}

pub fn resolve_endpoint_effective(
    endpoint: &Endpoint,
    context: &EndpointInheritanceContext<'_>,
) -> Result<EffectiveEndpoint, FieldIssue> {
    let auth = resolve_endpoint_auth(endpoint, context)?;
    let variables = resolve_endpoint_variables(endpoint, context);
    let scripts = resolve_endpoint_scripts(endpoint, context.folder_chain);
    let timeout_ms = resolve_endpoint_timeout(endpoint, context.folder_chain);
    let network_overrides = resolve_endpoint_network(endpoint, context.folder_chain);
    let normalized_network = network_overrides.normalized();
    let network_settings =
        apply_request_network(context.workspace_network, normalized_network.as_ref());
    Ok(EffectiveEndpoint {
        auth,
        variables,
        scripts,
        execution: ExecutionV2 {
            timeout_ms,
            network: normalized_network,
        },
        network_settings,
    })
}

fn resolve_endpoint_auth(
    endpoint: &Endpoint,
    context: &EndpointInheritanceContext<'_>,
) -> Result<EffectiveEndpointAuth, FieldIssue> {
    let (mode, reference) = match &endpoint.operation.auth {
        None => (Some(AuthMode::Inherit), None),
        Some(envelope) if envelope.mode.is_none() && envelope.reference.is_none() => {
            (Some(AuthMode::Inherit), None)
        }
        Some(envelope) => (envelope.mode, envelope.reference.clone()),
    };
    let folder_settings: Vec<AuthSetting> = context
        .folder_chain
        .iter()
        .map(|folder| AuthSetting {
            mode: folder.auth_mode,
            auth_ref: folder.auth_ref.clone(),
        })
        .collect();
    let resolved = resolve_effective_auth(
        mode,
        reference.as_deref(),
        &folder_settings,
        context.collection_auth,
    )?;
    let source = match resolved.source {
        AuthSource::Request => EndpointAuthSource::Endpoint,
        AuthSource::Folder => EndpointAuthSource::Folder,
        AuthSource::Collection => EndpointAuthSource::Collection,
        AuthSource::None => EndpointAuthSource::None,
    };
    Ok(EffectiveEndpointAuth {
        auth_id: resolved.auth_id,
        source,
    })
}

fn collect_variable_layer(
    rows: &[KeyValue],
    merged: &mut Vec<KeyValue>,
    shadowed: &mut BTreeSet<String>,
) {
    let mut layer_keys = BTreeSet::new();
    for row in rows {
        if shadowed.contains(&row.key) {
            continue;
        }
        layer_keys.insert(row.key.clone());
        merged.push(row.clone());
    }
    shadowed.extend(layer_keys);
}

fn resolve_endpoint_variables(
    endpoint: &Endpoint,
    context: &EndpointInheritanceContext<'_>,
) -> Vec<KeyValue> {
    let mut merged = Vec::new();
    let mut shadowed = BTreeSet::new();
    collect_variable_layer(&endpoint.operation.variables, &mut merged, &mut shadowed);
    let mut blocked = false;
    for folder in context.folder_chain {
        match &folder.variables {
            Override::Inherit => {}
            Override::Clear => {
                blocked = true;
                break;
            }
            Override::Set(rows) => collect_variable_layer(rows, &mut merged, &mut shadowed),
        }
    }
    if !blocked {
        collect_variable_layer(context.collection_variables, &mut merged, &mut shadowed);
        collect_variable_layer(context.global_variables, &mut merged, &mut shadowed);
    }
    merged
}

#[derive(Debug, Clone, Copy)]
enum ScriptSlot {
    PreRequest,
    PostResponse,
}

fn slot_override(slots: &ScriptSlots, slot: ScriptSlot) -> &Override<String> {
    match slot {
        ScriptSlot::PreRequest => &slots.pre_request,
        ScriptSlot::PostResponse => &slots.post_response,
    }
}

fn resolve_script_slot(
    endpoint_value: Option<&str>,
    folder_chain: &[&EndpointFolder],
    slot: ScriptSlot,
) -> Option<String> {
    if let Some(value) = endpoint_value {
        return Some(value.to_owned());
    }
    for folder in folder_chain {
        match &folder.scripts {
            Override::Inherit => {}
            Override::Clear => return None,
            Override::Set(slots) => match slot_override(slots, slot) {
                Override::Inherit => {}
                Override::Clear => return None,
                Override::Set(value) => return Some(value.clone()),
            },
        }
    }
    None
}

fn resolve_endpoint_scripts(endpoint: &Endpoint, folder_chain: &[&EndpointFolder]) -> ScriptsV2 {
    let scripts = &endpoint.operation.scripts;
    ScriptsV2 {
        pre_request: resolve_script_slot(
            scripts.pre_request.as_deref(),
            folder_chain,
            ScriptSlot::PreRequest,
        ),
        post_response: resolve_script_slot(
            scripts.post_response.as_deref(),
            folder_chain,
            ScriptSlot::PostResponse,
        ),
    }
}

/// `RequestContentV2.execution.timeout_ms` is concrete (default 30000). A value equal to the
/// shared default is treated as "not overridden" so endpoint defaults still inherit folder
/// `timeoutMs`; any other endpoint value wins over the folder chain.
fn resolve_endpoint_timeout(endpoint: &Endpoint, folder_chain: &[&EndpointFolder]) -> u64 {
    let own = endpoint.operation.execution.timeout_ms;
    if own != DEFAULT_TIMEOUT_MS {
        return own;
    }
    for folder in folder_chain {
        match folder.timeout_ms {
            Override::Inherit => {}
            Override::Clear => return DEFAULT_TIMEOUT_MS,
            Override::Set(value) => return value,
        }
    }
    DEFAULT_TIMEOUT_MS
}

fn merge_network_layer(merged: &mut RequestNetwork, layer: &RequestNetwork) {
    if merged.follow_redirects.is_none() {
        merged.follow_redirects = layer.follow_redirects;
    }
    if merged.max_redirects.is_none() {
        merged.max_redirects = layer.max_redirects;
    }
    if merged.preserve_method_on_redirect.is_none() {
        merged.preserve_method_on_redirect = layer.preserve_method_on_redirect;
    }
    if merged.preserve_authorization_on_cross_host.is_none() {
        merged.preserve_authorization_on_cross_host = layer.preserve_authorization_on_cross_host;
    }
    if merged.remove_referer_on_redirect.is_none() {
        merged.remove_referer_on_redirect = layer.remove_referer_on_redirect;
    }
    if merged.retry_max_attempts.is_none() {
        merged.retry_max_attempts = layer.retry_max_attempts;
    }
    if merged.retry_allow_non_idempotent.is_none() {
        merged.retry_allow_non_idempotent = layer.retry_allow_non_idempotent;
    }
    if merged.tls_insecure_skip_verify.is_none() {
        merged.tls_insecure_skip_verify = layer.tls_insecure_skip_verify;
    }
    if merged.cookie_jar_disabled.is_none() {
        merged.cookie_jar_disabled = layer.cookie_jar_disabled;
    }
    if merged.proxy_mode.is_none() {
        merged.proxy_mode = layer.proxy_mode;
    }
}

fn resolve_endpoint_network(
    endpoint: &Endpoint,
    folder_chain: &[&EndpointFolder],
) -> RequestNetwork {
    let mut merged = RequestNetwork::default();
    if let Some(network) = &endpoint.operation.execution.network {
        merge_network_layer(&mut merged, network);
    }
    for folder in folder_chain {
        match &folder.network {
            Override::Inherit => {}
            Override::Clear => break,
            Override::Set(layer) => merge_network_layer(&mut merged, layer),
        }
    }
    merged
}

/// Convenience: resolves an endpoint using the tree position and collection settings.
/// Returns `None` when the endpoint id is not present in the tree.
pub fn resolve_endpoint_in_tree(
    tree: &EndpointTreeV2,
    endpoint: &Endpoint,
    collection_auth: &AuthSetting,
    collection_variables: &[KeyValue],
    global_variables: &[KeyValue],
    workspace_network: &NetworkSettings,
) -> Option<Result<EffectiveEndpoint, FieldIssue>> {
    let endpoint_id = endpoint.id.0.as_str();
    if !endpoint_tree_endpoint_ids(tree)
        .iter()
        .any(|id| id == endpoint_id)
    {
        return None;
    }
    let folder_chain = endpoint_parent_folder_chain(tree, endpoint_id)?;
    let context = EndpointInheritanceContext {
        folder_chain: &folder_chain,
        collection_auth,
        collection_variables,
        global_variables,
        workspace_network,
    };
    Some(resolve_endpoint_effective(endpoint, &context))
}
