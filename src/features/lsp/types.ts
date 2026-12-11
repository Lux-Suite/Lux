import type { PublishDiagnosticsParams } from 'vscode-languageserver-protocol'

export type LSPChannelProtocol =
    | {
        event: 'diagnostics'
        serverId: string
        data: PublishDiagnosticsParams
    }
    | {
        event: 'status'
        serverId: string
        data: {
            state: 'starting' | 'ready' | 'stopped' | 'failed'
            message?: string
        }
    }