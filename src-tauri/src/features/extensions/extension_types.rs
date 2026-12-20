use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug)]
pub struct Extensions {
    pub directory: PathBuf,
    pub loaded: Vec<LoadedExtension>,
}

#[derive(Debug)]
pub struct LoadedExtension {
    pub directory: PathBuf,
    pub manifest: ExtensionManifest,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExtensionManifest {
    pub id: String,
    pub name: String,
    pub author: String,
    pub version: String,
    pub description: Option<String>,
    pub manifest_version: u32,
    pub lsp: Option<LanguageServer>,

    #[serde(default)]
    pub languages: Vec<Language>,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LanguageServer {
    pub path: PathBuf,
    pub command: String,

    #[serde(default)]
    pub args: Vec<String>,

    pub transport: String,
    pub initialization_options: Option<serde_json::Value>,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct Language {
    pub id: String,
    pub name: String,

    #[serde(default)]
    pub extensions: Vec<String>,

    #[serde(default)]
    pub filenames: Vec<String>,
    pub grammar: Option<Grammar>,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct Grammar {
    pub scope: String,
    pub path: PathBuf,
}
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExtensionLanguage {
    pub id: String,
    pub name: String,
    pub extensions: Vec<String>,
    pub filenames: Vec<String>,
    pub grammar: Option<serde_json::Value>,
    pub has_server: bool,
}
