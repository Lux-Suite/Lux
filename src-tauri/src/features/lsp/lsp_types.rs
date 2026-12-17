use lsp_types::PublishDiagnosticsParams;
use serde::Serialize;

#[derive(Clone, Serialize)]
pub struct ServerStatus {
    pub state: ServerState,

    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ServerState {
    Starting,
    Ready,
    Stopped,
    Failed,
}

#[derive(Clone, Serialize)]
#[serde(tag = "event", rename_all = "camelCase")]
pub enum LSPChannelProtocol {
    Diagnostics {
        #[serde(rename = "serverId")]
        server_id: String,
        data: PublishDiagnosticsParams,
    },
    Status {
        #[serde(rename = "serverId")]
        server_id: String,
        data: ServerStatus,
    },
}
