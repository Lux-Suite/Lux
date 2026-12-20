pub mod extension_types;

use std::{
    collections::HashSet,
    fs,
    path::{Path, PathBuf},
};
use tauri::Manager;

use self::extension_types::{ExtensionLanguage, ExtensionManifest, Extensions, LoadedExtension};
use crate::features::lsp::{Lsp, ServerConfig};


pub fn resolve_extensions_directory(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    #[cfg(debug_assertions)]
    if let Ok(path) = std::env::var("DEV_EXTENSIONS_DIR") {
        if !path.trim().is_empty() {
            return Ok(PathBuf::from(path));
        }
    }

    app.path()
        .app_data_dir()
        .map(|path| path.join("extensions"))
        .map_err(|error| error.to_string())
}

/// Read directory-based extensions and register their language servers.
pub fn load_extensions(app: &tauri::AppHandle, lsp: &Lsp) -> Result<Extensions, String> {
    let directory = resolve_extensions_directory(app)?;
    fs::create_dir_all(&directory).map_err(|error| error.to_string())?;

    let directory = dunce::canonicalize(directory)
        .map_err(|error| error.to_string())?;

    let entries = fs::read_dir(&directory)
        .map_err(|error| error.to_string())?;

    let mut directories = Vec::new();

    for entry in entries {
        let path = entry.map_err(|error| error.to_string())?.path();

        if path.is_dir() && path.join("manifest.json").is_file() {
            directories.push(path);
        }
    }

    directories.sort();

    let mut loaded = Vec::new();

    for path in directories {
        // One invalid extension should not stop the others from loading.
        match load_extension(&path, lsp, &loaded) {
            Ok(extension) => loaded.push(extension),
            Err(error) => {
                eprintln!("Could not load extension {}: {error}", path.display());
            }
        }
    }

    Ok(Extensions { directory, loaded })
}

/// Expand extension paths inside nested LSP initialization options.
fn expand_options(value: &mut serde_json::Value, expand: &impl Fn(&str) -> String) {
    use serde_json::Value;

    match value {
        Value::String(text) => *text = expand(text),
        Value::Array(items) => items.iter_mut().for_each(|item| expand_options(item, expand)),
        Value::Object(map) => map.values_mut().for_each(|item| expand_options(item, expand)),
        _ => {}
    }
}

/// Read a manifest and resolve its server startup configuration.
pub(super) fn load_extension(
    directory: &Path,
    lsp: &Lsp,
    loaded: &[LoadedExtension],
) -> Result<LoadedExtension, String> {
    let directory = dunce::canonicalize(directory)
        .map_err(|error| error.to_string())?;

    let content = fs::read_to_string(directory.join("manifest.json"))
        .map_err(|error| error.to_string())?;

    let mut manifest: ExtensionManifest = serde_json::from_str(&content)
        .map_err(|error| format!("Invalid manifest.json: {error}"))?;

    if manifest.manifest_version != 1 {
        return Err(format!(
            "Unsupported manifest version: {}",
            manifest.manifest_version,
        ));
    }

    if manifest.id.trim().is_empty() {
        return Err("Extension id cannot be empty".to_owned());
    }

    if loaded.iter().any(|extension| extension.manifest.id == manifest.id) {
        return Err(format!("Duplicate extension id: {}", manifest.id));
    }

    let mut language_ids = HashSet::new();
    for language in &mut manifest.languages {
        if language.id.trim().is_empty()
            || (language.extensions.is_empty() && language.filenames.is_empty())
        {
            return Err("Each language needs an id and extensions or filenames".to_owned());
        }
        if !language_ids.insert(&language.id) {
            return Err(format!("Duplicate language id: {}", language.id));
        }
        for filename in &language.filenames {
            if filename.trim().is_empty() || filename.contains(['/', '\\']) {
                return Err(format!("Invalid filename for {}", language.id));
            }
        }
        for extension in &mut language.extensions {
            let suffix = extension.trim().trim_start_matches('.');
            if suffix.is_empty() {
                return Err(format!("Invalid file extension for {}", language.id));
            }
            *extension = format!(".{}", suffix.to_lowercase());
        }
    }

    if let Some(server) = &manifest.lsp {
        if server.transport != "stdio" {
            return Err(format!("Unsupported LSP transport: {}", server.transport));
        }

        if server.command.trim().is_empty() {
            return Err("LSP startup command cannot be empty".to_owned());
        }

        if manifest.languages.is_empty() {
            return Err("An LSP extension must declare at least one language".to_owned());
        }

        let server_path = resolve_file(&directory, &server.path)?;
        let server_path = server_path.to_string_lossy();
        let extension_path = directory.to_string_lossy();

        let expand = |value: &str| {
            value
                .replace("${serverPath}", &server_path)
                .replace("${extensionPath}", &extension_path)
        };

        let command = expand(&server.command);

        // Bare commands such as node use PATH.
        // Explicit executable paths resolve relative to the extension.
        let command = if Path::new(&command).is_absolute()
            || command.contains('/')
            || command.contains('\\')
        {
            resolve_file(&directory, Path::new(&command))?
                .to_string_lossy()
                .into_owned()
        } else {
            command
        };

        let args: Vec<String> = server.args
            .iter()
            .map(|arg| expand(arg))
            .collect();

        let mut initialization_options = server.initialization_options.clone();
        if let Some(options) = &mut initialization_options {
            expand_options(options, &expand);
        }

        // All languages in this extension share one server process.
        for language in &manifest.languages {
            lsp.register_server(
                manifest.id.clone(),
                ServerConfig {
                    command: command.clone(),
                    args: args.clone(),
                    extensions: language.extensions.clone(),
                    filenames: language.filenames.iter().map(|name| name.to_lowercase()).collect(),
                    language_id: language.id.clone(),
                    initialization_options: initialization_options.clone(),
                },
            )?;
        }
    }

    Ok(LoadedExtension { directory, manifest })
}

/// Resolve a file relative to the extension directory.
fn resolve_file(directory: &Path, path: &Path) -> Result<PathBuf, String> {
    let path = directory.join(path);

    let path = dunce::canonicalize(&path).map_err(|error| {
        format!("Could not resolve {}: {error}", path.display())
    })?;

    if !path.is_file() {
        return Err(format!("Expected a file: {}", path.display()));
    }

    Ok(path)
}

/*
    To-DO:
    Resolve LXT packages

    Later:
    Init extension worker with bridge to front end
    Load extensions main file through startup command
    Show extension errors in an output tab
*/
fn read_grammar(directory: &Path, path: &Path) -> Result<serde_json::Value, String> {
    let file = resolve_file(directory, path)?;
    if !file.starts_with(directory) {
        return Err("Grammar must be inside the extension directory".into());
    }
    let data = fs::read(file).map_err(|e| e.to_string())?;
    let grammar: serde_json::Value = serde_json::from_slice(&data).map_err(|e| e.to_string())?;
    if !grammar["patterns"].is_array() {
        return Err("Expected a TextMate grammar with a patterns array".into());
    }
    Ok(grammar)
}

#[tauri::command]
pub fn extension_languages(state: tauri::State<'_, Extensions>) -> Vec<ExtensionLanguage> {
    let mut languages = Vec::new();
    for extension in &state.loaded {
        for language in &extension.manifest.languages {
            let grammar = language.grammar.as_ref().and_then(|spec| {
                match read_grammar(&extension.directory, &spec.path) {
                    Ok(mut grammar) => {
                        grammar["scopeName"] = spec.scope.clone().into();
                        grammar["name"] = language.id.clone().into();
                        Some(grammar)
                    }
                    Err(error) => {
                        eprintln!("Could not load grammar for {}: {error}", language.id);
                        None
                    }
                }
            });
            languages.push(ExtensionLanguage {
                id: language.id.clone(),
                name: language.name.clone(),
                extensions: language.extensions.clone(),
                filenames: language.filenames.clone(),
                grammar,
                has_server: extension.manifest.lsp.is_some(),
            });
        }
    }
    languages
}
