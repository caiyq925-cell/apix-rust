//! Read-only regression against local real samples under `.box-agent-scratch/`.
//! Only counts and durations are printed; no sample content is copied into the repository.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;

use apix_adapters::import::UnifiedImportParser;
use apix_core::domain::{ImportInputFile, ImportKind, ImportPlanInput, MappingCategory};
use apix_core::ports::ImportParser;

fn scratch_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.box-agent-scratch")
}

fn parse_text(kind: ImportKind, raw: String) -> apix_core::domain::ParsedImport {
    UnifiedImportParser
        .parse(&ImportPlanInput {
            kind,
            display_name: Some("real-sample".into()),
            text: Some(raw),
            files: Vec::new(),
        })
        .expect("real sample should parse")
}

fn collect_files(root: &Path) -> Vec<ImportInputFile> {
    fn walk(base: &Path, dir: &Path, output: &mut Vec<ImportInputFile>) {
        let mut entries: Vec<_> = fs::read_dir(dir)
            .expect("read sample directory")
            .flatten()
            .collect();
        entries.sort_by_key(|entry| entry.path());
        for entry in entries {
            let path = entry.path();
            if path.is_dir() {
                walk(base, &path, output);
            } else if path.is_file() {
                let relative = path
                    .strip_prefix(base)
                    .expect("relative")
                    .to_string_lossy()
                    .replace('\\', "/");
                let content = fs::read_to_string(&path).expect("sample file is UTF-8 YAML");
                output.push(ImportInputFile {
                    path: relative,
                    content,
                });
            }
        }
    }
    let mut output = Vec::new();
    walk(root, root, &mut output);
    output
}

#[test]
fn real_samples_are_read_only_and_report_expected_counts() {
    let scratch = scratch_root();
    if !scratch.is_dir() {
        println!("real sample regression skipped: scratch directory is absent");
        return;
    }

    // Postman v2.1 local synthetic lab collection.
    let v21_path = scratch.join("postman-demo/APIX Postman Lab.postman_collection.json");
    if v21_path.is_file() {
        let raw = fs::read_to_string(&v21_path).unwrap();
        let started = Instant::now();
        let parsed = parse_text(ImportKind::PostmanV21, raw);
        let elapsed = started.elapsed();
        assert_eq!(parsed.items.len(), 13);
        assert!(parsed.items.iter().all(|item| item.draft.is_some()));
        assert!(parsed.report.summary.lost_script > 0);
        println!(
            "real postman-v2.1: items={} folders={} scripts={} elapsed_ms={}",
            parsed.items.len(),
            parsed
                .items
                .iter()
                .filter(|item| !item.folder_path.is_empty())
                .count(),
            parsed.report.summary.lost_script,
            elapsed.as_millis()
        );
    }

    // Postman v3 Local View directory sample.
    let v3_root = scratch.join("postman-demo/apifox-postman-v3");
    if v3_root.is_dir() {
        let files = collect_files(&v3_root);
        let started = Instant::now();
        let parsed = UnifiedImportParser
            .parse(&ImportPlanInput {
                kind: ImportKind::PostmanV3,
                display_name: Some("real-v3".into()),
                text: None,
                files,
            })
            .expect("real v3 sample should parse");
        let elapsed = started.elapsed();
        let conflict_items = parsed
            .items
            .iter()
            .filter(|item| {
                item.diagnostics
                    .iter()
                    .any(|diag| diag.category == MappingCategory::SourceConflict)
            })
            .count();
        let disabled_query_rows: usize = parsed
            .items
            .iter()
            .filter_map(|item| item.draft.as_ref())
            .map(|draft| draft.query.iter().filter(|row| !row.enabled).count())
            .sum();
        assert_eq!(parsed.items.len(), 318);
        assert_eq!(conflict_items, 24, "expected 24 query source conflicts");
        assert!(disabled_query_rows >= 24);
        let missing = parsed
            .items
            .iter()
            .filter(|item| item.draft.is_none())
            .count();
        assert_eq!(
            missing, 1,
            "one sample request has no URL and is reported unsupported"
        );
        assert_eq!(parsed.report.summary.source_conflict, 24);
        println!(
            "real postman-v3: requests={} without_draft={} source_conflicts={} disabled_query_rows={} elapsed_ms={}",
            parsed.items.len(),
            missing,
            conflict_items,
            disabled_query_rows,
            elapsed.as_millis()
        );
    }

    // OpenAPI 3.0 and 3.1 JSON exports (249 paths / 274 operations each).
    for (name, label) in [
        ("openapi-3.0.json", "openapi-3.0"),
        ("openapi-3.1.json", "openapi-3.1"),
    ] {
        let path = scratch.join("apifox-import-demo").join(name);
        if !path.is_file() {
            continue;
        }
        let raw = fs::read_to_string(&path).unwrap();
        let started = Instant::now();
        let parsed = parse_text(ImportKind::Auto, raw);
        let elapsed = started.elapsed();
        assert_eq!(parsed.items.len(), 274, "{label} operations");
        assert!(parsed.items.iter().all(|item| item.draft.is_some()));
        assert!(parsed
            .variables_to_confirm
            .iter()
            .any(|row| row.key == "baseUrl"));
        println!(
            "real {label}: operations={} variables_to_confirm={} source_conflicts={} elapsed_ms={}",
            parsed.items.len(),
            parsed.variables_to_confirm.len(),
            parsed.report.summary.source_conflict,
            elapsed.as_millis()
        );
    }
}
