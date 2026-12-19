import { Channel, invoke } from "@tauri-apps/api/core";
import {
  fromPosition,
  toHover,
  fromCompletionContext,
  toCompletionItem,
  toCompletionList,
  toMarkerData,
} from "monaco-languageserver-types";
import type * as MonacoAPI from "monaco-editor";
import type { LSPChannelProtocol } from "./types";
import type {
  HoverParams,
  Hover as LSPHover,
  CompletionItem as LSPCompletionItem,
  CompletionList as LSPCompletionList,
  CompletionParams,
  DidChangeTextDocumentParams,
} from "vscode-languageserver-protocol";

interface CompletionResponse {
  serverId: string;
  result: LSPCompletionList | LSPCompletionItem[] | null;
}

export default class LSPIntegration {
  private readonly monaco: typeof import("monaco-editor");
  private documents = new Map<string, MonacoAPI.IDisposable>();
  private disposables: MonacoAPI.IDisposable[] = [];
  private channel: Channel<LSPChannelProtocol>;
  private connectionReady: Promise<void>;
  private documentQueue: Promise<void> = Promise.resolve();
  private completionSources = new WeakMap<
    MonacoAPI.languages.CompletionItem,
    {
      serverId: string;
      original: LSPCompletionItem;
      model: MonacoAPI.editor.ITextModel;
      version: number;
      options: Parameters<typeof toCompletionItem>[1];
    }
  >();

  private readonly selector: string[];

  constructor(monaco: typeof import("monaco-editor"), selector: string[]) {
    this.selector = selector;
    this.monaco = monaco;
    this.channel = new Channel<LSPChannelProtocol>();

    this.disposables.push(
      this.monaco.editor.onDidCreateModel((model) => this.trackModel(model)),
      this.monaco.editor.onWillDisposeModel((model) =>
        this.untrackModel(model),
      ),
      this.monaco.languages.registerHoverProvider(this.selector, {
        provideHover: (model, position, token) =>
          this.handleHover(model, position, token),
      }),
      this.monaco.languages.registerCompletionItemProvider(this.selector, {
        triggerCharacters: [".", '"', "'", "/", "@"],
        provideCompletionItems: (model, position, context, token) =>
          this.handleProvideCompletion(model, position, context, token),
        resolveCompletionItem: (item, token) =>
          this.handleResolveCompletion(item, token),
      }),
    );

    this.monaco.editor.getModels().forEach((model) => {
      this.trackModel(model);
    });

    this.channel.onmessage = (message) => this.handleReceive(message);

    this.connectionReady = invoke<void>("lsp_channelsetup", {
      output: this.channel,
    });
  }

  /**
   * Tauri channel listener, handles incoming LSP messages.
   */
  private handleReceive(message: LSPChannelProtocol): void {
    // Separate marker ownership for each server.
    const owner = `lux-lsp:${message.serverId}`;

    try {
      switch (message.event) {
        case "diagnostics": {
          const { uri, version, diagnostics } = message.data;
          const model = this.monaco.editor.getModel(this.monaco.Uri.parse(uri));

          if (!model || model.isDisposed()) return;

          // Ignore results for a different document version.
          if (version !== undefined && version !== model.getVersionId()) return;

          const markers = diagnostics.map((diagnostic) =>
            toMarkerData(diagnostic),
          );

          // An empty array also clears previous diagnostics.
          this.monaco.editor.setModelMarkers(model, owner, markers);
          break;
        }

        case "status": {
          const { state, message: description } = message.data;

          if (state === "failed") {
            console.error(
              `LSP server ${message.serverId} failed:`,
              description ?? "No details provided",
            );
          } else {
            console.log(
              `LSP server ${message.serverId}: ${state}`,
              description ?? "",
            );
          }

          // Remove stale diagnostics when their server stops.
          if (state === "stopped" || state === "failed") {
            for (const model of this.monaco.editor.getModels()) {
              this.monaco.editor.setModelMarkers(model, owner, []);
            }
          }

          break;
        }
      }
    } catch (error) {
      console.error("Failed to handle LSP channel message:", message, error);
    }
  }

  /**
   * Processes model changes and dispatches them to the backend.
   */
  private handleModelChange(
    model: MonacoAPI.editor.ITextModel,
    event?: MonacoAPI.editor.IModelContentChangedEvent,
  ): void {
    if (model.isDisposed()) return;

    // Capture now, before waiting—these values describe this specific edit.
    const params: DidChangeTextDocumentParams = {
      textDocument: {
        uri: model.uri.toString(),
        version: event?.versionId ?? model.getVersionId(),
      },
      contentChanges: [{ text: model.getValue() }],
    };

    this.documentQueue = this.documentQueue
      .then(async () => {
        await this.connectionReady;

        await invoke<void>("lsp_document_change", {
          params,
        });
      })
      .catch((error) => {
        console.error("LSP document synchronization failed:", error);
      });
  }

  /**
   * Convert the Monaco hover event to LSP compatible data and handle invoke
   */
  private async handleHover(
    model: MonacoAPI.editor.ITextModel,
    position: MonacoAPI.Position,
    token: MonacoAPI.CancellationToken,
  ): Promise<MonacoAPI.languages.Hover | undefined> {
    await this.documentQueue;
    await this.connectionReady;
    const version = model.getVersionId();

    try {
      const params: HoverParams = {
        textDocument: { uri: model.uri.toString() },
        position: fromPosition(position),
      };

      const result = await invoke<LSPHover | null>("lsp_hover", { params });

      if (result === null) return;
      if (token.isCancellationRequested) return;
      if (model.isDisposed()) return;
      if (model.getVersionId() !== version) return;

      return toHover(result);
    } catch (err) {
      if (!token.isCancellationRequested) {
        console.error("LSP hover failed:", err);
      }
      return undefined;
    }
  }

  /**
   * Request completion suggestions and convert them for Monaco.
   */
  private async handleProvideCompletion(
    model: MonacoAPI.editor.ITextModel,
    position: MonacoAPI.Position,
    context: MonacoAPI.languages.CompletionContext,
    token: MonacoAPI.CancellationToken,
  ): Promise<MonacoAPI.languages.CompletionList | undefined> {
    if (token.isCancellationRequested || model.isDisposed()) return;

    const version = model.getVersionId();
    const word = model.getWordUntilPosition(position);

    const range: MonacoAPI.IRange = {
      startLineNumber: position.lineNumber,
      startColumn: word.startColumn,
      endLineNumber: position.lineNumber,
      endColumn: word.endColumn,
    };

    const params: CompletionParams = {
      textDocument: { uri: model.uri.toString() },
      position: fromPosition(position),
      context: fromCompletionContext(context),
    };

    try {
      await this.documentQueue;
      await this.connectionReady;

      if (token.isCancellationRequested || model.isDisposed()) return;
      if (model.getVersionId() !== version) return;

      const response = await invoke<CompletionResponse>("lsp_completion", {
        params,
      });

      if (token.isCancellationRequested || model.isDisposed()) return;
      if (model.getVersionId() !== version) return;
      if (response.result === null) return;

      // LSP permits either an array or a completion-list object.
      const list: LSPCompletionList = Array.isArray(response.result)
        ? { isIncomplete: false, items: response.result }
        : response.result;

      const converted = toCompletionList(list, { range });

      converted.suggestions.forEach(
        (suggestion: MonacoAPI.languages.CompletionItem, index: number) => {
          const original = list.items[index];
          if (!original) return;

          this.completionSources.set(suggestion, {
            serverId: response.serverId,
            original: {
              ...original,
              data:
                original.data === undefined
                  ? list.itemDefaults?.data
                  : original.data,
            },
            model,
            version,
            options: {
              range: suggestion.range,
              itemDefaults: list.itemDefaults,
            },
          });
        },
      );

      return converted;
    } catch (error) {
      if (!token.isCancellationRequested) {
        console.error("LSP completion failed:", error);
      }
      return undefined;
    }
  }

  /**
   * Fetch additional information for a completion suggestion.
   */
  private async handleResolveCompletion(
    item: MonacoAPI.languages.CompletionItem,
    token: MonacoAPI.CancellationToken,
  ): Promise<MonacoAPI.languages.CompletionItem> {
    const source = this.completionSources.get(item);

    if (!source || token.isCancellationRequested) return item;
    if (source.model.isDisposed()) return item;
    if (source.model.getVersionId() !== source.version) return item;

    try {
      await this.connectionReady;

      if (token.isCancellationRequested || source.model.isDisposed())
        return item;
      if (source.model.getVersionId() !== source.version) return item;

      const resolved = await invoke<LSPCompletionItem>(
        "lsp_resolve_completion",
        {
          serverId: source.serverId,
          item: source.original,
        },
      );

      if (token.isCancellationRequested || source.model.isDisposed())
        return item;
      if (source.model.getVersionId() !== source.version) return item;

      Object.assign(item, toCompletionItem(resolved, source.options));
      source.original = resolved;

      return item;
    } catch (error) {
      if (!token.isCancellationRequested) {
        console.error("LSP completion resolution failed:", error);
      }
      return item;
    }
  }

  /**
   * Initalize model change listener and add to documents map
   */
  private trackModel(model: MonacoAPI.editor.ITextModel): void {
    const key = model.uri.toString();
    if (model.uri.scheme !== "file") return;
    if (!this.selector.includes(model.getLanguageId())) return;
    if (this.documents.has(key)) return;
    this.handleModelChange(model);

    const listener = model.onDidChangeContent((event) => {
      this.handleModelChange(model, event);
    });
    console.log("Tracking model:", key);
    this.documents.set(key, listener);
  }

  /**
   * Dispose of model listener and remove from documents map, usually when doc is closed.
   */
  private untrackModel(model: MonacoAPI.editor.ITextModel): void {
    const key = model.uri.toString();
    if (!this.documents.has(key)) return;

    this.documentQueue = this.documentQueue
      .then(() => invoke<void>("lsp_document_close", { uri: key }))
      .catch((error) => {
        console.error("LSP document close failed:", error);
      });

    this.documents.get(key)?.dispose();
    this.documents.delete(key);
  }

  /**
   * Dispose of all monaco disposables during integration shutdown
   */
  public dispose(): void {
    for (const disposable of this.disposables) {
      disposable.dispose();
    }
    this.disposables = [];

    for (const listener of this.documents.values()) {
      listener.dispose();
    }
    this.documents.clear();
  }
}
