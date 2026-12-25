<script setup lang="ts">
import { invoke } from '@tauri-apps/api/core'
import { join } from '@tauri-apps/api/path'
import { computed, ref, watch } from 'vue'

interface ChangedFile {
  path: string
  status: string
  deleted: boolean
}

const props = defineProps<{ projectPath: string; visible: boolean; projectVersion: number }>()
const emit = defineEmits<{ 'open-file': [path: string] }>()

const repoPath = ref<string | null>(null)
const checked = ref(false)
const busy = ref(false)
const error = ref('')
const message = ref('')
const branch = ref('')
const branches = ref<{ ref: string; upstream: string }[]>([])
const currentBranchRef = computed(() => `refs/heads/${branch.value}`)

const branchItems = computed(() => {
  const local = branches.value.filter(branch => branch.ref.startsWith('refs/heads/'))
  const remote = branches.value.filter(branch => branch.ref.startsWith('refs/remotes/'))
  return [local, remote].filter(group => group.length).map(group => group.map(branch => ({
    label: branch.ref.replace(/^refs\/(heads|remotes)\//, ''),
    value: branch.ref,
  })))
})

const showStaged = ref(true)
const showChanges = ref(true)
const stagedFiles = ref<ChangedFile[]>([])
const changedFiles = ref<ChangedFile[]>([])
const changeCount = computed(() => stagedFiles.value.length + changedFiles.value.length)
const committed_changes = ref(0)
const has_commited_changes = computed(() => committed_changes.value >= 1)
const pushMode = computed(() => changeCount.value === 0)
const canSubmit = computed(() => !busy.value && Boolean(
  pushMode.value ? branch.value : message.value.trim(),
) && (has_commited_changes.value || stagedFiles.value.length > 0))



function readStatus(status: string) {
  const [header = '', ...entries] = status.split('\0')
  branch.value = header.slice(3).replace(/^No commits yet on /, '').split('...')[0] || 'HEAD'
  const staged: ChangedFile[] = []
  const changed: ChangedFile[] = []

  for (const entry of entries) {
    if (!entry) continue
    const index = entry.charAt(0)
    const worktree = entry.charAt(1)
    const path = entry.slice(3)
    const deleted = worktree === 'D' || (index === 'D' && worktree === ' ')
    if (index !== ' ' && index !== '?') staged.push({ path, status: index, deleted })
    if (worktree !== ' ') changed.push({ path, status: worktree, deleted })
  }

  stagedFiles.value = staged
  changedFiles.value = changed
}

async function runGit(action?: (projectPath: string) => Promise<void>) {
  if (busy.value) return
  const projectPath = props.projectPath
  const version = props.projectVersion
  const current = () => version === props.projectVersion
  busy.value = true
  error.value = ''

  try {
    if (action) {
      try {
        await action(repoPath.value ?? projectPath)
      } catch (cause) {
        if (current()) error.value = String(cause)
      }
    }
    if (!current()) return
    const root = await invoke<string | null>('check_git_repo', { projectPath })
    if (!current()) return
    repoPath.value = root
    checked.value = true
    if (root) {
      const args = { projectPath: root }
      const [status, refs] = await Promise.all([
        invoke<string>('git_status', args),
        invoke<string>('git_branches', args),
      ])
      if (current()) {
        readStatus(status)
        branches.value = refs.split(/\r?\n/).flatMap(line => {
          const [ref, symbolicTarget, upstream = ''] = line.split('\t')
          return ref && !symbolicTarget ? [{ ref, upstream }] : []
        })
      }
    } else {
      branch.value = ''
      branches.value = []
      stagedFiles.value = []
      changedFiles.value = []
    }
  } catch (cause) {
    if (current()) error.value ||= String(cause)
  } finally {
    busy.value = false
    if (!current()) void runGit()
  }
}

watch(() => props.projectVersion, () => {
  repoPath.value = null
  checked.value = false
  error.value = ''
  message.value = ''
  branch.value = ''
  branches.value = []
  stagedFiles.value = []
  changedFiles.value = []
  void runGit()
}, { immediate: true })

watch(() => props.visible, (visible) => {
  if (visible) void runGit()
})

function mutate(command: string, args: Record<string, string> = {}) {
  return runGit(projectPath => invoke<void>(command, { projectPath, ...args }))
}

function switchBranch(ref: string) {
  const trackedLocals = ref.startsWith('refs/remotes/')
    ? branches.value.filter(branch => branch.upstream === ref)
    : []
  const current = trackedLocals.find(branch => branch.ref === currentBranchRef.value)
  const branchRef = current?.ref ?? trackedLocals[0]?.ref ?? ref
  if (branchRef !== currentBranchRef.value) void mutate('switch_git_branch', { branchRef })
}

function submitChanges() {
  if (!canSubmit.value) return
  const text = message.value.trim()
  const version = props.projectVersion
  const hasStagedFiles = stagedFiles.value.length > 0
  const shouldPush = pushMode.value

  void runGit(async projectPath => {
    if (shouldPush) {
      await invoke<void>('push_git', { projectPath })
      committed_changes.value = 0
      console.log(committed_changes.value)
      return
    }
    if (!hasStagedFiles) await invoke<void>('stage_all', { projectPath })
    await invoke<void>('commit', { projectPath, message: text })
    committed_changes.value++
     console.log(committed_changes.value)
    if (version === props.projectVersion && message.value.trim() === text) message.value = ''
  })
}

async function openFile(file: ChangedFile) {
  if (!repoPath.value || file.deleted) return
  const version = props.projectVersion
  try {
    const path = await join(repoPath.value, file.path)
    if (version === props.projectVersion) emit('open-file', path)
  } catch (cause) {
    if (version === props.projectVersion) error.value = String(cause)
  }
}

function filename(path: string) {
  return path.split('/').pop() || path
}

function directory(path: string) {
  return path.slice(0, path.lastIndexOf('/'))
}
</script>

<template>
  <section class="git-panel" aria-label="Source control">
    <div v-if="!repoPath" class="no-repo-state" :aria-busy="busy">
      <div class="no-repo-icon" aria-hidden="true">
        <UIcon name="i-tabler-git-branch" />
      </div>
      <h3>{{ busy ? 'Checking Git repository…' : checked ? 'No Git repository' : 'Unable to check Git repository' }}</h3>
      <p v-if="checked">Initialize a repository to track changes in this project.</p>
      <p v-if="error" class="repo-error" role="alert">{{ error }}</p>
      <button v-if="checked" type="button" class="commit-button initialize-button" :disabled="busy"
        @click="mutate('init_git_repo')">
        <UIcon name="i-tabler-plus" />
        Initialize Repository
      </button>
      <button v-if="checked || error" type="button" class="icon-button" title="Refresh source control"
        aria-label="Refresh source control" :disabled="busy" @click="runGit()">
        <UIcon name="i-tabler-refresh" />
      </button>
    </div>

    <template v-else>
      <header class="git-header">
        <div class="branch-controls">
          <USelect :model-value="currentBranchRef" :items="branchItems" :placeholder="branch || 'Branches'"
            :disabled="busy || !branches.length" :title="branch" aria-label="Switch Git branch"
            icon="i-tabler-git-branch" color="neutral" variant="ghost" size="sm" class="min-w-0"
            :ui="{ value: 'truncate', itemLabel: 'truncate' }" @update:model-value="switchBranch" />
        </div>
        <button class="icon-button" type="button" title="Refresh source control" aria-label="Refresh source control"
          :disabled="busy" @click="runGit()">
          <UIcon name="i-tabler-refresh" />
        </button>
      </header>

      <nav class="git-tabs" aria-label="Source control views">
        <button type="button" class="active" aria-pressed="true">
          <UIcon name="i-tabler-files" />
          Changes
          <span class="count">{{ changeCount }}</span>
        </button>
        <button type="button" disabled title="Commit history is unavailable">
          <UIcon name="i-tabler-git-merge" />
          History
        </button>
      </nav>

      <div class="git-content" :aria-busy="busy">
        <p v-if="error" class="git-error" role="alert">{{ error }}</p>
        <form class="commit-form" @submit.prevent="submitChanges">
          <textarea v-model="message" placeholder="Commit message..." aria-label="Commit message" rows="3"
            @keydown.ctrl.enter.prevent="submitChanges" @keydown.meta.enter.prevent="submitChanges" />

          <div class="commit-footer">
            <span>{{ stagedFiles.length }} staged</span>

            <button type="submit" class="commit-button" :disabled="!canSubmit">
              <UIcon :name="pushMode ? 'i-tabler-cloud-upload' : 'i-tabler-check'" />
              {{ pushMode ? 'Push' : 'Commit' }}
            </button>
          </div>
        </form>

        <section class="file-section">
          <div class="changes-heading">
            <button type="button" class="section-toggle" :aria-expanded="showStaged" @click="showStaged = !showStaged">
              <UIcon name="i-tabler-chevron-right" class="chevron" :class="{ expanded: showStaged }" />
              <span>Staged changes</span>
            </button>
            <button type="button" class="icon-button file-action" title="Unstage all changes"
              aria-label="Unstage all changes" :disabled="busy || !stagedFiles.length" @click="mutate('unstage_all')">
              <UIcon name="i-tabler-minus" />
            </button>
            <span class="count">{{ stagedFiles.length }}</span>
          </div>

          <div v-if="showStaged" class="file-list">
            <div v-for="file in stagedFiles" :key="file.path" class="file-row">
              <button type="button" class="file-link" :title="file.path" :disabled="file.deleted" @click="openFile(file)">
                <UIcon name="i-tabler-file-code" class="file-icon" />
                <span class="file-description">
                  <span class="file-name">{{ filename(file.path) }}</span>
                  <span class="file-directory">{{ directory(file.path) }}</span>
                </span>
              </button>

              <button type="button" class="icon-button file-action" title="Unstage file" aria-label="Unstage file"
                :disabled="busy" @click="mutate('unstage_file', { filePath: file.path })">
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
          <div class="changes-heading">
            <button type="button" class="section-toggle" :aria-expanded="showChanges"
              @click="showChanges = !showChanges">
              <UIcon name="i-tabler-chevron-right" class="chevron" :class="{ expanded: showChanges }" />
              <span>Changes</span>
            </button>

            <button type="button" class="icon-button file-action" title="Stage all changes"
              aria-label="Stage all changes" :disabled="busy || !changedFiles.length" @click="mutate('stage_all')">
              <UIcon name="i-tabler-plus" />
            </button>
            <span class="count">{{ changedFiles.length }}</span>
          </div>

          <div v-if="showChanges" class="file-list">
            <div v-for="file in changedFiles" :key="file.path" class="file-row">
              <button type="button" class="file-link" :title="file.path" :disabled="file.deleted" @click="openFile(file)">
                <UIcon name="i-tabler-file-code" class="file-icon" />
                <span class="file-description">
                  <span class="file-name">{{ filename(file.path) }}</span>
                  <span class="file-directory">{{ directory(file.path) }}</span>
                </span>
              </button>

              <button type="button" class="icon-button file-action" title="Stage file" aria-label="Stage file"
                :disabled="busy" @click="mutate('stage_file', { filePath: file.path })">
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
      </div>
    </template>
  </section>
</template>

<style scoped>
.git-error {
  padding: 0 10px;
  color: #eea0ac;
  overflow-wrap: anywhere;
}

.git-tabs button:disabled,
.file-link:disabled {
  cursor: default;
  opacity: 0.5;
}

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

.changes-heading {
  display: flex;
  align-items: center;
  gap: 4px;
}

.changes-heading .section-toggle {
  flex: 1;
  min-width: 0;
  width: auto;
}

.git-header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  flex-shrink: 0;
  gap: 8px;
  padding: 10px 12px 6px;
}

.iconify {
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

.git-tabs>button {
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

.git-tabs>button.active {
  color: var(--ui-text-highlighted, #e0e7f0);
  background: rgb(180 195 225 / 10%);
}

.git-tabs>button:hover:not(.active) {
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

.commit-footer>span {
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

.file-section+.file-section {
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

.file-status[data-status="M"] {
  color: #e3bd80;
}

.file-status[data-status="A"],
.file-status[data-status="?"] {
  color: #91c99c;
}

.file-status[data-status="D"] {
  color: #e08a94;
}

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

.git-panel {
  --git-control-height: 30px;
  --git-control-border: rgb(192 180 235 / 13%);
  --git-control-surface: var(--lux-control-surface, rgb(255 255 255 / 4%));
  --git-control-hover: rgb(167 139 250 / 12%);
}

.git-header {
  padding: 10px 8px 8px;
}

.branch-controls {
  display: flex;
  align-items: center;
  gap: 6px;
  min-width: 0;
  max-width: 240px;
}

.branch-controls .iconify {
  flex-shrink: 0;
  color: var(--git-purple);
}

.icon-button {
  box-sizing: border-box;
  width: var(--git-control-height);
  height: var(--git-control-height);
  border: 1px solid var(--git-control-border);
  border-radius: 7px;
  color: #aaa7bf;
  background: var(--git-control-surface);
  box-shadow: inset 0 1px 0 rgb(255 255 255 / 3%);
}

button {
  transition: color 140ms ease, background-color 140ms ease,
    border-color 140ms ease, box-shadow 140ms ease;
}

.icon-button:hover {
  border-color: rgb(180 154 255 / 30%);
  color: #e4d9ff;
  background: var(--git-control-hover);
}


.icon-button:active,
.commit-button:active:not(:disabled) {
  background: rgb(167 139 250 / 22%);
}

.git-tabs {
  border: 1px solid rgb(192 180 235 / 7%);
  background: rgb(15 18 35 / 28%);
}

.git-tabs>button.active {
  color: #e4d9ff;
  background: rgb(167 139 250 / 13%);
  box-shadow: inset 0 0 0 1px rgb(180 154 255 / 12%);
}

.commit-button {
  box-sizing: border-box;
  justify-content: center;
  min-height: 28px;
  padding: 4px 11px;
  border: 1px solid rgb(180 154 255 / 25%);
  border-radius: 6px;
  color: #e0d3ff;
  background: rgb(167 139 250 / 15%);
  box-shadow: inset 0 1px 0 rgb(255 255 255 / 4%);
  font-weight: 500;
}

.commit-button:hover:not(:disabled) {
  border-color: rgb(180 154 255 / 45%);
  background: rgb(167 139 250 / 23%);
}

.commit-button:disabled {
  opacity: 0.4;
  cursor: not-allowed;
}

.file-action {
  width: 24px;
  height: 24px;
  border-color: transparent;
  background: transparent;
  box-shadow: none;
}

.section-toggle:hover {
  color: #e4d9ff;
  background: rgb(167 139 250 / 7%);
}


.commit-form:focus-within {
  border-color: rgb(180 154 255 / 50%);
}

button:focus-visible {
  outline: 2px solid var(--git-purple);
  outline-offset: 2px;
}

@media (prefers-reduced-motion: reduce) {

  button,
  .chevron {
    transition: none !important;
  }
}

/* Match file rows: label, action, then status/count. */
.changes-heading {
  padding-right: 8px;
}

.changes-heading:hover .file-action,
.changes-heading:focus-within .file-action {
  opacity: 1;
}

.changes-heading .file-action:disabled {
  opacity: 0.35;
  cursor: default;
  pointer-events: none;
}

.no-repo-state {
  display: flex;
  flex: 1;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 10px;
  min-height: 0;
  overflow: auto;
  box-sizing: border-box;
  padding: 28px 20px;
  text-align: center;
}

.no-repo-icon {
  display: grid;
  place-items: center;
  flex-shrink: 0;
  width: 44px;
  height: 44px;
  margin-bottom: 2px;
  border: 1px solid var(--lux-glass-border, rgb(255 255 255 / 10%));
  border-radius: 12px;
  background: rgb(255 255 255 / 4%);
}

.no-repo-icon .iconify {
  width: 23px;
  height: 23px;
}

.no-repo-state h3 {
  margin: 0;
  color: var(--ui-text-highlighted, #e0e7f0);
  font-size: 13px;
  font-weight: 600;
}

.no-repo-state p {
  max-width: 250px;
  margin: 0;
  color: var(--ui-text-muted, #94a3b8);
  font-size: 12px;
  line-height: 1.6;
}

.initialize-button {
  margin-top: 5px;
  min-height: 32px;
}

.no-repo-state .repo-error {
  color: #e8a0ac;
  white-space: pre-wrap;
  overflow-wrap: anywhere;
}


</style>
