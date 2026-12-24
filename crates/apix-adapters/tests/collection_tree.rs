use std::fs;
use std::path::Path;
use std::sync::Arc;

use apix_adapters::compose_with_keychain;
use apix_adapters::keychain::MemoryKeychain;
use apix_core::contract::TreeNodeKind;
use apix_core::domain::{
    error_codes, limits, BodyKind, CollectionNode, RequestDraft, RequestHooks, RequestPlacement,
    WorkspaceView,
};
use tempfile::TempDir;

fn draft(method: &str, url: &str) -> RequestDraft {
    RequestDraft {
        id: None,
        name: None,
        method: method.to_owned(),
        url: url.to_owned(),
        query: vec![],
        headers: vec![],
        body_kind: BodyKind::None,
        body: String::new(),
        form_fields: vec![],
        hooks: RequestHooks::default(),
        timeout_ms: 5_000,
        base_revision: None,
        auth_mode: None,

        auth_ref: None,
        path_params: vec![],
        multipart_fields: vec![],
        body_file_name: None,
        graphql_variables: String::new(),
        graphql_operation_name: None,
        variables: vec![],
        network: None,
    }
}

fn workspace_path(root: &Path, collection_id: &str) -> std::path::PathBuf {
    root.join("collections")
        .join(collection_id)
        .join("collection.yaml")
}

fn request_path(root: &Path, collection_id: &str, request_id: &str) -> std::path::PathBuf {
    root.join("collections")
        .join(collection_id)
        .join("requests")
        .join(format!("{request_id}.yaml"))
}

fn collection<'a>(view: &'a WorkspaceView, id: &str) -> &'a apix_core::domain::Collection {
    view.collections
        .iter()
        .find(|collection| collection.id == id)
        .expect("collection exists")
}

fn first_request_id(view: &WorkspaceView) -> String {
    view.collections[0].request_ids[0].clone()
}

async fn app_at(root: &Path) -> apix_core::application::Application {
    compose_with_keychain(root.to_path_buf(), Arc::new(MemoryKeychain::default())).unwrap()
}

#[tokio::test]
async fn legacy_collection_bytes_stay_unchanged_until_first_tree_write_upgrades() {
    let temp = TempDir::new().unwrap();
    let root = temp.path().join("workspace");
    let app = app_at(&root).await;
    let initial = app.workspace_open().await.unwrap();
    let first_id = first_request_id(&initial);
    let second = app
        .request_save(draft("POST", "http://127.0.0.1:8787/two"))
        .await
        .unwrap();

    // Write a legacy collection file with root requestIds in a specific order.
    let legacy = format!(
        "formatVersion: 1\nid: col-default\nname: Default\nrequestIds:\n  - {}\n  - {}\n",
        second.id.0, first_id
    );
    let path = workspace_path(&root, "col-default");
    fs::write(&path, &legacy).unwrap();

    let reopened = app_at(&root).await;
    let view = reopened.workspace_open().await.unwrap();
    let col = collection(&view, "col-default");
    assert_eq!(col.revision, None);
    assert_eq!(col.request_ids, vec![second.id.0.clone(), first_id.clone()]);
    assert_eq!(
        col.nodes,
        vec![
            CollectionNode::Request {
                request_id: second.id.0.clone()
            },
            CollectionNode::Request {
                request_id: first_id.clone()
            }
        ]
    );
    assert_eq!(fs::read_to_string(&path).unwrap(), legacy);
    assert!(view.requests.iter().all(|summary| summary.name.is_none()));

    // First tree mutation upgrades atomically to nodes + revision.
    let updated = reopened
        .folder_create("col-default", None, "Auth".into(), None)
        .await
        .unwrap();
    let col = collection(&updated, "col-default");
    let revision = col.revision.clone().expect("upgraded revision");
    assert!(apix_core::domain::is_safe_revision(&revision));
    assert_eq!(
        col.nodes,
        vec![
            CollectionNode::Request {
                request_id: second.id.0.clone()
            },
            CollectionNode::Request {
                request_id: first_id.clone()
            },
            CollectionNode::Folder {
                id: match &col.nodes[2] {
                    CollectionNode::Folder { id, .. } => id.clone(),
                    _ => unreachable!(),
                },
                name: "Auth".into(),
                auth_mode: apix_core::domain::AuthMode::Inherit,
                auth_ref: None,
                children: vec![],
            }
        ]
    );
    let yaml = fs::read_to_string(&path).unwrap();
    assert!(yaml.contains("revision: rev-"));
    assert!(yaml.contains("nodes:"));
    assert!(!yaml.contains("requestIds:"));

    // Reopen keeps tree and order; stale legacy baseRevision (null) is rejected without writing.
    let before = fs::read(&path).unwrap();
    let after_reopen = app_at(&root).await;
    let reopened_view = after_reopen.workspace_open().await.unwrap();
    assert_eq!(collection(&reopened_view, "col-default").nodes, col.nodes);
    let conflict = after_reopen
        .folder_create("col-default", None, "Stale".into(), None)
        .await
        .unwrap_err();
    assert_eq!(conflict.code, error_codes::SAVE_CONFLICT);
    assert_eq!(
        conflict.details.get("currentRevision").map(String::as_str),
        Some(revision.as_str())
    );
    assert_eq!(fs::read(&path).unwrap(), before);
}

#[tokio::test]
async fn collection_and_folder_crud_validation_and_last_collection_rule() {
    let temp = TempDir::new().unwrap();
    let root = temp.path().join("workspace");
    let app = app_at(&root).await;
    app.workspace_open().await.unwrap();

    let created = app
        .collection_create("  Second Collection  ".into())
        .await
        .unwrap();
    let second = created
        .collections
        .iter()
        .find(|collection| collection.name == "Second Collection")
        .cloned()
        .unwrap();
    assert!(second.id.starts_with("col-") && second.id.len() == 36);
    assert!(second.revision.is_some());
    assert!(second.nodes.is_empty());
    assert!(second.request_ids.is_empty());

    // Duplicate names are allowed; ID is identity.
    let duplicate = app
        .collection_create("Second Collection".into())
        .await
        .unwrap();
    assert_eq!(duplicate.collections.len(), 3);

    // Invalid names.
    let invalid = app.collection_create("   ".into()).await.unwrap_err();
    assert_eq!(invalid.code, error_codes::INVALID_INPUT);
    let control = app.collection_create("bad\nname".into()).await.unwrap_err();
    assert_eq!(control.code, error_codes::INVALID_INPUT);
    let too_long = app.collection_create("a".repeat(129)).await.unwrap_err();
    assert_eq!(too_long.code, error_codes::INVALID_INPUT);

    let renamed = app
        .collection_update(&second.id, "Renamed".into(), second.revision.clone())
        .await
        .unwrap();
    let renamed_col = collection(&renamed, &second.id);
    assert_eq!(renamed_col.name, "Renamed");
    assert_ne!(renamed_col.revision, second.revision);
    let conflict = app
        .collection_update(&second.id, "Stale".into(), second.revision.clone())
        .await
        .unwrap_err();
    assert_eq!(conflict.code, error_codes::SAVE_CONFLICT);

    let missing = app
        .collection_update("col-ffffffffffffffffffffffffffffffff", "X".into(), None)
        .await
        .unwrap_err();
    assert_eq!(missing.code, error_codes::COLLECTION_NOT_FOUND);
    assert!(!missing.retryable);

    // Empty collection can be deleted; non-empty and last collection cannot.
    let after_delete = app.collection_delete(&second.id).await.unwrap();
    assert!(after_delete
        .collections
        .iter()
        .all(|collection| collection.id != second.id));
    let non_empty = app.collection_delete("col-default").await.unwrap_err();
    assert_eq!(non_empty.code, error_codes::INVALID_INPUT);
    assert_eq!(non_empty.field_errors[0].field, "collectionId");

    // Folders: nested creation, rename, empty delete, non-empty reject, depth limit.
    let col_id = "col-default".to_owned();
    let before = collection(&after_delete, &col_id).revision.clone();
    let level1 = app
        .folder_create(&col_id, None, "Auth".into(), before.clone())
        .await
        .unwrap();
    let rev1 = collection(&level1, &col_id).revision.clone();
    let f1 = match collection(&level1, &col_id).nodes.last().unwrap() {
        CollectionNode::Folder { id, .. } => id.clone(),
        _ => panic!("expected folder"),
    };
    assert!(f1.starts_with("fld-") && f1.len() == 36);
    let level2 = app
        .folder_create(&col_id, Some(f1.clone()), "Login".into(), rev1.clone())
        .await
        .unwrap();
    let f2 = match &collection(&level2, &col_id).nodes.last().unwrap() {
        CollectionNode::Folder { children, .. } => match &children[0] {
            CollectionNode::Folder { id, .. } => id.clone(),
            _ => panic!("expected nested folder"),
        },
        _ => panic!("expected folder"),
    };
    // Non-empty folder delete is rejected with field folderId; no cascade.
    let rev2 = collection(&level2, &col_id).revision.clone();
    let non_empty_folder = app
        .folder_delete(&col_id, &f1, rev2.clone())
        .await
        .unwrap_err();
    assert_eq!(non_empty_folder.code, error_codes::INVALID_INPUT);
    assert_eq!(non_empty_folder.field_errors[0].field, "folderId");
    let renamed_folder = app
        .folder_update(&col_id, &f2, "Sign in".into(), rev2.clone())
        .await
        .unwrap();
    assert!(matches!(
        &collection(&renamed_folder, &col_id).nodes.last().unwrap(),
        CollectionNode::Folder { children, .. } if matches!(&children[0], CollectionNode::Folder { name, .. } if name == "Sign in")
    ));
    let rev3 = collection(&renamed_folder, &col_id).revision.clone();
    let deleted = app.folder_delete(&col_id, &f2, rev3).await.unwrap();
    let rev4 = collection(&deleted, &col_id).revision.clone();
    assert!(matches!(
        &collection(&deleted, &col_id).nodes.last().unwrap(),
        CollectionNode::Folder { children, .. } if children.is_empty()
    ));
    let missing_folder = app
        .folder_update(
            &col_id,
            "fld-ffffffffffffffffffffffffffffffff",
            "X".into(),
            rev4.clone(),
        )
        .await
        .unwrap_err();
    assert_eq!(missing_folder.code, error_codes::FOLDER_NOT_FOUND);
    assert!(!missing_folder.retryable);
    let invalid_folder_name = app
        .folder_create(&col_id, None, "bad\nname".into(), rev4.clone())
        .await
        .unwrap_err();
    assert_eq!(invalid_folder_name.code, error_codes::INVALID_INPUT);
    let too_deep_root = app
        .folder_create(&col_id, None, "a".repeat(129), rev4.clone())
        .await
        .unwrap_err();
    assert_eq!(too_deep_root.code, error_codes::INVALID_INPUT);

    // Build 8-level nesting, then reject a 9th level.
    let mut parent = None;
    let mut revision = rev4;
    for depth in 1..=limits::MAX_FOLDER_DEPTH {
        let view = app
            .folder_create(
                &col_id,
                parent.clone(),
                format!("D{depth}"),
                revision.clone(),
            )
            .await
            .unwrap();
        revision = collection(&view, &col_id).revision.clone();
        parent = Some(find_folder_by_name(
            collection(&view, &col_id),
            &format!("D{depth}"),
        ));
    }
    let too_deep = app
        .folder_create(&col_id, parent, "D9".into(), revision.clone())
        .await
        .unwrap_err();
    assert_eq!(too_deep.code, error_codes::INVALID_INPUT);

    // Deleting the last remaining collection after deleting requests is rejected.
    let fresh_root = temp.path().join("single");
    let single = app_at(&fresh_root).await;
    let view = single.workspace_open().await.unwrap();
    let only_request = first_request_id(&view);
    single.delete_request(&only_request).await.unwrap();
    let last = single.collection_delete("col-default").await.unwrap_err();
    assert_eq!(last.code, error_codes::INVALID_INPUT);
    assert_eq!(last.field_errors[0].field, "collectionId");
    // Request file is gone; collection exists empty.
    assert!(!request_path(&fresh_root, "col-default", &only_request).exists());
}

fn find_folder_by_name(collection: &apix_core::domain::Collection, name: &str) -> String {
    fn search(nodes: &[CollectionNode], name: &str) -> Option<String> {
        for node in nodes {
            if let CollectionNode::Folder {
                id,
                name: current,
                children,
                ..
            } = node
            {
                if current == name {
                    return Some(id.clone());
                }
                if let Some(found) = search(children, name) {
                    return Some(found);
                }
            }
        }
        None
    }
    search(&collection.nodes, name).expect("folder exists")
}

#[tokio::test]
async fn request_placement_ordering_names_and_delete() {
    let temp = TempDir::new().unwrap();
    let root = temp.path().join("workspace");
    let app = app_at(&root).await;
    let initial = app.workspace_open().await.unwrap();
    let seeded = first_request_id(&initial);
    let col = collection(&initial, "col-default");
    assert_eq!(col.revision, None);

    // Legacy behavior without placement appends to the first collection root and upgrades it.
    let legacy_new = app
        .request_save(draft("GET", "http://127.0.0.1:8787/legacy"))
        .await
        .unwrap();
    let view = app.workspace_open().await.unwrap();
    let col = collection(&view, "col-default");
    assert_eq!(
        col.request_ids,
        vec![seeded.clone(), legacy_new.id.0.clone()]
    );
    assert!(col.revision.is_some());
    assert_eq!(
        col.nodes[1],
        CollectionNode::Request {
            request_id: legacy_new.id.0.clone()
        }
    );

    // Create a folder and place requests at explicit indexes / folders.
    let revision = col.revision.clone();
    let folder_view = app
        .folder_create("col-default", None, "Auth".into(), revision.clone())
        .await
        .unwrap();
    let folder_id = match collection(&folder_view, "col-default")
        .nodes
        .last()
        .unwrap()
    {
        CollectionNode::Folder { id, .. } => id.clone(),
        _ => panic!("expected folder"),
    };
    let revision = collection(&folder_view, "col-default").revision.clone();
    let placed_root = app
        .request_save_with_placement(
            RequestDraft {
                name: Some("  Root First  ".into()),
                ..draft("POST", "http://127.0.0.1:8787/root-first")
            },
            Some(RequestPlacement {
                collection_id: "col-default".into(),
                parent_folder_id: None,
                index: Some(0),
                base_revision: revision.clone(),
            }),
        )
        .await
        .unwrap();
    assert_eq!(placed_root.name.as_deref(), Some("Root First"));
    let view = app.workspace_open().await.unwrap();
    let col = collection(&view, "col-default");
    assert_eq!(
        col.nodes[0],
        CollectionNode::Request {
            request_id: placed_root.id.0.clone()
        }
    );
    assert_eq!(col.request_ids[0], placed_root.id.0);
    let revision = col.revision.clone();
    let placed_folder = app
        .request_save_with_placement(
            RequestDraft {
                name: Some("Login".into()),
                ..draft("POST", "http://127.0.0.1:8787/login")
            },
            Some(RequestPlacement {
                collection_id: "col-default".into(),
                parent_folder_id: Some(folder_id.clone()),
                index: None,
                base_revision: revision.clone(),
            }),
        )
        .await
        .unwrap();
    let view = app.workspace_open().await.unwrap();
    let col = collection(&view, "col-default");
    assert_eq!(
        col.request_ids.last().map(String::as_str),
        Some(placed_folder.id.0.as_str())
    );
    let summary = view
        .requests
        .iter()
        .find(|summary| summary.id.0 == placed_folder.id.0)
        .unwrap();
    assert_eq!(summary.name.as_deref(), Some("Login"));
    let request_yaml =
        fs::read_to_string(request_path(&root, "col-default", &placed_folder.id.0)).unwrap();
    assert!(request_yaml.contains("name: Login"));

    // Placement validation errors and no side effects on conflict.
    let before_bytes = fs::read(workspace_path(&root, "col-default")).unwrap();
    let stale = app
        .request_save_with_placement(
            draft("GET", "http://127.0.0.1:8787/stale"),
            Some(RequestPlacement {
                collection_id: "col-default".into(),
                parent_folder_id: None,
                index: None,
                base_revision: Some("rev-00000000000000000000000000000000".into()),
            }),
        )
        .await
        .unwrap_err();
    assert_eq!(stale.code, error_codes::SAVE_CONFLICT);
    assert_eq!(
        fs::read(workspace_path(&root, "col-default")).unwrap(),
        before_bytes
    );

    let missing_collection = app
        .request_save_with_placement(
            draft("GET", "http://127.0.0.1:8787/x"),
            Some(RequestPlacement {
                collection_id: "col-ffffffffffffffffffffffffffffffff".into(),
                parent_folder_id: None,
                index: None,
                base_revision: None,
            }),
        )
        .await
        .unwrap_err();
    assert_eq!(missing_collection.code, error_codes::COLLECTION_NOT_FOUND);
    let missing_folder = app
        .request_save_with_placement(
            draft("GET", "http://127.0.0.1:8787/x"),
            Some(RequestPlacement {
                collection_id: "col-default".into(),
                parent_folder_id: Some("fld-ffffffffffffffffffffffffffffffff".into()),
                index: None,
                base_revision: collection(&app.workspace_open().await.unwrap(), "col-default")
                    .revision
                    .clone(),
            }),
        )
        .await
        .unwrap_err();
    assert_eq!(missing_folder.code, error_codes::FOLDER_NOT_FOUND);
    let current_rev = collection(&app.workspace_open().await.unwrap(), "col-default")
        .revision
        .clone();
    let bad_index = app
        .request_save_with_placement(
            draft("GET", "http://127.0.0.1:8787/x"),
            Some(RequestPlacement {
                collection_id: "col-default".into(),
                parent_folder_id: None,
                index: Some(99),
                base_revision: current_rev.clone(),
            }),
        )
        .await
        .unwrap_err();
    assert_eq!(bad_index.code, error_codes::INVALID_INPUT);
    assert_eq!(bad_index.field_errors[0].field, "placement.index");

    // Existing request rename uses its own baseRevision; placement on existing is invalid.
    let loaded = app.request_load(&placed_root.id.0).await.unwrap();
    let mut rename = draft("POST", &loaded.url);
    rename.id = Some(loaded.id.clone());
    rename.base_revision = Some(loaded.revision.clone());
    rename.name = Some("Renamed Root".into());
    let renamed = app.request_save(rename).await.unwrap();
    assert_eq!(renamed.name.as_deref(), Some("Renamed Root"));
    let invalid_name = app
        .request_save(RequestDraft {
            id: Some(renamed.id.clone()),
            base_revision: Some(renamed.revision.clone()),
            name: Some("bad\u{0007}name".into()),
            ..draft("POST", &renamed.url)
        })
        .await
        .unwrap_err();
    assert_eq!(invalid_name.code, error_codes::INVALID_INPUT);
    let placement_on_existing = app
        .request_save_with_placement(
            RequestDraft {
                id: Some(renamed.id.clone()),
                base_revision: Some(renamed.revision.clone()),
                ..draft("POST", &renamed.url)
            },
            Some(RequestPlacement {
                collection_id: "col-default".into(),
                parent_folder_id: None,
                index: None,
                base_revision: current_rev,
            }),
        )
        .await
        .unwrap_err();
    assert_eq!(placement_on_existing.code, error_codes::INVALID_INPUT);

    // Old request files without name still load and resave without gaining a name key.
    let mut old = draft("GET", "http://127.0.0.1:8787/legacy");
    old.id = Some(legacy_new.id.clone());
    old.base_revision = Some(legacy_new.revision.clone());
    let resaved = app.request_save(old).await.unwrap();
    assert_eq!(resaved.name, None);
    let legacy_yaml =
        fs::read_to_string(request_path(&root, "col-default", &legacy_new.id.0)).unwrap();
    assert!(!legacy_yaml.contains("name:"));

    // Delete request: removed from tree, file deleted, revision advances; missing gives REQUEST_NOT_FOUND.
    let before_delete_rev = collection(&app.workspace_open().await.unwrap(), "col-default")
        .revision
        .clone();
    let after_delete = app.delete_request(&placed_folder.id.0).await.unwrap();
    let after_col = collection(&after_delete, "col-default");
    assert_ne!(after_col.revision, before_delete_rev);
    assert!(!after_col.request_ids.contains(&placed_folder.id.0));
    assert!(!request_path(&root, "col-default", &placed_folder.id.0).exists());
    let missing_request = app.delete_request(&placed_folder.id.0).await.unwrap_err();
    assert_eq!(missing_request.code, error_codes::REQUEST_NOT_FOUND);
}

#[tokio::test]
async fn tree_move_uses_post_removal_index_and_rejects_cycles_and_overflow() {
    let temp = TempDir::new().unwrap();
    let root = temp.path().join("workspace");
    let app = app_at(&root).await;
    let initial = app.workspace_open().await.unwrap();
    let seeded = first_request_id(&initial);

    // Build explicit structure on the first collection via placements.
    // Root: [seeded, r1, r2, folder A, folder B]
    let rev = collection(&app.workspace_open().await.unwrap(), "col-default")
        .revision
        .clone();
    let view = app
        .folder_create("col-default", None, "A".into(), rev)
        .await
        .unwrap();
    let folder_a = find_folder_by_name(collection(&view, "col-default"), "A");
    let rev = collection(&view, "col-default").revision.clone();
    let view = app
        .folder_create("col-default", None, "B".into(), rev)
        .await
        .unwrap();
    let folder_b = find_folder_by_name(collection(&view, "col-default"), "B");
    let rev = collection(&view, "col-default").revision.clone();
    let r1 = app
        .request_save_with_placement(
            draft("GET", "http://127.0.0.1:8787/r1"),
            Some(RequestPlacement {
                collection_id: "col-default".into(),
                parent_folder_id: None,
                index: Some(1),
                base_revision: rev,
            }),
        )
        .await
        .unwrap();
    let rev = collection(&app.workspace_open().await.unwrap(), "col-default")
        .revision
        .clone();
    let r2 = app
        .request_save_with_placement(
            draft("GET", "http://127.0.0.1:8787/r2"),
            Some(RequestPlacement {
                collection_id: "col-default".into(),
                parent_folder_id: None,
                index: Some(2),
                base_revision: rev,
            }),
        )
        .await
        .unwrap();
    let root_ids = |view: &WorkspaceView| -> Vec<String> {
        collection(view, "col-default")
            .nodes
            .iter()
            .map(|node| match node {
                CollectionNode::Request { request_id } => format!("req:{request_id}"),
                CollectionNode::Folder { name, .. } => format!("fld:{name}"),
            })
            .collect()
    };
    let view = app.workspace_open().await.unwrap();
    assert_eq!(
        root_ids(&view),
        vec![
            format!("req:{seeded}"),
            format!("req:{}", r1.id.0),
            format!("req:{}", r2.id.0),
            "fld:A".to_owned(),
            "fld:B".to_owned(),
        ]
    );

    // Move r1 (index 1) down to index 2 in the post-removal list: [seed,r2,A,B] insert at 2.
    let rev = collection(&view, "col-default").revision.clone();
    let view = app
        .tree_move("col-default", "request", &r1.id.0, None, 2, rev)
        .await
        .unwrap();
    assert_eq!(
        root_ids(&view),
        vec![
            format!("req:{seeded}"),
            format!("req:{}", r2.id.0),
            format!("req:{}", r1.id.0),
            "fld:A".to_owned(),
            "fld:B".to_owned(),
        ]
    );

    // Move r1 into folder A at end; then move back to root at index 0.
    let rev = collection(&view, "col-default").revision.clone();
    let view = app
        .tree_move(
            "col-default",
            "request",
            &r1.id.0,
            Some(folder_a.clone()),
            0,
            rev,
        )
        .await
        .unwrap();
    assert!(matches!(
        &collection(&view, "col-default").nodes.iter().find(|node| matches!(node, CollectionNode::Folder { name, .. } if name == "A")).unwrap(),
        CollectionNode::Folder { children, .. } if children == &vec![CollectionNode::Request { request_id: r1.id.0.clone() }]
    ));
    let rev = collection(&view, "col-default").revision.clone();
    let view = app
        .tree_move("col-default", "request", &r1.id.0, None, 0, rev)
        .await
        .unwrap();
    assert_eq!(root_ids(&view)[0], format!("req:{}", r1.id.0));

    // Move folder B into folder A; then reject moving A into B (descendant) or itself.
    let rev = collection(&view, "col-default").revision.clone();
    let view = app
        .tree_move(
            "col-default",
            "folder",
            &folder_b,
            Some(folder_a.clone()),
            0,
            rev,
        )
        .await
        .unwrap();
    let rev = collection(&view, "col-default").revision.clone();
    let into_descendant = app
        .tree_move(
            "col-default",
            "folder",
            &folder_a,
            Some(folder_b.clone()),
            0,
            rev.clone(),
        )
        .await
        .unwrap_err();
    assert_eq!(into_descendant.code, error_codes::INVALID_INPUT);
    let into_self = app
        .tree_move(
            "col-default",
            "folder",
            &folder_a,
            Some(folder_a.clone()),
            0,
            rev.clone(),
        )
        .await
        .unwrap_err();
    assert_eq!(into_self.code, error_codes::INVALID_INPUT);

    // Out-of-range index, missing target folder, stale revision, no write.
    let before = fs::read(workspace_path(&root, "col-default")).unwrap();
    let bad_index = app
        .tree_move("col-default", "request", &r1.id.0, None, 99, rev.clone())
        .await
        .unwrap_err();
    assert_eq!(bad_index.code, error_codes::INVALID_INPUT);
    assert_eq!(bad_index.field_errors[0].field, "targetIndex");
    let missing_target = app
        .tree_move(
            "col-default",
            "request",
            &r1.id.0,
            Some("fld-ffffffffffffffffffffffffffffffff".into()),
            0,
            rev.clone(),
        )
        .await
        .unwrap_err();
    assert_eq!(missing_target.code, error_codes::FOLDER_NOT_FOUND);
    let stale = app
        .tree_move(
            "col-default",
            "request",
            &r1.id.0,
            None,
            0,
            Some("rev-00000000000000000000000000000000".into()),
        )
        .await
        .unwrap_err();
    assert_eq!(stale.code, error_codes::SAVE_CONFLICT);
    assert_eq!(
        fs::read(workspace_path(&root, "col-default")).unwrap(),
        before
    );

    // Cross-collection move is not available: target collection is ignored by contract;
    // folder ids are scoped per collection and an unknown one returns FOLDER_NOT_FOUND.
    let moved_to_root = app
        .tree_move("col-default", "folder", &folder_a, None, 0, rev)
        .await
        .unwrap();
    assert!(root_ids(&moved_to_root)[0] == "fld:A");
}

#[tokio::test]
async fn concurrent_tree_writes_with_same_base_revision_allow_exactly_one_winner() {
    let temp = TempDir::new().unwrap();
    let root = temp.path().join("workspace");
    let app = app_at(&root).await;
    let view = app.workspace_open().await.unwrap();
    let revision = collection(&view, "col-default").revision.clone();
    // Upgrade first so both writers share a concrete revision.
    let upgraded = app
        .collection_update("col-default", "Default".into(), revision)
        .await
        .unwrap();
    let base = collection(&upgraded, "col-default").revision.clone();
    let before = fs::read(workspace_path(&root, "col-default")).unwrap();

    let left = app.folder_create("col-default", None, "Left".into(), base.clone());
    let right = app.folder_create("col-default", None, "Right".into(), base.clone());
    let (left, right) = tokio::join!(left, right);
    let successes = [&left, &right]
        .iter()
        .filter(|result| result.is_ok())
        .count();
    let conflicts = [&left, &right]
        .iter()
        .filter(|result| matches!(result, Err(error) if error.code == error_codes::SAVE_CONFLICT))
        .count();
    assert_eq!(successes, 1);
    assert_eq!(conflicts, 1);
    let after = app.workspace_open().await.unwrap();
    let names: Vec<&str> = collection(&after, "col-default")
        .nodes
        .iter()
        .filter_map(|node| match node {
            CollectionNode::Folder { name, .. } => Some(name.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(names.len(), 1);
    assert_ne!(
        fs::read(workspace_path(&root, "col-default")).unwrap(),
        before
    );
}

#[tokio::test]
async fn stored_collection_validation_rejects_malformed_variants() {
    let temp = TempDir::new().unwrap();
    let root = temp.path().join("workspace");
    let app = app_at(&root).await;
    let view = app.workspace_open().await.unwrap();
    let request_id = first_request_id(&view);
    let rev = "rev-0123456789abcdef0123456789abcdef";
    let folder_id = "fld-0123456789abcdef0123456789abcdef";
    let base = "formatVersion: 1\nid: col-default\nname: Default\n";
    let path = workspace_path(&root, "col-default");

    let invalid_files = [
        format!(
            "{base}revision: {rev}\nnodes:\n  - kind: request\n    requestId: {request_id}\nrequestIds:\n  - {request_id}\n"
        ),
        base.to_string(),
        format!("{base}revision: {rev}\n"),
        format!(
            "{base}revision: {rev}\nnodes:\n  - kind: request\n    requestId: {request_id}\n    extra: true\n"
        ),
        format!(
            "{base}requestIds:\n  - {request_id}\n  - {request_id}\n"
        ),
        format!(
            "{base}revision: {rev}\nnodes:\n  - kind: folder\n    id: {folder_id}\n    name: A\n    children: []\n  - kind: folder\n    id: {folder_id}\n    name: B\n    children: []\n"
        ),
        format!(
            "{base}revision: {rev}\nnodes:\n  - kind: request\n    requestId: req-ffffffffffffffffffffffffffffffff\n"
        ),
        format!(
            "{base}requestIds:\n  - {request_id}\nrevision: {rev}\n"
        ),
        format!("{base}revision: not-a-revision\nnodes: []\n"),
        format!(
            "{base}revision: {rev}\nnodes:\n  - kind: folder\n    id: fld-bad\n    name: A\n    children: []\n"
        ),
        format!(
            "formatVersion: 1\nid: col-default\nname: Default\nrevision: {rev}\nnodes:\n  - kind: folder\n    id: {folder_id}\n    name: \"bad\\u0007name\"\n    children: []\n"
        ),
    ];
    for invalid in invalid_files {
        fs::write(&path, &invalid).unwrap();
        let error = app.workspace_open().await.unwrap_err();
        assert_eq!(
            error.code,
            error_codes::STORAGE_ERROR,
            "expected STORAGE_ERROR for: {invalid}"
        );
    }

    // New valid format round-trips and exposes requestIds compatibility projection.
    let valid = format!(
        "{base}revision: {rev}\nnodes:\n  - kind: folder\n    id: {folder_id}\n    name: Auth\n    children:\n      - kind: request\n        requestId: {request_id}\n"
    );
    fs::write(&path, &valid).unwrap();
    let reopened = app_at(&root).await.workspace_open().await.unwrap();
    let col = collection(&reopened, "col-default");
    assert_eq!(col.revision.as_deref(), Some(rev));
    assert_eq!(col.request_ids, vec![request_id.clone()]);
    assert_eq!(col.nodes.len(), 1);
    assert!(
        matches!(&col.nodes[0], CollectionNode::Folder { children, .. } if children.len() == 1)
    );
}

#[tokio::test]
async fn stored_collection_rejects_null_and_presence_edge_cases() {
    let temp = TempDir::new().unwrap();
    let root = temp.path().join("workspace");
    let app = app_at(&root).await;
    let view = app.workspace_open().await.unwrap();
    let request_id = first_request_id(&view);
    let rev = "rev-0123456789abcdef0123456789abcdef";
    let base = "formatVersion: 1\nid: col-default\nname: Default\n";
    let path = workspace_path(&root, "col-default");

    let invalid_files = [
        // Explicit null on one key still counts as "present" when the other key is present.
        format!("{base}nodes: null\nrequestIds:\n  - {request_id}\n"),
        format!(
            "{base}requestIds: null\nnodes:\n  - kind: request\n    requestId: {request_id}\n"
        ),
        // Both keys present with values.
        format!(
            "{base}revision: {rev}\nnodes:\n  - kind: request\n    requestId: {request_id}\nrequestIds:\n  - {request_id}\n"
        ),
        // Both keys absent.
        format!("{base}revision: {rev}\n"),
        // Explicit null list values alone are not valid shapes.
        format!("{base}nodes: null\n"),
        format!("{base}requestIds: null\n"),
        // Legacy format must not contain revision, even when its value is null or a string.
        format!("{base}requestIds:\n  - {request_id}\nrevision: null\n"),
        format!("{base}requestIds:\n  - {request_id}\nrevision: {rev}\n"),
        // New format must contain a valid non-null revision.
        format!(
            "{base}revision: null\nnodes:\n  - kind: request\n    requestId: {request_id}\n"
        ),
        format!(
            "{base}nodes:\n  - kind: request\n    requestId: {request_id}\n"
        ),
    ];
    for invalid in invalid_files {
        fs::write(&path, &invalid).unwrap();
        let before = fs::read(&path).unwrap();
        let error = app.workspace_open().await.unwrap_err();
        assert_eq!(
            error.code,
            error_codes::STORAGE_ERROR,
            "expected STORAGE_ERROR for: {invalid}"
        );
        assert_eq!(
            fs::read(&path).unwrap(),
            before,
            "malformed file must not be rewritten: {invalid}"
        );
    }

    // A valid legacy file still opens without rewriting bytes.
    let legacy = format!("{base}requestIds:\n  - {request_id}\n");
    fs::write(&path, &legacy).unwrap();
    let reopened = app_at(&root).await.workspace_open().await.unwrap();
    assert_eq!(collection(&reopened, "col-default").revision, None);
    assert_eq!(fs::read_to_string(&path).unwrap(), legacy);
}

#[tokio::test]
async fn two_independent_views_with_same_base_revision_allow_exactly_one_writer() {
    let temp = TempDir::new().unwrap();
    let root = temp.path().join("workspace");
    let first = app_at(&root).await;
    let second = app_at(&root).await;
    let view = first.workspace_open().await.unwrap();
    let revision = collection(&view, "col-default").revision.clone();
    let upgraded = first
        .collection_update("col-default", "Default".into(), revision)
        .await
        .unwrap();
    let base = collection(&upgraded, "col-default").revision.clone();
    let before = fs::read(workspace_path(&root, "col-default")).unwrap();

    let winner = first
        .folder_create("col-default", None, "First".into(), base.clone())
        .await
        .unwrap();
    let winner_rev = collection(&winner, "col-default").revision.clone();
    assert_ne!(collection(&winner, "col-default").revision, base);
    let after_winner = fs::read(workspace_path(&root, "col-default")).unwrap();
    assert_ne!(after_winner, before);

    // The second view still holds the old baseRevision and must fail without writing.
    let stale = second
        .folder_create("col-default", None, "Second".into(), base)
        .await
        .unwrap_err();
    assert_eq!(stale.code, error_codes::SAVE_CONFLICT);
    assert_eq!(
        stale.details.get("currentRevision").map(String::as_str),
        winner_rev.as_deref()
    );
    assert_eq!(
        fs::read(workspace_path(&root, "col-default")).unwrap(),
        after_winner
    );
    let final_view = app_at(&root).await.workspace_open().await.unwrap();
    let folders: Vec<&str> = collection(&final_view, "col-default")
        .nodes
        .iter()
        .filter_map(|node| match node {
            CollectionNode::Folder { name, .. } => Some(name.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(folders, vec!["First"]);
}

#[tokio::test]
async fn lock_contention_blocks_tree_commands_without_writing() {
    use apix_adapters::ids::UuidGenerator;
    use apix_adapters::workspace::FileWorkspaceRepository;
    use std::time::Duration;

    let temp = TempDir::new().unwrap();
    let root = temp.path().join("workspace");
    let app = app_at(&root).await;
    let view = app.workspace_open().await.unwrap();
    let request_id = first_request_id(&view);
    let before_collection = fs::read(workspace_path(&root, "col-default")).unwrap();

    let repo = FileWorkspaceRepository::new(root.clone(), Arc::new(UuidGenerator))
        .with_lock_timeout(Duration::from_millis(40));
    let guard = repo.lock().unwrap();
    let error = app
        .folder_create("col-default", None, "Blocked".into(), None)
        .await
        .unwrap_err();
    assert_eq!(error.code, error_codes::WORKSPACE_LOCKED);
    assert!(error.retryable);
    assert_eq!(
        fs::read(workspace_path(&root, "col-default")).unwrap(),
        before_collection
    );
    assert!(request_path(&root, "col-default", &request_id).exists());
    let delete_error = app.delete_request(&request_id).await.unwrap_err();
    assert_eq!(delete_error.code, error_codes::WORKSPACE_LOCKED);
    assert!(request_path(&root, "col-default", &request_id).exists());
    drop(guard);
    // TreeMoveParams contract kind enum is exercised by name.
    let _ = TreeNodeKind::Folder;
}
