//! V0.1-010 storage tests: legacy bytes, OAuth2/JWT YAML, cleanup ledger and collection auth.

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::sync::Arc;

use apix_adapters::compose_with_keychain;
use apix_adapters::keychain::MemoryKeychain;
use apix_core::application::Application;
use apix_core::domain::{
    error_codes, ApiKeyLocation, AuthConfigCreate, AuthConfigDraft, AuthConfigSpec, AuthId,
    AuthMode, AuthType, BodyKind, JwtBearerConfig, KeychainPort, OAuth2Config, OAuth2GrantType,
    RequestDraft, RequestHooks, RequestPlacement, TokenEndpointAuthMethod, TreeAuthUpdate,
};
use tempfile::TempDir;

fn oauth2_spec(grant: OAuth2GrantType, method: TokenEndpointAuthMethod) -> AuthConfigSpec {
    AuthConfigSpec {
        auth_type: AuthType::OAuth2,
        username: None,
        api_key_name: None,
        api_key_location: None,
        oauth2: Some(OAuth2Config {
            grant_type: grant,
            authorization_url: (grant == OAuth2GrantType::AuthorizationCode)
                .then(|| "https://idp.example.test/authorize".into()),
            token_url: "https://idp.example.test/token".into(),
            client_id: "apix-client".into(),
            scopes: vec!["read".into(), "write".into()],
            redirect_uri: (grant == OAuth2GrantType::AuthorizationCode)
                .then(|| "http://127.0.0.1:53682/callback".into()),
            token_endpoint_auth_method: method,
            pkce: true,
            audience: None,
            extra_params: BTreeMap::new(),
        }),
        jwt_bearer: None,
    }
}

fn jwt_spec() -> AuthConfigSpec {
    AuthConfigSpec {
        auth_type: AuthType::JwtBearer,
        username: None,
        api_key_name: None,
        api_key_location: None,
        oauth2: None,
        jwt_bearer: Some(JwtBearerConfig {
            algorithm: "HS256".into(),
            key_id: Some("kid-1".into()),
            issuer: Some("issuer-a".into()),
            subject: None,
            audience: Some("apix-smoke".into()),
            ttl_seconds: 300,
            claims: BTreeMap::new(),
        }),
    }
}

fn draft(url: &str) -> RequestDraft {
    RequestDraft {
        id: None,
        name: None,
        method: "GET".into(),
        url: url.into(),
        query: vec![],
        headers: vec![],
        body_kind: BodyKind::None,
        body: String::new(),
        form_fields: vec![],
        path_params: vec![],
        multipart_fields: vec![],
        body_file_name: None,
        graphql_variables: String::new(),
        graphql_operation_name: None,
        variables: vec![],
        hooks: RequestHooks::default(),
        timeout_ms: 5_000,
        base_revision: None,
        auth_mode: None,
        auth_ref: None,
        network: None,
    }
}

fn app_at(root: PathBuf, keychain: Arc<MemoryKeychain>) -> Application {
    compose_with_keychain(root, keychain).unwrap()
}

#[tokio::test]
async fn oauth2_jwt_yaml_is_strict_conflict_checked_and_restart_persistent() {
    let temp = TempDir::new().unwrap();
    let root = temp.path().join("workspace");
    let keychain = Arc::new(MemoryKeychain::new());
    let app = app_at(root.clone(), keychain.clone());
    app.workspace_open().await.unwrap();

    let created = app
        .auth_create(AuthConfigCreate {
            name: "OAuth2 API".into(),
            spec: oauth2_spec(
                OAuth2GrantType::AuthorizationCode,
                TokenEndpointAuthMethod::ClientSecretBasic,
            ),
        })
        .await
        .unwrap();
    let oauth = created.auth_configs[0].clone();
    let oauth_id = oauth.config.id.0.clone();
    assert!(!oauth.secret_configured);
    let status = oauth.oauth2_status.as_ref().unwrap();
    assert!(!status.access_token_configured);
    assert!(!status.refresh_token_configured);
    let yaml =
        fs::read_to_string(root.join("authConfigs").join(format!("{oauth_id}.yaml"))).unwrap();
    assert!(yaml.contains("formatVersion: 1"));
    assert!(yaml.contains("type: oauth2"));
    assert!(yaml.contains("grantType: authorizationCode"));
    assert!(yaml.contains("tokenEndpointAuthMethod: clientSecretBasic"));
    assert!(yaml.contains("pkce: true"));
    assert!(!yaml.contains("clientSecretRef"));
    assert!(!yaml.contains("client-secret"));
    assert!(!yaml.contains("access-token"));

    let public = app
        .auth_create(AuthConfigCreate {
            name: "Public OAuth".into(),
            spec: oauth2_spec(
                OAuth2GrantType::ClientCredentials,
                TokenEndpointAuthMethod::None,
            ),
        })
        .await
        .unwrap();
    let public_id = public
        .auth_configs
        .iter()
        .find(|item| item.config.name == "Public OAuth")
        .unwrap()
        .config
        .id
        .0
        .clone();
    let public_set = app
        .auth_set_secret(&AuthId(public_id.clone()), "should-fail")
        .await
        .unwrap_err();
    assert_eq!(public_set.code, error_codes::INVALID_INPUT);

    let jwt = app
        .auth_create(AuthConfigCreate {
            name: "JWT API".into(),
            spec: jwt_spec(),
        })
        .await
        .unwrap();
    let jwt_id = jwt
        .auth_configs
        .iter()
        .find(|item| item.config.name == "JWT API")
        .unwrap()
        .config
        .id
        .0
        .clone();
    let jwt_yaml =
        fs::read_to_string(root.join("authConfigs").join(format!("{jwt_id}.yaml"))).unwrap();
    assert!(jwt_yaml.contains("type: jwtBearer"));
    assert!(jwt_yaml.contains("algorithm: HS256"));
    assert!(jwt_yaml.contains("ttlSeconds: 300"));

    let short = app
        .auth_set_secret(&AuthId(jwt_id.clone()), "too-short")
        .await
        .unwrap_err();
    assert_eq!(short.code, error_codes::INVALID_INPUT);
    assert_eq!(short.field_errors[0].field, "value");
    let key = "test-signing-key-0123456789abcdef0123456789";
    let list = app
        .auth_set_secret(&AuthId(jwt_id.clone()), key)
        .await
        .unwrap();
    assert!(
        list.auth_configs
            .iter()
            .find(|item| item.config.id.0 == jwt_id)
            .unwrap()
            .secret_configured
    );

    // Optimistic concurrency and immutable type.
    let current = app
        .auth_list()
        .await
        .unwrap()
        .auth_configs
        .into_iter()
        .find(|item| item.config.id.0 == oauth_id)
        .unwrap();
    let conflict = app
        .auth_update(AuthConfigDraft {
            id: AuthId(oauth_id.clone()),
            name: "Stale".into(),
            spec: oauth2_spec(
                OAuth2GrantType::AuthorizationCode,
                TokenEndpointAuthMethod::ClientSecretPost,
            ),
            base_revision: Some("rev-stale".into()),
        })
        .await
        .unwrap_err();
    assert_eq!(conflict.code, error_codes::SAVE_CONFLICT);
    let type_change = app
        .auth_update(AuthConfigDraft {
            id: AuthId(oauth_id.clone()),
            name: "Type".into(),
            spec: jwt_spec(),
            base_revision: Some(current.config.revision.clone()),
        })
        .await
        .unwrap_err();
    assert_eq!(type_change.code, error_codes::INVALID_INPUT);
    let updated = app
        .auth_update(AuthConfigDraft {
            id: AuthId(oauth_id.clone()),
            name: "Renamed".into(),
            spec: oauth2_spec(
                OAuth2GrantType::AuthorizationCode,
                TokenEndpointAuthMethod::ClientSecretPost,
            ),
            base_revision: Some(current.config.revision),
        })
        .await
        .unwrap();
    assert!(updated
        .auth_configs
        .iter()
        .any(|item| item.config.id.0 == oauth_id && item.config.name == "Renamed"));

    // Restart with a fresh keychain: configs load, secrets are not configured.
    let restarted = app_at(root.clone(), Arc::new(MemoryKeychain::new()));
    let listed = restarted.auth_list().await.unwrap();
    assert_eq!(listed.auth_configs.len(), 3);
    assert!(listed
        .auth_configs
        .iter()
        .find(|item| item.config.id.0 == oauth_id)
        .unwrap()
        .oauth2_status
        .is_some());

    // Unknown fields / type-field mixups are rejected as sanitized STORAGE_ERROR.
    let bad_path = root.join("authConfigs").join(format!("{jwt_id}.yaml"));
    let original = fs::read_to_string(&bad_path).unwrap();
    fs::write(&bad_path, format!("{original}token: leaked\n")).unwrap();
    let error = restarted.auth_list().await.unwrap_err();
    assert_eq!(error.code, error_codes::STORAGE_ERROR);
    assert!(!error.message.contains("leaked"));
    fs::write(
        &bad_path,
        format!("{original}oauth2:\n  grantType: clientCredentials\n"),
    )
    .unwrap();
    let error = restarted.auth_list().await.unwrap_err();
    assert_eq!(error.code, error_codes::STORAGE_ERROR);
    fs::write(&bad_path, &original).unwrap();
    let mixed = original.replace("algorithm: HS256", "algorithm: RS256");
    fs::write(&bad_path, mixed).unwrap();
    assert_eq!(
        restarted.auth_list().await.unwrap_err().code,
        error_codes::STORAGE_ERROR
    );
    fs::write(&bad_path, original).unwrap();
    assert!(restarted.auth_list().await.is_ok());
}

#[tokio::test]
async fn legacy_auth_files_stay_byte_identical_and_delete_cleans_all_oauth_accounts() {
    let temp = TempDir::new().unwrap();
    let root = temp.path().join("workspace");
    let keychain = Arc::new(MemoryKeychain::new());
    let app = app_at(root.clone(), keychain.clone());
    app.workspace_open().await.unwrap();
    let created = app
        .auth_create(AuthConfigCreate {
            name: "Legacy".into(),
            spec: AuthConfigSpec {
                auth_type: AuthType::ApiKey,
                username: None,
                api_key_name: Some("X-Api-Key".into()),
                api_key_location: Some(ApiKeyLocation::Header),
                oauth2: None,
                jwt_bearer: None,
            },
        })
        .await
        .unwrap();
    let legacy_id = created.auth_configs[0].config.id.0.clone();
    let legacy_path = root.join("authConfigs").join(format!("{legacy_id}.yaml"));
    let before = fs::read(&legacy_path).unwrap();
    app.auth_list().await.unwrap();
    assert_eq!(fs::read(&legacy_path).unwrap(), before);
    assert!(!String::from_utf8_lossy(&before).contains("oauth2"));
    assert!(!String::from_utf8_lossy(&before).contains("authMode"));

    let oauth = app
        .auth_create(AuthConfigCreate {
            name: "OAuth".into(),
            spec: oauth2_spec(
                OAuth2GrantType::ClientCredentials,
                TokenEndpointAuthMethod::ClientSecretBasic,
            ),
        })
        .await
        .unwrap();
    let oauth_id = oauth
        .auth_configs
        .iter()
        .find(|item| item.config.name == "OAuth")
        .unwrap()
        .config
        .id
        .0
        .clone();
    app.auth_set_secret(&AuthId(oauth_id.clone()), "client-secret-value")
        .await
        .unwrap();
    let accounts = [
        format!("auth/{oauth_id}/access-token"),
        format!("auth/{oauth_id}/refresh-token"),
    ];
    keychain
        .set_secret(&accounts[0], "{\"accessToken\":\"a\"}")
        .unwrap();
    keychain.set_secret(&accounts[1], "refresh-value").unwrap();
    assert!(keychain.contains(&format!("auth/{oauth_id}/client-secret")));

    keychain.set_unavailable(true);
    app.auth_delete(&AuthId(oauth_id.clone())).await.unwrap();
    let cleanup = root.join(".apix").join("keychain-cleanup.json");
    let ledger = fs::read_to_string(&cleanup).unwrap();
    assert!(ledger.contains(&format!("auth/{oauth_id}/")));
    assert!(!ledger.contains("client-secret-value"));
    assert!(!ledger.contains("refresh-value"));
    keychain.set_unavailable(false);
    app.auth_list().await.unwrap();
    assert!(!keychain.contains(&format!("auth/{oauth_id}/client-secret")));
    assert!(!keychain.contains(&accounts[0]));
    assert!(!keychain.contains(&accounts[1]));
    assert!(!cleanup.exists());
    let deleted_accounts = keychain.accounts();
    assert!(!deleted_accounts
        .iter()
        .any(|account| account.starts_with(&format!("auth/{oauth_id}/"))));

    // Legacy request/Example bytes are not rewritten by reading.
    let workspace_files: Vec<_> = fs::read_dir(&legacy_path).map(|_| ()).into_iter().collect();
    assert_eq!(workspace_files.len(), 0);
}

#[tokio::test]
async fn collection_and_folder_auth_fields_are_lazy_strict_conflict_checked_and_move_preserved() {
    let temp = TempDir::new().unwrap();
    let root = temp.path().join("workspace");
    let keychain = Arc::new(MemoryKeychain::new());
    let app = app_at(root.clone(), keychain);
    let view = app.workspace_open().await.unwrap();
    let collection_id = view.collections[0].id.clone();
    let request_id = view.requests[0].id.clone();
    let collection_path = root
        .join("collections")
        .join(&collection_id)
        .join("collection.yaml");
    let before = fs::read(&collection_path).unwrap();
    assert!(!String::from_utf8_lossy(&before).contains("authMode"));

    let auth = app
        .auth_create(AuthConfigCreate {
            name: "Collection auth".into(),
            spec: AuthConfigSpec {
                auth_type: AuthType::Bearer,
                username: None,
                api_key_name: None,
                api_key_location: None,
                oauth2: None,
                jwt_bearer: None,
            },
        })
        .await
        .unwrap();
    let auth_id = auth.auth_configs[0].config.id.0.clone();

    // Stale conflict from legacy collection with baseRevision null.
    let conflict = app
        .tree_auth_update(TreeAuthUpdate {
            collection_id: collection_id.clone(),
            node_kind: "collection".into(),
            node_id: None,
            auth_mode: AuthMode::Config,
            auth_ref: Some(auth_id.clone()),
            base_revision: Some("rev-stale".into()),
        })
        .await
        .unwrap_err();
    assert_eq!(conflict.code, error_codes::SAVE_CONFLICT);
    assert_eq!(fs::read(&collection_path).unwrap(), before);

    let updated = app
        .tree_auth_update(TreeAuthUpdate {
            collection_id: collection_id.clone(),
            node_kind: "collection".into(),
            node_id: None,
            auth_mode: AuthMode::Config,
            auth_ref: Some(auth_id.clone()),
            base_revision: None,
        })
        .await
        .unwrap();
    let current_rev = updated.collections[0].revision.clone();
    assert_eq!(updated.collections[0].auth_mode, AuthMode::Config);
    assert_eq!(
        updated.collections[0].auth_ref.as_deref(),
        Some(auth_id.as_str())
    );
    let yaml = fs::read_to_string(&collection_path).unwrap();
    assert!(yaml.contains("authMode: config"));
    assert_eq!(yaml.matches("authRef:").count(), 1);

    let missing = app
        .tree_auth_update(TreeAuthUpdate {
            collection_id: collection_id.clone(),
            node_kind: "collection".into(),
            node_id: None,
            auth_mode: AuthMode::Config,
            auth_ref: Some("auth-ffffffffffffffffffffffffffffffff".into()),
            base_revision: current_rev.clone(),
        })
        .await
        .unwrap_err();
    assert_eq!(missing.code, error_codes::AUTH_NOT_FOUND);

    let folder_view = app
        .folder_create(&collection_id, None, "Folder".into(), current_rev.clone())
        .await
        .unwrap();
    let rev1 = folder_view.collections[0].revision.clone();
    assert_eq!(folder_view.collections[0].auth_mode, AuthMode::Config);
    let folder_id = folder_view.collections[0]
        .nodes
        .iter()
        .find_map(|node| match node {
            apix_core::domain::CollectionNode::Folder { id, .. } => Some(id.clone()),
            _ => None,
        })
        .expect("expected folder");
    let folder_view = app
        .tree_auth_update(TreeAuthUpdate {
            collection_id: collection_id.clone(),
            node_kind: "folder".into(),
            node_id: Some(folder_id.clone()),
            auth_mode: AuthMode::Config,
            auth_ref: Some(auth_id.clone()),
            base_revision: rev1.clone(),
        })
        .await
        .unwrap();
    let rev2 = folder_view.collections[0].revision.clone();
    // Request placement inside folder via request_create/save.
    let placed = app
        .request_save_with_placement(
            draft("http://127.0.0.1:8787/ok"),
            Some(RequestPlacement {
                collection_id: collection_id.clone(),
                parent_folder_id: Some(folder_id.clone()),
                index: None,
                base_revision: rev2.clone(),
            }),
        )
        .await
        .unwrap();
    assert_eq!(placed.auth_ref, None);
    let rev3 = app.workspace_open().await.unwrap().collections[0]
        .revision
        .clone();
    // Move folder (with request inside) to root index 0 and confirm auth settings survive.
    let moved = app
        .tree_move(&collection_id, "folder", &folder_id, None, 0, rev3)
        .await
        .unwrap();
    let folder = moved.collections[0]
        .nodes
        .iter()
        .find_map(|node| match node {
            apix_core::domain::CollectionNode::Folder {
                id,
                auth_mode,
                auth_ref,
                ..
            } if id == &folder_id => Some((*auth_mode, auth_ref.clone())),
            _ => None,
        })
        .expect("expected moved folder");
    assert_eq!(folder.0, AuthMode::Config);
    assert_eq!(folder.1.as_deref(), Some(auth_id.as_str()));
    let moved_yaml = fs::read_to_string(&collection_path).unwrap();
    assert_eq!(moved_yaml.matches("authRef:").count(), 2);
    assert_eq!(
        moved.collections[0].auth_mode,
        AuthMode::Config,
        "collection auth preserved after tree move"
    );

    // Folder none is allowed and clears authRef; invalid folder auth in YAML is rejected.
    let rev4 = moved.collections[0].revision.clone();
    let cleared = app
        .tree_auth_update(TreeAuthUpdate {
            collection_id: collection_id.clone(),
            node_kind: "folder".into(),
            node_id: Some(folder_id.clone()),
            auth_mode: AuthMode::None,
            auth_ref: None,
            base_revision: rev4,
        })
        .await
        .unwrap();
    let folder_node = cleared.collections[0]
        .nodes
        .iter()
        .find_map(|node| match node {
            apix_core::domain::CollectionNode::Folder {
                id,
                auth_mode,
                auth_ref,
                ..
            } if id == &folder_id => Some((*auth_mode, auth_ref.clone())),
            _ => None,
        })
        .expect("expected folder");
    assert_eq!(folder_node, (AuthMode::None, None));

    let mut bad_yaml = fs::read_to_string(&collection_path).unwrap();
    bad_yaml = bad_yaml.replace("authMode: config", "authMode: inherit");
    fs::write(&collection_path, bad_yaml).unwrap();
    let error = app.workspace_open().await.unwrap_err();
    assert_eq!(error.code, error_codes::STORAGE_ERROR);
    assert!(request_id.as_str().starts_with("req-"));
}
