import * as monaco from "monaco-editor";
import EditorWorker from "monaco-editor/editor/editor.worker?worker";
import JsonWorker from "monaco-editor/language/json/json.worker?worker";
import HtmlWorker from "monaco-editor/language/html/html.worker?worker";
import CssWorker from "monaco-editor/language/css/css.worker?worker";
import { shikiToMonaco } from "@shikijs/monaco";
import { invoke } from "@tauri-apps/api/core";
import { createHighlighter, type BundledLanguage, type LanguageRegistration } from "shiki";
import definitions from "./language-definitions.json";
import LSPIntegration from "../lsp";

interface LanguageDefinition {
  id: string;
  grammar: BundledLanguage;
  extensions?: string[];
  filenames?: string[];
}

interface ExtensionLanguage {
  id: string;
  name: string;
  extensions: string[];
  filenames: string[];
  grammar: LanguageRegistration | null;
  hasServer: boolean;
}

const bundled = definitions as LanguageDefinition[];
let languages: (LanguageDefinition | ExtensionLanguage)[] = bundled;
let extensions: { extension: string; id: string }[] = [];
let lspIntegration: LSPIntegration;

self.MonacoEnvironment = {
  getWorker(_moduleId, label) {
    if (label === "json") return new JsonWorker();
    if (label === "html" || label === "handlebars" || label === "razor") return new HtmlWorker();
    if (label === "css" || label === "scss" || label === "less") return new CssWorker();
    return new EditorWorker();
  },
};

const highlightingReady = (async () => {
  const contributed = await invoke<ExtensionLanguage[]>("extension_languages")
    .catch((error) => {
      console.error("Could not load extension languages", error);
      return [];
    });

  languages = [...contributed, ...bundled];
  extensions = languages
    .flatMap((language) =>
      (language.extensions ?? []).map((extension) => ({
        extension: extension.toLowerCase(),
        id: language.id,
      })),
    )
    .sort((a, b) => b.extension.length - a.extension.length);

  // Project language services are provided by the extension host.
  monaco.typescript.typescriptDefaults.setModeConfiguration({});
  monaco.typescript.javascriptDefaults.setModeConfiguration({});

  const registered = new Set(
    monaco.languages.getLanguages().map((language) => language.id),
  );

  for (const language of languages) {
    if ("name" in language || !registered.has(language.id)) {
      monaco.languages.register({
        id: language.id,
        extensions: language.extensions,
        filenames: language.filenames,
        aliases: "name" in language ? [language.name] : undefined,
      });

      registered.add(language.id);
    }
  }

  const grammars = new Map<string, LanguageRegistration>();
  for (const { id, grammar } of contributed) {
    if (grammar && !grammars.has(id)) grammars.set(id, grammar);
  }

  const highlighter = await createHighlighter({
    themes: ["vitesse-dark", "vitesse-light"],
    langs: bundled
      .filter((language) => !grammars.has(language.id))
      .map((language) => language.grammar),
  });

  for (const grammar of grammars.values()) {
    try {
      await highlighter.loadLanguage(grammar);
    } catch (error) {
      console.error("Could not register grammar", grammar.name, error);
      const fallback = bundled.find(({ id }) => id === grammar.name);
      if (fallback) await highlighter.loadLanguage(fallback.grammar);
    }
  }

  shikiToMonaco(highlighter, monaco);

  lspIntegration = new LSPIntegration(
    monaco,
    contributed
      .filter((language) => language.hasServer)
      .map((language) => language.id),
  );
})();

function getLanguage(path: string): string {
  const filename = path.split(/[\\/]/).pop()?.toLowerCase() ?? "";

  const exact = languages.find((language) =>
    language.filenames?.some((name) => name.toLowerCase() === filename),
  );

  if (exact) return exact.id;

  return (
    extensions.find(({ extension }) => filename.endsWith(extension))?.id ??
    "plaintext"
  );
}

export { monaco, highlightingReady, getLanguage, lspIntegration };
