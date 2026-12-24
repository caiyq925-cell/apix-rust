//! Request/folder/collection authentication mode validation and effective inheritance.

use super::*;

/// Validates and normalizes request auth fields. Returns the normalized authRef.
/// Legacy requests (no authMode) keep: non-empty authRef => config, otherwise no auth.
pub fn validate_request_auth_fields(
    auth_mode: Option<AuthMode>,
    auth_ref: &Option<String>,
    field_prefix: &str,
) -> Result<Option<String>, FieldIssue> {
    let normalized = normalize_auth_ref(auth_ref.clone()).map_err(|mut issue| {
        issue.field = format!("{field_prefix}{}", issue.field);
        issue
    })?;
    let field = format!("{field_prefix}authRef");
    match auth_mode {
        Some(AuthMode::Config) => match normalized {
            Some(id) => Ok(Some(id.as_str().to_owned())),
            None => Err(FieldIssue::new(
                field,
                "authRef is required when authMode is config",
            )),
        },
        Some(AuthMode::None) | Some(AuthMode::Inherit) => match normalized {
            None => Ok(None),
            Some(_) => Err(FieldIssue::new(
                field,
                "authRef must be empty unless authMode is config",
            )),
        },
        None => Ok(normalized.map(|id| id.as_str().to_owned())),
    }
}

/// Validates a folder auth setting (inherit/none/config) and normalizes its authRef.
pub fn validate_folder_auth_fields(
    mode: AuthMode,
    auth_ref: &Option<String>,
    field_prefix: &str,
) -> Result<Option<String>, FieldIssue> {
    let normalized = normalize_auth_ref(auth_ref.clone()).map_err(|mut issue| {
        issue.field = format!("{field_prefix}{}", issue.field);
        issue
    })?;
    let field = format!("{field_prefix}authRef");
    match mode {
        AuthMode::Config => match normalized {
            Some(id) => Ok(Some(id.as_str().to_owned())),
            None => Err(FieldIssue::new(
                field,
                "authRef is required when authMode is config",
            )),
        },
        AuthMode::None | AuthMode::Inherit => match normalized {
            None => Ok(None),
            Some(_) => Err(FieldIssue::new(
                field,
                "authRef must be empty unless authMode is config",
            )),
        },
    }
}

/// Validates a collection root auth setting (none/config; inherit is rejected).
pub fn validate_collection_auth_fields(
    mode: AuthMode,
    auth_ref: &Option<String>,
) -> Result<Option<String>, FieldIssue> {
    if mode == AuthMode::Inherit {
        return Err(FieldIssue::new(
            "authMode",
            "authMode inherit is not allowed on a collection",
        ));
    }
    validate_folder_auth_fields(mode, auth_ref, "")
}

/// Tree authentication update request for a collection root or one folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TreeAuthUpdate {
    pub collection_id: String,
    pub node_kind: String,
    pub node_id: Option<String>,
    pub auth_mode: AuthMode,
    pub auth_ref: Option<String>,
    pub base_revision: Option<String>,
}

/// Returns the auth setting of a folder or request node.
pub fn folder_auth_chain_for_request(
    nodes: &[CollectionNode],
    request_id: &str,
) -> Option<Vec<AuthSetting>> {
    fn visit(nodes: &[CollectionNode], request_id: &str, trail: &mut Vec<AuthSetting>) -> bool {
        for node in nodes {
            match node {
                CollectionNode::Request { request_id: id } => {
                    if id == request_id {
                        return true;
                    }
                }
                CollectionNode::Folder {
                    auth_mode,
                    auth_ref,
                    children,
                    ..
                } => {
                    trail.push(AuthSetting {
                        mode: *auth_mode,
                        auth_ref: auth_ref.clone(),
                    });
                    if visit(children, request_id, trail) {
                        return true;
                    }
                    trail.pop();
                }
            }
        }
        false
    }
    let mut trail = Vec::new();
    if visit(nodes, request_id, &mut trail) {
        trail.reverse();
        Some(trail)
    } else {
        None
    }
}

/// Folder chain (nearest-first) for a target folder id; includes the target folder itself.
pub fn folder_auth_chain_for_folder(
    nodes: &[CollectionNode],
    folder_id: &str,
) -> Option<Vec<AuthSetting>> {
    fn visit(nodes: &[CollectionNode], folder_id: &str, trail: &mut Vec<AuthSetting>) -> bool {
        for node in nodes {
            if let CollectionNode::Folder {
                id,
                auth_mode,
                auth_ref,
                children,
                ..
            } = node
            {
                trail.push(AuthSetting {
                    mode: *auth_mode,
                    auth_ref: auth_ref.clone(),
                });
                if id == folder_id || visit(children, folder_id, trail) {
                    return true;
                }
                trail.pop();
            }
        }
        false
    }
    let mut trail = Vec::new();
    if visit(nodes, folder_id, &mut trail) {
        trail.reverse();
        Some(trail)
    } else {
        None
    }
}

/// Resolves the effective authentication for a request using the frozen inheritance order:
/// request config -> request none -> request inherit walks parent folders nearest-first ->
/// collection root -> none. Legacy requests without authMode never inherit.
pub fn resolve_effective_auth(
    request_mode: Option<AuthMode>,
    request_ref: Option<&str>,
    folder_chain: &[AuthSetting],
    collection: &AuthSetting,
) -> Result<EffectiveAuth, FieldIssue> {
    let request_ref = request_ref.filter(|value| !value.is_empty());
    let resolved_mode = match request_mode {
        Some(mode) => mode,
        None => {
            if request_ref.is_some() {
                AuthMode::Config
            } else {
                AuthMode::None
            }
        }
    };
    let config_id = |raw: Option<&str>, field: &str| -> Result<AuthId, FieldIssue> {
        let Some(raw) = raw.filter(|value| !value.is_empty()) else {
            return Err(FieldIssue::new(
                field,
                "authRef is required when authMode is config",
            ));
        };
        if is_safe_auth_id(raw) {
            Ok(AuthId(raw.to_owned()))
        } else {
            Err(FieldIssue::new(
                field,
                "authRef must be a valid auth- identifier or empty",
            ))
        }
    };
    match resolved_mode {
        AuthMode::Config => Ok(EffectiveAuth {
            auth_id: Some(config_id(request_ref, "authRef")?),
            source: AuthSource::Request,
        }),
        AuthMode::None => {
            if request_ref.is_some() {
                return Err(FieldIssue::new(
                    "authRef",
                    "authRef must be empty unless authMode is config",
                ));
            }
            Ok(EffectiveAuth::none())
        }
        AuthMode::Inherit => {
            if request_ref.is_some() {
                return Err(FieldIssue::new(
                    "authRef",
                    "authRef must be empty unless authMode is config",
                ));
            }
            for setting in folder_chain {
                match setting.mode {
                    AuthMode::Inherit => continue,
                    AuthMode::None => {
                        if setting
                            .auth_ref
                            .as_deref()
                            .is_some_and(|value| !value.is_empty())
                        {
                            return Err(FieldIssue::new(
                                "authRef",
                                "authRef must be empty unless authMode is config",
                            ));
                        }
                        return Ok(EffectiveAuth::none());
                    }
                    AuthMode::Config => {
                        return Ok(EffectiveAuth {
                            auth_id: Some(config_id(setting.auth_ref.as_deref(), "authRef")?),
                            source: AuthSource::Folder,
                        });
                    }
                }
            }
            match collection.mode {
                AuthMode::Config => Ok(EffectiveAuth {
                    auth_id: Some(config_id(collection.auth_ref.as_deref(), "authRef")?),
                    source: AuthSource::Collection,
                }),
                AuthMode::None | AuthMode::Inherit => {
                    if collection
                        .auth_ref
                        .as_deref()
                        .is_some_and(|value| !value.is_empty())
                    {
                        return Err(FieldIssue::new(
                            "authRef",
                            "authRef must be empty unless authMode is config",
                        ));
                    }
                    Ok(EffectiveAuth::none())
                }
            }
        }
    }
}
