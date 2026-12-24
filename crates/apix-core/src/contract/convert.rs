//! Shared domain/contract conversion helpers.

use super::*;
use crate::domain;

impl From<domain::BodyKind> for BodyKind {
    fn from(value: domain::BodyKind) -> Self {
        match value {
            domain::BodyKind::None => Self::None,
            domain::BodyKind::Json => Self::Json,
            domain::BodyKind::Raw => Self::Raw,
            domain::BodyKind::FormUrlEncoded => Self::FormUrlEncoded,
            domain::BodyKind::Xml => Self::Xml,
            domain::BodyKind::Binary => Self::Binary,
            domain::BodyKind::Graphql => Self::Graphql,
            domain::BodyKind::FormData => Self::FormData,
        }
    }
}

impl From<BodyKind> for domain::BodyKind {
    fn from(value: BodyKind) -> Self {
        match value {
            BodyKind::None => Self::None,
            BodyKind::Json => Self::Json,
            BodyKind::Raw => Self::Raw,
            BodyKind::FormUrlEncoded => Self::FormUrlEncoded,
            BodyKind::Xml => Self::Xml,
            BodyKind::Binary => Self::Binary,
            BodyKind::Graphql => Self::Graphql,
            BodyKind::FormData => Self::FormData,
        }
    }
}

impl From<domain::MultipartFieldKind> for MultipartFieldKind {
    fn from(value: domain::MultipartFieldKind) -> Self {
        match value {
            domain::MultipartFieldKind::Text => Self::Text,
            domain::MultipartFieldKind::File => Self::File,
        }
    }
}

impl From<MultipartFieldKind> for domain::MultipartFieldKind {
    fn from(value: MultipartFieldKind) -> Self {
        match value {
            MultipartFieldKind::Text => Self::Text,
            MultipartFieldKind::File => Self::File,
        }
    }
}

impl From<domain::MultipartField> for MultipartField {
    fn from(value: domain::MultipartField) -> Self {
        Self {
            key: value.key,
            kind: value.kind.into(),
            value: value.value,
            file_name: value.file_name,
            content_type: value.content_type,
            enabled: value.enabled,
        }
    }
}

impl From<MultipartField> for domain::MultipartField {
    fn from(value: MultipartField) -> Self {
        Self {
            key: value.key,
            kind: value.kind.into(),
            value: value.value,
            file_name: value.file_name,
            content_type: value.content_type,
            enabled: value.enabled,
        }
    }
}
