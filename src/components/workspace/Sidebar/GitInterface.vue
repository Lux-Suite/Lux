<script setup lang="ts">
import { computed, ref } from 'vue'

type FileStatus = 'M' | 'A' | 'D' | '?'

interface ChangedFile {
  path: string
  status: FileStatus
}

const emit = defineEmits<{
  refresh: []
  'open-file': [path: string]
  stage: [path: string]
  unstage: [path: string]
  commit: [message: string]
}>()

const activeTab = ref<'changes' | 'history'>('changes')
const message = ref('')
const showStaged = ref(true)
const showChanges = ref(true)
const selectedCommit = ref<string | null>(null)

// Sample data — replace these with your Git results.
const branch = ref('main')

const stagedFiles = ref<ChangedFile[]>([
  { path: 'src/components/workspace/SidebarPanel.vue', status: 'M' },
])

const changedFiles = ref<ChangedFile[]>([
  { path: 'src/components/workspace/Sidebar/GitInterface.vue', status: 'A' },
  { path: 'src/layout/WorkspaceLayout.vue', status: 'M' },
  { path: 'src-tauri/src/git.rs', status: '?' },
])

const commits = [
  { hash: 'a81c2e4', message: 'Merge sidebar improvements', author: 'You', time: '12m', lane: 12, branch: 'main' },
  { hash: '7db320a', message: 'Add search sidebar', author: 'You', time: '28m', lane: 32 },
  { hash: 'f09a672', message: 'Refine terminal styling', author: 'You', time: '1h', lane: 12 },
  { hash: 'c234a10', message: 'Separate explorer component', author: 'You', time: '2h', lane: 32 },
  { hash: '81bd4fe', message: 'Update workspace layout', author: 'You', time: '3h', lane: 12 },
  { hash: '30ce892', message: 'Save project state', author: 'You', time: '5h', lane: 12 },
]

const changeCount = computed(
  () => stagedFiles.value.length + changedFiles.value.length,
)

function filename(path: string) {
  return path.split('/').pop() || path
}

function directory(path: string) {
  return path.slice(0, path.lastIndexOf('/'))
}

function submitCommit() {
  const text = message.value.trim()
  if (text) emit('commit', text)
}

</script>

<template>
  <section class="git-panel" aria-label="Source control">
    <header class="git-header">
      <div class="branch-label" :title="branch">
        <UIcon name="i-tabler-git-branch" />
        <span>{{ branch }}</span>
      </div>

      <button
        class="icon-button"
        type="button"
        title="Refresh source control"
        aria-label="Refresh source control"
        @click="emit('refresh')"
      >
        <UIcon name="i-tabler-refresh" />
      </button>
    </header>

    <nav class="git-tabs" aria-label="Source control views">
      <button
        type="button"
        :class="{ active: activeTab === 'changes' }"
        :aria-pressed="activeTab === 'changes'"
        @click="activeTab = 'changes'"
      >
        <UIcon name="i-tabler-files" />
        Changes
        <span class="count">{{ changeCount }}</span>
      </button>

      <button
        type="button"
        :class="{ active: activeTab === 'history' }"
        :aria-pressed="activeTab === 'history'"
        @click="activeTab = 'history'"
      >
        <UIcon name="i-tabler-git-merge" />
        History
      </button>
    </nav>

    <div class="git-content">
      <template v-if="activeTab === 'changes'">
        <form class="commit-form" @submit.prevent="submitCommit">
          <textarea
            v-model="message"
            placeholder="Commit message..."
            aria-label="Commit message"
            rows="3"
            @keydown.ctrl.enter.prevent="submitCommit"
            @keydown.meta.enter.prevent="submitCommit"
          />

          <div class="commit-footer">
            <span>{{ stagedFiles.length }} staged</span>

            <button
              type="submit"
              class="commit-button"
              :disabled="!message.trim() || !stagedFiles.length"
            >
              <UIcon name="i-tabler-check" />
              Commit
            </button>
          </div>
        </form>

        <section class="file-section">
          <button
            type="button"
            class="section-toggle"
            :aria-expanded="showStaged"
            @click="showStaged = !showStaged"
          >
            <UIcon
              name="i-tabler-chevron-right"
              class="chevron"
              :class="{ expanded: showStaged }"
            />
            <span>Staged changes</span>
            <span class="count">{{ stagedFiles.length }}</span>
          </button>

          <div v-if="showStaged" class="file-list">
            <div
              v-for="file in stagedFiles"
              :key="file.path"
              class="file-row"
            >
              <button
                type="button"
                class="file-link"
                :title="file.path"
                @click="emit('open-file', file.path)"
              >
                <UIcon name="i-tabler-file-code" class="file-icon" />
                <span class="file-description">
                  <span class="file-name">{{ filename(file.path) }}</span>
                  <span class="file-directory">{{ directory(file.path) }}</span>
                </span>
              </button>

              <button
                type="button"
                class="icon-button file-action"
                title="Unstage file"
                aria-label="Unstage file"
                @click="emit('unstage', file.path)"
              >
                <UIcon name="i-tabler-minus" />
              </button>

              <span class="file-status" :data-status="file.status">
                {{ file.status }}
              </span>
            </div>

            <p v-if="!stagedFiles.length" class="section-empty">
              No staged changes
            </p>
          </div>
        </section>

        <section class="file-section">
          <button
            type="button"
            class="section-toggle"
            :aria-expanded="showChanges"
            @click="showChanges = !showChanges"
          >
            <UIcon
              name="i-tabler-chevron-right"
              class="chevron"
              :class="{ expanded: showChanges }"
            />
            <span>Changes</span>
            <span class="count">{{ changedFiles.length }}</span>
          </button>

          <div v-if="showChanges" class="file-list">
            <div
              v-for="file in changedFiles"
              :key="file.path"
              class="file-row"
            >
              <button
                type="button"
                class="file-link"
                :title="file.path"
                @click="emit('open-file', file.path)"
              >
                <UIcon name="i-tabler-file-code" class="file-icon" />
                <span class="file-description">
                  <span class="file-name">{{ filename(file.path) }}</span>
                  <span class="file-directory">{{ directory(file.path) }}</span>
                </span>
              </button>

              <button
                type="button"
                class="icon-button file-action"
                title="Stage file"
                aria-label="Stage file"
                @click="emit('stage', file.path)"
              >
                <UIcon name="i-tabler-plus" />
              </button>

              <span class="file-status" :data-status="file.status">
                {{ file.status }}
              </span>
            </div>

            <p v-if="!changedFiles.length" class="section-empty">
              Working directory is clean
            </p>
          </div>
        </section>
      </template>

      <template v-else>
        <div class="history-heading">
          <span>Commit history</span>
          <span class="history-caption">Sample graph</span>
        </div>

        <div class="history-list">
          <!-- Sample geometry. Generate these paths from commit parents later. -->
          <svg
            class="commit-graph"
            width="44"
            height="336"
            viewBox="0 0 44 336"
            fill="none"
            aria-hidden="true"
          >
            <path
              d="M12 28 V308"
              stroke="var(--git-blue)"
              stroke-width="2"
            />
            <path
              d="M12 28 C32 28 32 56 32 84 V196
                 C32 224 32 252 12 252"
              stroke="var(--git-purple)"
              stroke-width="2"
            />

            <circle
              v-for="(commit, index) in commits"
              :key="commit.hash"
              :cx="commit.lane"
              :cy="index * 56 + 28"
              r="4"
              :fill="commit.lane === 12 ? 'var(--git-blue)' : 'var(--git-purple)'"
              stroke="#101827"
              stroke-width="2"
            />
          </svg>

          <button
            v-for="commit in commits"
            :key="commit.hash"
            type="button"
            class="commit-row"
            :class="{ selected: selectedCommit === commit.hash }"
            :aria-pressed="selectedCommit === commit.hash"
            :title="commit.message"
            @click="selectedCommit = commit.hash"
          >
            <span class="commit-description">
              <span class="commit-title">{{ commit.message }}</span>

              <span class="commit-meta">
                <span v-if="commit.branch" class="branch-badge">
                  {{ commit.branch }}
                </span>
                <span class="commit-hash">{{ commit.hash }}</span>
                <span>{{ commit.author }}</span>
              </span>
            </span>

            <span class="commit-time">{{ commit.time }}</span>
          </button>
        </div>
      </template>
    </div>
  </section>
</template>

<style scoped>
.git-panel {
  --git-blue: #69a5ff;
  --git-purple: #b49aff;

  display: flex;
  flex: 1;
  flex-direction: column;
  width: 100%;
  min-width: 0;
  min-height: 0;
  overflow: hidden;
  color: var(--ui-text, #bac2ce);
  background: transparent;
  font: 13px / 1.5 system-ui, sans-serif;
}

button,
textarea {
  font: inherit;
}

button {
  cursor: pointer;
}

.git-header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  flex-shrink: 0;
  gap: 8px;
  padding: 10px 12px 6px;
}

.branch-label {
  display: flex;
  align-items: center;
  gap: 8px;
  min-width: 0;
}

.branch-label > span {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.branch-label .iconify {
  flex-shrink: 0;
  color: var(--git-purple);
}

.iconify {
  width: 16px;
  height: 16px;
}

.icon-button {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  flex-shrink: 0;
  width: 26px;
  height: 26px;
  padding: 0;
  border: 0;
  border-radius: 5px;
  color: var(--ui-text-muted, #94a3b8);
  background: transparent;
}

.icon-button:hover {
  color: var(--ui-text-highlighted, #e0e7f0);
  background: var(--lux-hover, rgb(255 255 255 / 7%));
}

.git-tabs {
  display: flex;
  flex-shrink: 0;
  gap: 4px;
  margin: 0 8px 10px;
  padding: 3px;
  border-radius: 8px;
  background: rgb(8 15 30 / 18%);
}

.git-tabs > button {
  display: flex;
  flex: 1;
  align-items: center;
  justify-content: center;
  gap: 7px;
  min-width: 0;
  min-height: 30px;
  padding: 4px 6px;
  border: 0;
  border-radius: 6px;
  color: var(--ui-text-muted, #94a3b8);
  background: transparent;
  font-size: 12px;
}

.git-tabs > button.active {
  color: var(--ui-text-highlighted, #e0e7f0);
  background: rgb(180 195 225 / 10%);
}

.git-tabs > button:hover:not(.active) {
  background: rgb(255 255 255 / 4%);
}

.count {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  min-width: 18px;
  height: 18px;
  padding: 0 5px;
  border-radius: 5px;
  color: var(--ui-text-muted, #94a3b8);
  background: rgb(180 195 225 / 9%);
  font-size: 10px;
}

.git-content {
  flex: 1;
  min-height: 0;
  overflow: auto;
  padding: 0 8px 12px;
  scrollbar-width: thin;
  scrollbar-color: rgb(129 146 179 / 40%) transparent;
}

.commit-form {
  margin-bottom: 14px;
  overflow: hidden;
  border: 1px solid var(--lux-glass-border, rgb(255 255 255 / 10%));
  border-radius: 8px;
  background: rgb(8 15 30 / 24%);
}

.commit-form:focus-within {
  border-color: var(--ui-primary, #69a5ff);
}

.commit-form textarea {
  display: block;
  box-sizing: border-box;
  width: 100%;
  min-height: 76px;
  padding: 10px;
  resize: vertical;
  border: 0;
  outline: none;
  color: inherit;
  background: transparent;
  font-size: 12px;
}

.commit-form textarea::placeholder {
  color: var(--ui-text-muted, #94a3b8);
  opacity: 0.75;
}

.commit-footer {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  padding: 6px 7px;
  border-top: 1px solid var(--lux-glass-border, rgb(255 255 255 / 8%));
}

.commit-footer > span {
  padding-left: 3px;
  color: var(--ui-text-muted, #94a3b8);
  font-size: 11px;
}

.commit-button {
  display: flex;
  align-items: center;
  gap: 6px;
  padding: 5px 10px;
  border: 0;
  border-radius: 5px;
  color: var(--ui-primary, #69a5ff);
  background: rgb(105 165 255 / 14%);
  font-size: 12px;
}

.commit-button:hover:not(:disabled) {
  background: rgb(105 165 255 / 23%);
}

.commit-button:disabled {
  opacity: 0.35;
  cursor: default;
}

.file-section + .file-section {
  margin-top: 10px;
}

.section-toggle {
  display: flex;
  align-items: center;
  gap: 7px;
  width: 100%;
  min-height: 30px;
  padding: 0 7px;
  border: 0;
  border-radius: 6px;
  color: inherit;
  background: transparent;
  text-align: left;
  font-size: 12px;
}

.section-toggle .count {
  margin-left: auto;
}

.section-toggle:hover,
.file-row:hover {
  background: var(--lux-hover, rgb(255 255 255 / 6%));
}

.chevron {
  width: 12px;
  height: 12px;
  color: var(--ui-text-muted, #94a3b8);
  transition: transform 140ms ease;
}

.chevron.expanded {
  transform: rotate(90deg);
}

.file-list {
  margin-top: 3px;
}

.file-row {
  display: flex;
  align-items: center;
  gap: 4px;
  min-height: 44px;
  padding: 0 8px;
  border-radius: 7px;
  transition: background-color 140ms ease;
}

.file-link {
  display: flex;
  flex: 1;
  align-items: center;
  gap: 9px;
  min-width: 0;
  padding: 6px 0;
  border: 0;
  color: inherit;
  background: transparent;
  text-align: left;
}

.file-icon {
  flex-shrink: 0;
  color: var(--ui-text-muted, #94a3b8);
}

.file-description,
.commit-description {
  display: flex;
  flex-direction: column;
  min-width: 0;
}

.file-name,
.file-directory,
.commit-title {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.file-name {
  font-size: 12px;
}

.file-directory {
  color: var(--ui-text-muted, #94a3b8);
  font-size: 10px;
  opacity: 0.7;
}

.file-status {
  flex-shrink: 0;
  width: 14px;
  text-align: center;
  font: 11px / 1 Consolas, monospace;
}

.file-status[data-status="M"] { color: #e3bd80; }
.file-status[data-status="A"],
.file-status[data-status="?"] { color: #91c99c; }
.file-status[data-status="D"] { color: #e08a94; }

.file-action {
  opacity: 0;
}

.file-row:hover .file-action,
.file-row:focus-within .file-action {
  opacity: 1;
}

.section-empty {
  margin: 8px 0 8px 26px;
  color: var(--ui-text-muted, #94a3b8);
  font-size: 11px;
}

.history-heading {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: 4px;
  padding: 5px 7px 12px;
  font-size: 12px;
}

.history-caption {
  color: var(--ui-text-muted, #94a3b8);
  font-size: 10px;
}

.history-list {
  position: relative;
}

.commit-graph {
  position: absolute;
  top: 0;
  left: 4px;
  pointer-events: none;
}

.commit-row {
  display: flex;
  align-items: center;
  gap: 8px;
  box-sizing: border-box;
  width: 100%;
  height: 56px;
  padding: 0 7px 0 50px;
  border: 0;
  border-radius: 7px;
  color: inherit;
  background: transparent;
  text-align: left;
}

.commit-row:hover {
  background: var(--lux-hover, rgb(255 255 255 / 6%));
}

.commit-row.selected {
  background: rgb(105 165 255 / 13%);
}

.commit-description {
  flex: 1;
}

.commit-title {
  font-size: 12px;
}

.commit-meta {
  display: flex;
  align-items: center;
  gap: 7px;
  margin-top: 4px;
  color: var(--ui-text-muted, #94a3b8);
  font-size: 10px;
}

.commit-hash {
  font-family: Consolas, monospace;
}

.branch-badge {
  padding: 0 5px;
  border-radius: 4px;
  color: var(--git-blue);
  background: rgb(105 165 255 / 12%);
}

.commit-time {
  flex-shrink: 0;
  color: var(--ui-text-muted, #94a3b8);
  font-size: 10px;
}

button:focus-visible {
  outline: 1px solid var(--ui-primary, #69a5ff);
  outline-offset: -2px;
}

.git-content::-webkit-scrollbar {
  width: 5px;
  height: 5px;
}

.git-content::-webkit-scrollbar-track,
.git-content::-webkit-scrollbar-corner {
  background: transparent;
}

.git-content::-webkit-scrollbar-thumb {
  border-radius: 999px;
  background: rgb(129 146 179 / 40%);
}

.git-content::-webkit-scrollbar-thumb:hover {
  background: rgb(105 165 255 / 65%);
}

.git-content::-webkit-scrollbar-button {
  display: none;
  width: 0;
  height: 0;
}
</style>
