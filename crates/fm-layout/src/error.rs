use std::path::PathBuf;

/// Everything that can go wrong while loading or querying layouts.
#[derive(Debug, thiserror::Error)]
pub enum LayoutError {
    #[error("cannot read {path}: {source}")]
    Io {
        path: PathBuf,
        source: std::io::Error,
    },

    #[error("{name}: invalid JSON: {source}")]
    Json {
        name: String,
        source: serde_json::Error,
    },

    #[error("no layout files (*.json) found in {0}")]
    Empty(String),

    #[error("module_version '{version}' is used by both '{first}' and '{second}'")]
    DuplicateVersion {
        version: String,
        first: String,
        second: String,
    },

    #[error("layout id '{id}' is defined twice ({first} and {second})")]
    DuplicateId {
        id: String,
        first: String,
        second: String,
    },

    #[error("layout '{id}' extends '{parent}', which does not exist")]
    MissingParent { id: String, parent: String },

    #[error("layout inheritance cycle: {chain}")]
    Cycle { chain: String },

    #[error("layout '{id}': {at}: {msg}")]
    Invalid { id: String, at: String, msg: String },

    #[error("layout '{id}' has no field {section}.{field}")]
    NoField {
        id: String,
        section: String,
        field: String,
    },

    #[error("layout '{id}' has no class offset '{name}'")]
    NoClassOffset { id: String, name: String },

    #[error("layout '{id}' has no abi entry '{name}'")]
    NoAbi { id: String, name: String },

    #[error("cannot parse module file version '{0}'")]
    BadVersion(String),
}

pub type Result<T> = std::result::Result<T, LayoutError>;
