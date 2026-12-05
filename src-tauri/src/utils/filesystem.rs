use crate::utils::{DirectoryEntry, FileEntry};
use ignore::{overrides::OverrideBuilder, WalkBuilder};
use regex::{Regex, RegexBuilder};
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, fs, io::ErrorKind, path::PathBuf};

#[tauri::command]
pub fn read_directory(path: String) -> Result<Vec<DirectoryEntry>, String> {
    let directory = fs::read_dir(&path).map_err(|error| error.to_string())?;

    let mut entries = Vec::new();

    for entry in directory {
        let entry = entry.map_err(|error| error.to_string())?;

        let file_type = entry.file_type().map_err(|error| error.to_string())?;

        entries.push(DirectoryEntry {
            name: entry.file_name().to_string_lossy().into_owned(),
            path: entry.path().to_string_lossy().into_owned(),
            is_directory: file_type.is_dir(),
        });
    }

    // Folders first, then alphabetical order.
    entries.sort_by(|a, b| {
        b.is_directory
            .cmp(&a.is_directory)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });

    Ok(entries)
}

#[tauri::command]
pub fn read_file(path: String) -> Result<FileEntry, String> {
    let file: String = fs::read_to_string(&path).map_err(|error| error.to_string())?;

    Ok(FileEntry {
        name: String::from("name"),
        path,
        content: file,
    })
}

#[tauri::command]
pub fn write_file(path: String, content: String) -> Result<(), String> {
    std::fs::write(&path, &content).map_err(|error: std::io::Error| error.to_string())?;
    Ok(())
}

#[tauri::command]
pub fn create_file(path: String) -> Result<(), String> {
    std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)
        .map_err(|error| error.to_string())?;

    Ok(())
}

#[tauri::command]
pub fn create_directory(path: String) -> Result<(), String> {
    fs::create_dir(&path).map_err(|error| error.to_string())
}

#[tauri::command]
pub fn delete_filedir(path: String) -> Result<(), String> {
 
    let metadata: fs::Metadata =
        fs::metadata(&path).map_err(|error: std::io::Error| error.to_string())?;
    if metadata.is_dir() {
        fs::remove_dir_all(&path).map_err(|error: std::io::Error| error.to_string())?;
        return Ok(());
    };

    fs::remove_file(&path).map_err(|error: std::io::Error| error.to_string())?;

    Ok(())
}

#[tauri::command]
pub fn move_entry(old_path: String, new_path: String) -> Result<(), String> {
    let source = PathBuf::from(&old_path);
    let destination = PathBuf::from(&new_path);

    let source_metadata =
        fs::symlink_metadata(&source).map_err(|error| format!("Cannot access source: {error}"))?;

    let destination_parent = destination
        .parent()
        .ok_or("Destination has no parent directory")?;

    let canonical_parent = fs::canonicalize(destination_parent)
        .map_err(|error| format!("Cannot access destination folder: {error}"))?;

    if !canonical_parent.is_dir() {
        return Err("Destination parent is not a directory".into());
    }

    // Check directories using resolved paths so aliases such as ".."
    // cannot bypass the descendant check.
    if source_metadata.is_dir() {
        let canonical_source = fs::canonicalize(&source)
            .map_err(|error| format!("Cannot resolve source folder: {error}"))?;

        if canonical_parent.starts_with(&canonical_source) {
            return Err("Cannot move a directory into itself or its descendants".into());
        }
    }

    // Reject existing files, directories, and dangling symbolic links.
    match fs::symlink_metadata(&destination) {
        Ok(_) => {
            return Err("An entry already exists at the destination".into());
        }
        Err(error) if error.kind() == ErrorKind::NotFound => {}
        Err(error) => {
            return Err(format!("Cannot access destination: {error}"));
        }
    }

    fs::rename(&source, &destination).map_err(|error| format!("Could not move entry: {error}"))?;

    Ok(())
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchOptions {
    query: String,
    replacement: String,
    match_case: bool,
    whole_word: bool,
    regex: bool,
    preserve_case: bool,
    include: String,
    exclude: String,
    open_editors_only: bool,
    use_ignore_files: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LineMatch {
    start_line_number: usize,
    start_column: usize,
    end_line_number: usize,
    end_column: usize,
    line_text: String,
    replacement: String,
}

#[tauri::command]
pub async fn search_in_files(
    workspace_root: String,
    open_files: HashMap<PathBuf, Option<String>>,
    options: SearchOptions,
) -> Result<Vec<(PathBuf, Vec<LineMatch>)>, String> {
    if options.query.is_empty() {
        return Ok(Vec::new());
    }

    let mut pattern = if options.regex {
        options.query
    } else {
        regex::escape(&options.query)
    };
    if options.whole_word {
        pattern = format!(r"\b(?:{pattern})\b");
    }
    let matcher = RegexBuilder::new(&pattern)
        .case_insensitive(!options.match_case)
        .build()
        .map_err(|error| format!("Invalid search pattern: {error}"))?;

    let mut includes = OverrideBuilder::new(&workspace_root);
    let mut excludes = OverrideBuilder::new(&workspace_root);
    for (builder, patterns, prefix) in [
        (&mut includes, &options.include, ""),
        (&mut excludes, &options.exclude, "!"),
    ] {
        for glob in patterns
            .split(',')
            .map(str::trim)
            .filter(|glob| !glob.is_empty())
        {
            builder
                .add(&format!("{prefix}{glob}"))
                .map_err(|error| error.to_string())?;
        }
    }

    let includes = includes.build().map_err(|error| error.to_string())?;
    excludes.add("!.git").map_err(|error| error.to_string())?;
    let walker = WalkBuilder::new(&workspace_root)
        .standard_filters(options.use_ignore_files)
        .hidden(false)
        .require_git(false)
        .overrides(excludes.build().map_err(|error| error.to_string())?)
        .sort_by_file_path(|a, b| a.cmp(b))
        .build();

    let line_break = Regex::new(r"\r\n|\r|\n").unwrap();
    let mut results = Vec::new();
    for entry in walker {
        let Ok(entry) = entry else { continue };
        if !entry.file_type().is_some_and(|kind| kind.is_file()) {
            continue;
        }
        let path = entry.into_path();
        if includes.matched(&path, false).is_ignore() {
            continue;
        }
        let open_file = open_files.get_key_value(&path);
        if options.open_editors_only && open_file.is_none() {
            continue;
        }
        let disk_text;
        let content = match open_file.and_then(|(_, content)| content.as_deref()) {
            Some(content) => content,
            None => {
                let Ok(content) = fs::read_to_string(&path) else {
                    continue;
                };
                disk_text = content;
                &disk_text
            }
        };
        if content.contains('\0') {
            continue;
        }

        let mut matches = Vec::new();
        for (index, line) in line_break.split(content).enumerate() {
            let line_number = index + 1;
            let mut end = 0;
            let mut end_column = 1;
            for captures in matcher.captures_iter(line) {
                let found = captures.get(0).unwrap();
                let start_column = end_column + line[end..found.start()].encode_utf16().count();
                end = found.end();
                end_column = start_column + found.as_str().encode_utf16().count();
                let mut replacement = String::new();
                if options.regex {
                    captures.expand(&options.replacement, &mut replacement);
                } else {
                    replacement.push_str(&options.replacement);
                }
                if options.preserve_case {
                    replacement = preserve_case(found.as_str(), replacement);
                }
                matches.push(LineMatch {
                    start_line_number: line_number,
                    start_column,
                    end_line_number: line_number,
                    end_column,
                    line_text: line.to_owned(),
                    replacement,
                });
            }
        }

        if !matches.is_empty() {
            results.push((open_file.map_or(path, |(path, _)| path.clone()), matches));
        }
    }
    Ok(results)
}

fn preserve_case(original: &str, replacement: String) -> String {
    let has_upper = original.chars().any(char::is_uppercase);
    let has_lower = original.chars().any(char::is_lowercase);
    match (has_upper, has_lower) {
        (true, false) => replacement.to_uppercase(),
        (false, true) => replacement.to_lowercase(),
        (true, true) if original.chars().next().is_some_and(char::is_uppercase) => {
            let mut chars = replacement.chars();
            match chars.next() {
                Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
                None => replacement,
            }
        }
        _ => replacement,
    }
}

