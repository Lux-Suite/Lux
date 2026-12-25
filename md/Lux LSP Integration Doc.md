Lux LSP Integration document

GIT now functional, LSP time

Files which will be effected:
"src/features/monaco/index.ts" Monaco and shiki setup.
"src/features/monaco/typescript.ts" TSserver integration and management, extends monaco events and handles tauri emits to TS service.
"src/components/workspace/EditorPanel.vue" The actual editor, calls TSserver connect, i need to implement a few additional event handlers.
"src-tauri/features/typescript.rs" Handles TSserver process managemenet aswell as passing commands back and forth between the front end and backend.

useful documentation:
- [Language Server Protocol](https://microsoft.github.io/language-server-protocol/)
- [Monaco Editor API](https://microsoft.github.io/monaco-editor/docs.html#modules/editor.html)
- [Rust — lsp-types](https://docs.rs/lsp-types/latest/lsp_types/)
- [Monaco <-> LSP typeconversions](https://github.com/remcohaszing/monaco-languageserver-types#api)

Thoughts log:

12/2/26: From my reserach im unable to find a suitable package to integrate monaco with LSP without a ton of additional bloat and "vs-code" libraries which i simply dont wish to use,
im currently looking into writing my own implementation which idealt will keep as much business logic as possible in rust, and herely use TS as a bridge between monaco and my rust code.

12/3/26: ive located some libraries which could be of help in implementing LSP into Lux, 2 for type definitions in both TS and Rust, and one to help with the conversion between LSP and Monaco types
aswell as grabbed the documentation for both Monaco and LSP to reference in planning my impl.

12/5/25: Prior to beginning proper work on the LSP integration ive restructured the project a bit to make more sense. 
im now documenting how the TS integrations hooks and events are currentl wired up to reuse as much as possible in the new integration.

12/6/26: Got everything figured out and documented elsewhere, starting implementation of the LSPIntegration class, language service connection will be moved from EditorPanel.vue to the class.
all listeners will be reimplemented and transport will be setup tonight, simply documenting my thoughts as of currently to not lose track. 

12/11/26: The typescript end of the LSP integration is now finished, time tomove into the rust backend.

Communication docs:

tauri commands: 
 LSPChannelSetup: Takes in a tauri channel for the LSP to send messages to the front end

milestones: 

- [X] Set up LSPIntegration class and pass in Monaco, initializing it from Monaco setup.
- [X] Move document tracking into the class, watching models open, change, and close without calls from the editor component.
- [X] Track model listeners to allow easy clean up when models close or the integration is disposed.
- [X] Get Rust launching a server and handling LSP messages, including initialization.
- [X] Connect the document hooks to Rust so the server receives open files and their edits.
- [X] Get diagnostics and hover working with the Monaco/LSP conversions, then add completions.
- [X] Hook up successful saves and server cleanup, then remove the old TS integration calls once the replacement works.

last edit: 12/24/26

LSP integration is complete.