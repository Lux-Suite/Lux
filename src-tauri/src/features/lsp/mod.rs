mod lsp_types;

use std::{
    collections::{HashMap, HashSet},
    io::{BufRead, BufReader, Read, Write},
    path::PathBuf,
    process::{Child, ChildStdin, Command, Stdio},
    sync::{
        Arc, Mutex,
        atomic::{AtomicU64, Ordering},
        mpsc,
    },
    time::Duration,
};

use self::lsp_types::{ServerState, ServerStatus};
use ::lsp_types::{
    CompletionItem, CompletionParams, CompletionResponse, DidChangeTextDocumentParams,
    DidOpenTextDocumentParams, Hover, HoverParams, InitializeParams, InitializeResult,
    PublishDiagnosticsParams, TextDocumentItem,
};
use serde::{Serialize, de::DeserializeOwned};
use serde_json::{Value, json};
use tauri::{State, ipc::Channel};

pub use lsp_types::LSPChannelProtocol;

#[derive(Clone)]
pub struct ServerConfig {
    pub command: String,
    pub args: Vec<String>,
    pub extensions: Vec<String>,
    pub language_id: String,
    pub initialization_options: Option<Value>,
}

#[derive(Default)]
pub struct Lsp {
    workspace: Mutex<Option<PathBuf>>,
    channel: Mutex<Option<Channel<LSPChannelProtocol>>>,
    servers: Mutex<HashMap<String, Arc<Server>>>,
    config: Mutex<HashMap<String, ServerConfig>>,
}

impl Lsp {
    /// Called by extensions to connect a language to its server executable.
    pub fn register_server(&self, id: String, config: ServerConfig) -> Result<(), String> {
        self.config
            .lock()
            .map_err(|e| e.to_string())?
            .insert(id, config);
        Ok(())
    }

    pub fn shutdown(&self) {
        if let Ok(mut servers) = self.servers.lock() {
            for id in servers.keys() {
                if let Ok(channel) = self.channel.lock() {
                    if let Some(channel) = channel.as_ref() {
                        let _ = channel.send(LSPChannelProtocol::Status {
                            server_id: id.clone(),
                            data: ServerStatus {
                                state: ServerState::Stopped,
                                message: None,
                            },
                        });
                    }
                }
            }
            servers.clear();
        }
    }
}

struct Server {
    id: String,
    config: ServerConfig,
    child: Mutex<Child>,
    stdin: Mutex<ChildStdin>,
    pending: Arc<Mutex<HashMap<u64, mpsc::Sender<Value>>>>,
    next_id: AtomicU64,
    opened: Mutex<HashSet<String>>,
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = write_message(
            &mut self.stdin.get_mut().unwrap(),
            &json!({"jsonrpc":"2.0","method":"shutdown","id":0}),
        );
        let _ = write_message(
            &mut self.stdin.get_mut().unwrap(),
            &json!({"jsonrpc":"2.0","method":"exit"}),
        );
        let child = self.child.get_mut().unwrap();
        let _ = child.kill();
        let _ = child.wait();
    }
}

fn send_status(state: &Lsp, id: &str, status: ServerState, message: Option<String>) {
    if let Ok(channel) = state.channel.lock() {
        if let Some(channel) = channel.as_ref() {
            let _ = channel.send(LSPChannelProtocol::Status {
                server_id: id.to_string(),
                data: ServerStatus {
                    state: status,
                    message,
                },
            });
        }
    }
}

fn write_message(stdin: &mut ChildStdin, value: &Value) -> Result<(), String> {
    let body = serde_json::to_vec(value).map_err(|e| e.to_string())?;
    write!(stdin, "Content-Length: {}\r\n\r\n", body.len()).map_err(|e| e.to_string())?;
    stdin.write_all(&body).map_err(|e| e.to_string())?;
    stdin.flush().map_err(|e| e.to_string())
}

fn request<P: Serialize, R: DeserializeOwned>(
    server: &Server,
    method: &str,
    params: &P,
) -> Result<R, String> {
    let id = server.next_id.fetch_add(1, Ordering::Relaxed);
    let (tx, rx) = mpsc::channel();
    server
        .pending
        .lock()
        .map_err(|e| e.to_string())?
        .insert(id, tx);
    let mut stdin = server.stdin.lock().map_err(|e| e.to_string())?;
    let params = serde_json::to_value(params).map_err(|e| e.to_string())?;
    let sent = write_message(
        &mut *stdin,
        &json!({"jsonrpc":"2.0","id":id,"method":method,"params":params}),
    );
    if let Err(error) = sent {
        server.pending.lock().ok().map(|mut p| p.remove(&id));
        return Err(error);
    }
    let response = rx
        .recv_timeout(Duration::from_secs(12))
        .map_err(|_| format!("LSP request timed out: {method}"))?;
    if let Some(error) = response.get("error") {
        return Err(error.to_string());
    }
    serde_json::from_value(response.get("result").cloned().unwrap_or(Value::Null))
        .map_err(|e| format!("Invalid {method} response: {e}"))
}

fn notify<P: Serialize>(server: &Server, method: &str, params: &P) -> Result<(), String> {
    let mut stdin = server.stdin.lock().map_err(|e| e.to_string())?;
    let params = serde_json::to_value(params).map_err(|e| e.to_string())?;
    write_message(
        &mut *stdin,
        &json!({"jsonrpc":"2.0","method":method,"params":params}),
    )
}

fn spawn_server(
    id: String,
    root: PathBuf,
    config: ServerConfig,
    channel: Option<Channel<LSPChannelProtocol>>,
) -> Result<Arc<Server>, String> {
    let mut command = Command::new(&config.command);
    command
        .args(&config.args)
        .current_dir(&root)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000);
    }
    let mut child = command
        .spawn()
        .map_err(|e| format!("Could not launch {}: {e}", config.command))?;
    let stdin = child.stdin.take().ok_or("LSP server has no stdin")?;
    let stdout = child.stdout.take().ok_or("LSP server has no stdout")?;
    let pending = Arc::new(Mutex::new(HashMap::<u64, mpsc::Sender<Value>>::new()));
    let server = Arc::new(Server {
        id: id.clone(),
        config: config.clone(),
        child: Mutex::new(child),
        stdin: Mutex::new(stdin),
        pending: pending.clone(),
        next_id: AtomicU64::new(1),
        opened: Mutex::new(HashSet::new()),
    });
    let reader_pending = pending;
    std::thread::spawn(move || {
        let mut reader = BufReader::new(stdout);
        let channel: Option<Channel<LSPChannelProtocol>> = channel;
        loop {
            let mut length = None;
            let mut line = String::new();
            loop {
                line.clear();
                if reader.read_line(&mut line).unwrap_or(0) == 0 {
                    return;
                }
                if line == "\r\n" || line == "\n" {
                    break;
                }
                if let Some(value) = line.strip_prefix("Content-Length:") {
                    length = value.trim().parse::<usize>().ok();
                }
            }
            let Some(length) = length else { continue };
            let mut body = vec![0; length];
            if reader.read_exact(&mut body).is_err() {
                return;
            }
            let Ok(message) = serde_json::from_slice::<Value>(&body) else {
                continue;
            };
            if let Some(id) = message.get("id").and_then(Value::as_u64) {
                if let Some(tx) = reader_pending.lock().ok().and_then(|mut p| p.remove(&id)) {
                    let _ = tx.send(message);
                }
            } else if message.get("method").and_then(Value::as_str)
                == Some("textDocument/publishDiagnostics")
            {
                if let (Some(channel), Ok(data)) = (
                    channel.as_ref(),
                    serde_json::from_value::<PublishDiagnosticsParams>(message["params"].clone()),
                ) {
                    let _ = channel.send(LSPChannelProtocol::Diagnostics {
                        server_id: id.clone(),
                        data,
                    });
                }
            }
        }
    });
    let initialize_params: InitializeParams = serde_json::from_value(json!({
        "processId": std::process::id(),
        "rootUri": file_uri(&root),
        "capabilities": {
            "textDocument": {
                "hover": {"contentFormat": ["markdown", "plaintext"]},
                "completion": {"completionItem": {"snippetSupport": true}}
            }
        },
        "initializationOptions": config.initialization_options
    }))
    .map_err(|e| format!("Could not build LSP initialization parameters: {e}"))?;
    let _: InitializeResult = request(&server, "initialize", &initialize_params)?;
    notify(&server, "initialized", &json!({}))?;
    Ok(server)
}

fn encode_uri_path(path: &str) -> String {
    let mut encoded = String::new();
    for byte in path.bytes() {
        if byte.is_ascii_alphanumeric() || b"/-_.~:".contains(&byte) {
            encoded.push(byte as char);
        } else {
            encoded.push_str(&format!("%{byte:02X}"));
        }
    }
    encoded
}

fn file_uri(path: &PathBuf) -> String {
    let path = path.to_string_lossy().replace('\\', "/");
    #[cfg(windows)]
    let path = format!("/{path}");
    format!("file://{}", encode_uri_path(&path))
}

fn uri_path(uri: &str) -> Result<PathBuf, String> {
    let raw = uri
        .strip_prefix("file://")
        .ok_or_else(|| format!("Not a file URI: {uri}"))?;
    let mut bytes = Vec::with_capacity(raw.len());
    let raw = raw.as_bytes();
    let mut i = 0;
    while i < raw.len() {
        if raw[i] == b'%' && i + 2 < raw.len() {
            let hex = std::str::from_utf8(&raw[i + 1..i + 3]).map_err(|e| e.to_string())?;
            bytes.push(u8::from_str_radix(hex, 16).map_err(|e| e.to_string())?);
            i += 3;
        } else {
            bytes.push(raw[i]);
            i += 1;
        }
    }
    let mut path = String::from_utf8(bytes).map_err(|e| e.to_string())?;
    #[cfg(windows)]
    if path.starts_with('/') && path.as_bytes().get(2) == Some(&b':') {
        path.remove(0);
    }
    Ok(PathBuf::from(path))
}

fn server_for(state: &Lsp, uri: &str) -> Result<Option<Arc<Server>>, String> {
    let path = uri_path(uri)?;
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();
    let config = state
        .config
        .lock()
        .map_err(|e| e.to_string())?
        .iter()
        .find(|(_, c)| {
            c.extensions
                .iter()
                .any(|x| x.trim_start_matches('.').eq_ignore_ascii_case(&ext))
        })
        .map(|(k, v)| (k.clone(), v.clone()));
    let Some((id, config)) = config else {
        return Ok(None);
    };
    if let Some(server) = state
        .servers
        .lock()
        .map_err(|e| e.to_string())?
        .get(&id)
        .cloned()
    {
        return Ok(Some(server));
    }
    let root = state
        .workspace
        .lock()
        .map_err(|e| e.to_string())?
        .clone()
        .ok_or("No LSP workspace selected")?;
    send_status(state, &id, ServerState::Starting, None);
    match spawn_server(
        id.clone(),
        root,
        config,
        state.channel.lock().ok().and_then(|c| c.clone()),
    ) {
        Ok(server) => {
            state
                .servers
                .lock()
                .map_err(|e| e.to_string())?
                .insert(id.clone(), server.clone());
            send_status(state, &id, ServerState::Ready, None);
            Ok(Some(server))
        }
        Err(error) => {
            send_status(state, &id, ServerState::Failed, Some(error.clone()));
            Err(error)
        }
    }
}

#[tauri::command]
pub fn lsp_channelsetup(
    output: Channel<LSPChannelProtocol>,
    state: State<Lsp>,
) -> Result<(), String> {
    *state.channel.lock().map_err(|e| e.to_string())? = Some(output);
    Ok(())
}

#[tauri::command]
pub fn lsp_set_workspace(path: String, state: State<Lsp>) -> Result<(), String> {
    state.servers.lock().map_err(|e| e.to_string())?.clear();
    *state.workspace.lock().map_err(|e| e.to_string())? = Some(PathBuf::from(path));
    Ok(())
}

#[tauri::command]
pub fn lsp_document_change(
    params: DidChangeTextDocumentParams,
    state: State<Lsp>,
) -> Result<(), String> {
    let uri = params.text_document.uri.as_str().to_owned();
    let Some(server) = server_for(&state, &uri)? else {
        return Ok(());
    };
    let language = server.config.language_id.clone();
    let mut opened = server.opened.lock().map_err(|e| e.to_string())?;
    if opened.insert(uri.to_string()) {
        let text = params
            .content_changes
            .last()
            .map(|change| change.text.clone())
            .unwrap_or_default();
        let did_open = DidOpenTextDocumentParams {
            text_document: TextDocumentItem::new(
                params.text_document.uri.clone(),
                language,
                params.text_document.version,
                text,
            ),
        };
        notify(&server, "textDocument/didOpen", &did_open)?;
    } else {
        notify(&server, "textDocument/didChange", &params)?;
    }
    Ok(())
}

#[tauri::command]
pub fn lsp_hover(params: HoverParams, state: State<Lsp>) -> Result<Option<Hover>, String> {
    let uri = params
        .text_document_position_params
        .text_document
        .uri
        .as_str();
    Ok(match server_for(&state, uri)? {
        Some(server) => request(&server, "textDocument/hover", &params)?,
        None => None,
    })
}

#[derive(Serialize)]
pub struct CompletionResult {
    #[serde(rename = "serverId")]
    server_id: String,
    result: Option<CompletionResponse>,
}

#[tauri::command]
pub fn lsp_completion(
    params: CompletionParams,
    state: State<Lsp>,
) -> Result<CompletionResult, String> {
    let uri = params.text_document_position.text_document.uri.as_str();
    match server_for(&state, uri)? {
        Some(server) => Ok(CompletionResult {
            server_id: server.id.clone(),
            result: request(&server, "textDocument/completion", &params)?,
        }),
        None => Ok(CompletionResult {
            server_id: String::new(),
            result: None,
        }),
    }
}

#[tauri::command]
pub fn lsp_resolve_completion(
    server_id: String,
    item: CompletionItem,
    state: State<Lsp>,
) -> Result<CompletionItem, String> {
    let server = state
        .servers
        .lock()
        .map_err(|e| e.to_string())?
        .get(&server_id)
        .cloned()
        .ok_or("LSP server is not running")?;
    request(&server, "completionItem/resolve", &item)
}
