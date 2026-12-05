<script setup lang="ts">
import { computed, reactive, ref, shallowRef, watch } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { confirm } from '@tauri-apps/plugin-dialog'
import { monaco } from '../../../features/monaco'

const props = defineProps<{ projectPath: string; openPaths: string[] }>()
const emit = defineEmits<{ 'open-match': [path: string, range: monaco.IRange] }>()

type Match = monaco.IRange & { lineText: string; replacement: string }

const results = shallowRef<[string, Match[]][] | null>(null)
const matchCount = computed(() => results.value?.reduce((count, [, matches]) => count + matches.length, 0) ?? 0)
const busy = ref(false)
const error = ref('')
const status = ref('')
let revision = 0

const showReplace = ref(false)
const showFilters = ref(false)

const options = reactive({
  query: '',
  replacement: '',
  matchCase: false,
  wholeWord: false,
  regex: false,
  preserveCase: false,
  include: '',
  exclude: '',
  openEditorsOnly: false,
  useIgnoreFiles: true,
})

watch([options, () => props.projectPath, () => options.openEditorsOnly ? props.openPaths : null], () => {
  revision++
  results.value = null
  error.value = ''
  status.value = ''
}, { flush: 'sync' })

function findMatches() {
  const openFiles = Object.fromEntries(props.openPaths.map(path => [
    path,
    monaco.editor.getModel(monaco.Uri.file(path))?.getValue() ?? null,
  ]))
  return invoke<[string, Match[]][]>('search_in_files', {
    workspaceRoot: props.projectPath,
    openFiles,
    options: { ...options },
  })
}

async function search(replace = false) {
  if (!options.query || busy.value) return
  const startedAt = revision
  busy.value = true
  error.value = ''
  status.value = ''
  try {
    const matches = await findMatches()
    if (startedAt !== revision) return
    results.value = matches
    if (!replace || !matchCount.value) return
    const confirmed = await confirm(
      `Replace ${matchCount.value} matches across ${matches.length} files?`,
      { title: 'Replace all', kind: 'warning' },
    )
    if (!confirmed || startedAt !== revision) return

    let replaced = 0
    const failures: string[] = []
    for (const [path, fileMatches] of matches) {
      try {
        const uri = monaco.Uri.file(path)
        const model = monaco.editor.getModel(uri)
        if (model) {
          if (fileMatches.some(match =>
            model.getLineContent(match.startLineNumber) !== match.lineText,
          )) throw new Error('File changed during search')
          model.pushStackElement()
          model.pushEditOperations(null, fileMatches.map(match => ({
            range: match,
            text: match.replacement,
          })), () => null)
          model.pushStackElement()
        } else {
          const { content } = await invoke<{ content: string }>('read_file', { path })
          if (monaco.editor.getModel(uri)) throw new Error('File opened during replacement')
          const parts = content.split(/(\r\n|\r|\n)/)
          if (fileMatches.some(match =>
            parts[(match.startLineNumber - 1) * 2] !== match.lineText,
          )) throw new Error('File changed during search')
          for (const match of [...fileMatches].reverse()) {
            const index = (match.startLineNumber - 1) * 2
            const line = parts[index]!
            parts[index] = line.slice(0, match.startColumn - 1) +
              match.replacement + line.slice(match.endColumn - 1)
          }
          await invoke('write_file', { path, content: parts.join('') })
        }
        replaced += fileMatches.length
      } catch (cause) {
        failures.push(`${relativePath(path)}: ${cause instanceof Error ? cause.message : String(cause)}`)
      }
    }

    status.value = `Replaced ${replaced} matches.`
    error.value = failures.join('\n')
    const refreshedAt = revision
    const refreshed = await findMatches()
    if (refreshedAt === revision) results.value = refreshed
  } catch (cause) {
    if (startedAt === revision) error.value = String(cause)
  } finally {
    busy.value = false
  }
}

function relativePath(path: string) {
  const root = props.projectPath.replace(/\\/g, '/').replace(/\/$/, '')
  const normalized = path.replace(/\\/g, '/')
  return normalized.startsWith(root + '/') ? normalized.slice(root.length + 1) : normalized
}
</script>

<template>
  <section class="search-panel" aria-label="Project search">
    <form class="search-form" @submit.prevent="search()">
      <div class="query-field">
        <UIcon name="i-tabler-search" class="field-icon" />

        <input
          v-model="options.query"
          aria-label="Search project"
          placeholder="Search project..."
          autocomplete="off"
          spellcheck="false"
        />

        <button
          v-if="options.query"
          type="button"
          class="icon-button"
          title="Clear search"
          aria-label="Clear search"
          @click="options.query = ''"
        >
          <UIcon name="i-tabler-x" />
        </button>
      </div>

      <div class="search-options" aria-label="Search options">
        <button
          type="button"
          class="option-button"
          :class="{ selected: options.matchCase }"
          :aria-pressed="options.matchCase"
          title="Match case"
          @click="options.matchCase = !options.matchCase"
        >
          <span class="option-symbol">Aa</span>
          <span>Case</span>
        </button>

        <button
          type="button"
          class="option-button"
          :class="{ selected: options.wholeWord }"
          :aria-pressed="options.wholeWord"
          title="Match whole word"
          @click="options.wholeWord = !options.wholeWord"
        >
          <span class="option-symbol whole-word">ab</span>
          <span>Word</span>
        </button>

        <button
          type="button"
          class="option-button"
          :class="{ selected: options.regex }"
          :aria-pressed="options.regex"
          title="Use regular expression"
          @click="options.regex = !options.regex"
        >
          <span class="option-symbol">.*</span>
          <span>Regex</span>
        </button>
      </div>

      <div class="search-section">
        <button
          type="button"
          class="section-toggle"
          :aria-expanded="showReplace"
          aria-controls="search-replace"
          @click="showReplace = !showReplace"
        >
          <UIcon
            name="i-tabler-chevron-right"
            class="section-chevron"
            :class="{ expanded: showReplace }"
          />
          <UIcon name="i-tabler-replace" class="section-icon" />
          <span>Replace</span>
        </button>

        <div v-if="showReplace" id="search-replace" class="section-content">
          <div class="secondary-field">
            <input
              v-model="options.replacement"
              aria-label="Replacement text"
              placeholder="Replace with..."
              autocomplete="off"
              spellcheck="false"
            />
          </div>

          <div class="replace-options">
            <label class="checkbox-row">
              <input v-model="options.preserveCase" type="checkbox" />
              <span>Preserve case</span>
            </label>

            <button
              type="button"
              class="replace-button"
              :disabled="!options.query || busy"
              @click="search(true)"
            >
              Replace all
            </button>
          </div>
        </div>
      </div>

      <div class="search-section">
        <button
          type="button"
          class="section-toggle"
          :aria-expanded="showFilters"
          aria-controls="search-filters"
          @click="showFilters = !showFilters"
        >
          <UIcon
            name="i-tabler-chevron-right"
            class="section-chevron"
            :class="{ expanded: showFilters }"
          />
          <UIcon name="i-tabler-filter" class="section-icon" />
          <span>Filters</span>

          <span
            v-if="options.include || options.exclude || options.openEditorsOnly || !options.useIgnoreFiles"
            class="filter-indicator"
            aria-label="Custom filters active"
          />
        </button>

        <div v-if="showFilters" id="search-filters" class="section-content filters">
          <label class="filter-field">
            <span>Include files</span>
            <div class="secondary-field">
              <input
                v-model="options.include"
                placeholder="src/**, *.vue"
                autocomplete="off"
                spellcheck="false"
              />
            </div>
          </label>

          <label class="filter-field">
            <span>Exclude files</span>
            <div class="secondary-field">
              <input
                v-model="options.exclude"
                placeholder="node_modules, dist"
                autocomplete="off"
                spellcheck="false"
              />
            </div>
          </label>

          <label class="checkbox-row">
            <input v-model="options.openEditorsOnly" type="checkbox" />
            <span>Only open editors</span>
          </label>

          <label class="checkbox-row">
            <input v-model="options.useIgnoreFiles" type="checkbox" />
            <span>Respect excludes and ignore files</span>
          </label>
        </div>
      </div>
    </form>

    <div class="search-results" :aria-busy="busy">
      <p v-if="status" role="status">{{ status }}</p>
      <p v-if="error" class="search-error" role="alert">{{ error }}</p>
      <p v-if="busy" role="status">Working?</p>
      <template v-else-if="results">
        <p role="status">{{ matchCount ? `${matchCount} matches in ${results.length} files` : 'No matches found' }}</p>
        <details v-for="[path, matches] in results" :key="path" open>
          <summary :title="path">{{ relativePath(path) }} ({{ matches.length }})</summary>
          <button v-for="match in matches" :key="`${match.startLineNumber}:${match.startColumn}`"
            type="button" class="search-match" :title="match.lineText"
            @click="emit('open-match', path, match)">
            <span>{{ match.startLineNumber }}:</span>
            <span class="match-text">{{ match.lineText.slice(0, match.startColumn - 1) }}<mark>{{ match.lineText.slice(match.startColumn - 1, match.endColumn - 1) }}</mark>{{ match.lineText.slice(match.endColumn - 1) }}</span>
          </button>
        </details>
      </template>
      <div v-else-if="!error" class="search-empty">
        <UIcon name="i-tabler-file-search" />
        <span>Enter a search and press Enter</span>
      </div>
    </div>
  </section>
</template>

<style scoped>
.search-panel {
  display: flex;
  flex-direction: column;
  flex: 1;
  width: 100%;
  min-width: 0;
  min-height: 0;
  overflow: auto;
  background: transparent;
  color: var(--ui-text, #bac2ce);
  font: 13px / 1.5 system-ui, sans-serif;
  scrollbar-width: thin;
  scrollbar-color: rgb(129 146 179 / 40%) transparent;
}

.search-form {
  flex-shrink: 0;
  padding: 12px 8px 0;
}

button,
input {
  font: inherit;
}

button {
  cursor: pointer;
}

.query-field,
.secondary-field {
  display: flex;
  align-items: center;
  min-width: 0;
  border: 1px solid var(--lux-glass-border, rgb(255 255 255 / 10%));
  border-radius: 8px;
  background: rgb(8 15 30 / 24%);
  transition: border-color 140ms ease, background-color 140ms ease;
}

.query-field {
  min-height: 38px;
  gap: 8px;
  padding: 0 8px 0 10px;
  background: rgb(8 15 30 / 32%);
}

.query-field:focus-within,
.secondary-field:focus-within {
  border-color: var(--ui-primary, #69a5ff);
  background: rgb(8 15 30 / 40%);
}

.field-icon {
  flex-shrink: 0;
  width: 17px;
  height: 17px;
  color: var(--ui-text-muted, #94a3b8);
}

.query-field input,
.secondary-field input {
  flex: 1;
  width: 100%;
  min-width: 0;
  padding: 8px 0;
  border: 0;
  outline: none;
  color: inherit;
  background: transparent;
}

input::placeholder {
  color: var(--ui-text-muted, #94a3b8);
  opacity: 0.75;
}

.search-options {
  display: flex;
  flex-wrap: wrap;
  gap: 4px;
  padding: 8px 0 12px;
}

.option-button,
.icon-button,
.replace-button {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  border: 0;
  border-radius: 6px;
  color: var(--ui-text-muted, #94a3b8);
  background: transparent;
  transition: color 140ms ease, background-color 140ms ease;
}

.option-button {
  flex: 1;
  gap: 6px;
  min-height: 28px;
  padding: 4px 8px;
  font-size: 11px;
}

.option-symbol {
  font: 12px / 1 Consolas, monospace;
}

.whole-word {
  text-decoration: underline;
  text-underline-offset: 3px;
}

.option-button:hover,
.icon-button:hover,
.section-toggle:hover,
.replace-button:hover {
  color: var(--ui-text-highlighted, #e0e7f0);
  background: var(--lux-hover, rgb(255 255 255 / 7%));
}

.option-button.selected {
  color: var(--ui-primary, #69a5ff);
  background: rgb(105 165 255 / 14%);
}

.icon-button {
  flex-shrink: 0;
  width: 24px;
  height: 24px;
}

.icon-button :deep(.iconify) {
  width: 14px;
  height: 14px;
}

.search-section + .search-section {
  margin-top: 3px;
}

.section-toggle {
  display: flex;
  align-items: center;
  gap: 8px;
  width: 100%;
  min-height: 32px;
  padding: 0 8px;
  border: 0;
  border-radius: 7px;
  color: inherit;
  background: transparent;
  text-align: left;
  transition: background-color 140ms ease;
}

.section-chevron {
  width: 12px;
  height: 12px;
  color: var(--ui-text-muted, #94a3b8);
  transition: transform 140ms ease;
}

.section-chevron.expanded {
  transform: rotate(90deg);
}

.section-icon {
  width: 16px;
  height: 16px;
  color: var(--ui-text-muted, #94a3b8);
}

.filter-indicator {
  width: 5px;
  height: 5px;
  margin-left: auto;
  border-radius: 50%;
  background: var(--ui-primary, #69a5ff);
}

.section-content {
  margin: 5px 8px 12px 13px;
  padding: 3px 0 3px 14px;
  border-left: 1px solid var(--lux-glass-border, rgb(255 255 255 / 10%));
}

.secondary-field {
  padding: 0 9px;
}

.secondary-field input {
  font-size: 12px;
}

.replace-options {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  margin-top: 9px;
}

.replace-button {
  min-height: 26px;
  padding: 4px 8px;
  color: var(--ui-primary, #69a5ff);
  background: rgb(105 165 255 / 10%);
  font-size: 11px;
}

.replace-button:disabled {
  opacity: 0.35;
  cursor: default;
  background: transparent;
}

.filters {
  display: flex;
  flex-direction: column;
  gap: 12px;
}

.filter-field {
  display: flex;
  flex-direction: column;
  gap: 5px;
  font-size: 12px;
}

.filter-field > span {
  color: var(--ui-text-muted, #94a3b8);
}

.checkbox-row {
  display: flex;
  align-items: flex-start;
  gap: 7px;
  color: var(--ui-text-muted, #94a3b8);
  font-size: 11px;
  cursor: pointer;
}

.checkbox-row input {
  appearance: none;
  display: grid;
  place-content: center;
  flex-shrink: 0;
  width: 13px;
  height: 13px;
  margin: 2px 0 0;
  border: 1px solid rgb(180 195 225 / 30%);
  border-radius: 4px;
  background: rgb(8 15 30 / 25%);
  cursor: pointer;
}

.checkbox-row input:checked {
  border-color: var(--ui-primary, #69a5ff);
  background: var(--ui-primary, #69a5ff);
}

.checkbox-row input:checked::after {
  content: '';
  width: 6px;
  height: 3px;
  margin-top: -2px;
  border-bottom: 2px solid #0b1220;
  border-left: 2px solid #0b1220;
  transform: rotate(-45deg);
}

button:focus-visible,
.checkbox-row input:focus-visible {
  outline: 1px solid var(--ui-primary, #69a5ff);
  outline-offset: 2px;
}

.search-results {
  flex: 1;
  padding: 12px 8px;
}

.search-results summary, .search-match {
  cursor: pointer;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.search-match {
  display: flex;
  gap: 6px;
  width: 100%;
  padding: 3px 4px 3px 14px;
  text-align: left;
}

.search-match:hover {
  background: var(--lux-hover);
}

.match-text {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: pre;
}

.match-text mark {
  color: inherit;
  background: var(--ui-bg-accented);
}

.search-error {
  color: var(--ui-error);
  white-space: pre-wrap;
  overflow-wrap: anywhere;
}

.search-empty {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 7px;
  padding: 24px 8px;
  color: var(--ui-text-muted, #94a3b8);
  font-size: 12px;
  text-align: center;
}

.search-empty > :deep(.iconify) {
  width: 24px;
  height: 24px;
  margin-bottom: 5px;
  opacity: 0.5;
}

.search-panel::-webkit-scrollbar {
  width: 5px;
  height: 5px;
}

.search-panel::-webkit-scrollbar-track,
.search-panel::-webkit-scrollbar-corner {
  background: transparent;
}

.search-panel::-webkit-scrollbar-thumb {
  border-radius: 999px;
  background: rgb(129 146 179 / 40%);
}

.search-panel::-webkit-scrollbar-thumb:hover {
  background: rgb(105 165 255 / 65%);
}

.search-panel::-webkit-scrollbar-button {
  display: none;
  width: 0;
  height: 0;
}
</style>
