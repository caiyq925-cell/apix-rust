//! Project-level `$ref` expansion for the JSON Schema subset.

use std::collections::{BTreeMap, BTreeSet};

use super::super::*;
use super::schema::{collect_schema_refs, JsonSchema};
use super::{is_safe_datamodel_id, DataModelV2, MAX_SCHEMA_DEPTH};

/// Workspace catalog of DataModel schemas keyed by `dm-<32hex>`.
#[derive(Debug, Clone, Default)]
pub struct DataModelCatalog {
    schemas: BTreeMap<String, JsonSchema>,
}

impl DataModelCatalog {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn insert(&mut self, id: impl Into<String>, schema: JsonSchema) -> Result<(), AppError> {
        let id = id.into();
        if !is_safe_datamodel_id(&id) {
            return Err(AppError::storage("DataModel id is invalid"));
        }
        if self.schemas.contains_key(&id) {
            return Err(AppError::storage(
                "A DataModel id appears in more than one collection",
            ));
        }
        self.schemas.insert(id, schema);
        Ok(())
    }

    pub fn insert_model(&mut self, model: &DataModelV2) -> Result<(), AppError> {
        self.insert(model.id.0.clone(), model.schema.clone())
    }

    pub fn contains(&self, id: &str) -> bool {
        self.schemas.contains_key(id)
    }

    pub fn get(&self, id: &str) -> Option<&JsonSchema> {
        self.schemas.get(id)
    }

    pub fn ids(&self) -> impl Iterator<Item = &String> {
        self.schemas.keys()
    }

    pub fn referencing_ids(&self, target_id: &str) -> Vec<String> {
        self.schemas
            .iter()
            .filter(|(id, schema)| {
                if id.as_str() == target_id {
                    return false;
                }
                let mut refs = Vec::new();
                collect_schema_refs(schema, &mut refs);
                refs.iter().any(|path| path == target_id)
            })
            .map(|(id, _)| id.clone())
            .collect()
    }
}

/// Expands `$ref` nodes to the referenced DataModel schema with cycle and depth protection.
pub fn resolve_json_schema(
    schema: &JsonSchema,
    catalog: &DataModelCatalog,
) -> Result<JsonSchema, AppError> {
    let mut visiting = BTreeSet::new();
    let mut cache = BTreeMap::new();
    resolve_inner(schema, catalog, &mut visiting, &mut cache, 1)
}

pub fn resolve_datamodel_schema(
    model: &DataModelV2,
    catalog: &DataModelCatalog,
) -> Result<JsonSchema, AppError> {
    resolve_json_schema(&model.schema, catalog)
}

pub fn validate_catalog_refs(catalog: &DataModelCatalog) -> Result<(), AppError> {
    for id in catalog.ids() {
        let schema = catalog.get(id).expect("catalog id");
        resolve_json_schema(schema, catalog)?;
    }
    Ok(())
}

fn resolve_inner(
    schema: &JsonSchema,
    catalog: &DataModelCatalog,
    visiting: &mut BTreeSet<String>,
    cache: &mut BTreeMap<String, JsonSchema>,
    depth: usize,
) -> Result<JsonSchema, AppError> {
    if depth > MAX_SCHEMA_DEPTH {
        return Err(AppError::storage(
            "JSON Schema $ref expansion exceeds the maximum depth",
        ));
    }
    match schema {
        JsonSchema::Ref_ { path } => {
            if !is_safe_datamodel_id(path) {
                return Err(AppError::storage("JSON Schema $ref is not a DataModel id"));
            }
            if let Some(cached) = cache.get(path) {
                return Ok(cached.clone());
            }
            if !visiting.insert(path.clone()) {
                return Err(AppError::storage("Cyclic JSON Schema $ref detected"));
            }
            let target = catalog
                .get(path)
                .ok_or_else(|| AppError::storage("JSON Schema $ref target was not found"))?;
            let resolved = resolve_inner(target, catalog, visiting, cache, depth + 1)?;
            visiting.remove(path);
            cache.insert(path.clone(), resolved.clone());
            Ok(resolved)
        }
        JsonSchema::Array_ {
            items,
            min_items,
            max_items,
        } => Ok(JsonSchema::Array_ {
            items: Box::new(resolve_inner(items, catalog, visiting, cache, depth + 1)?),
            min_items: *min_items,
            max_items: *max_items,
        }),
        JsonSchema::Object_ {
            properties,
            required,
            additional_properties,
        } => {
            let mut resolved_properties = Vec::with_capacity(properties.len());
            for property in properties {
                let mut resolved = property.clone();
                resolved.schema =
                    resolve_inner(&property.schema, catalog, visiting, cache, depth + 1)?;
                resolved_properties.push(resolved);
            }
            Ok(JsonSchema::Object_ {
                properties: resolved_properties,
                required: required.clone(),
                additional_properties: *additional_properties,
            })
        }
        JsonSchema::OneOf { variants } => {
            let mut resolved = Vec::with_capacity(variants.len());
            for variant in variants {
                resolved.push(resolve_inner(variant, catalog, visiting, cache, depth + 1)?);
            }
            Ok(JsonSchema::OneOf { variants: resolved })
        }
        JsonSchema::AllOf { all_of } => {
            let mut resolved = Vec::with_capacity(all_of.len());
            for item in all_of {
                resolved.push(resolve_inner(item, catalog, visiting, cache, depth + 1)?);
            }
            Ok(JsonSchema::AllOf { all_of: resolved })
        }
        other => Ok(other.clone()),
    }
}
