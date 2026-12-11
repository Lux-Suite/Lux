<script setup lang="ts">
import type { DropdownMenuItem } from '@nuxt/ui'
import type { IRange } from 'monaco-editor'
import { invoke } from '@tauri-apps/api/core'
import { ref } from 'vue'
import FileExplorer from './Sidebar/FileExplorer.vue'
import SearchExplorer from './Sidebar/SearchExplorer.vue'
import GitInterface from './Sidebar/GitInterface.vue'

interface MovedEntry {
  oldPath: string
  newPath: string
  isDirectory: boolean
}

const emptyMessages = {
  Explorer: 'Open a project to view files',
  Search: 'Open a project to search files',
  Git: 'Open a project to use Git',
}

const activeCategory = ref<keyof typeof emptyMessages>('Explorer')
const activeProject = ref<string | null>(null)
const projectVersion = ref(0)
const props = defineProps<{
  activePath: string | null
  openPaths: string[]
}>()

const emit = defineEmits<{
  'project-opened': [path: string]
  'open-file': [path: string]
  'open-match': [path: string, range: IRange]
  'entry-deleted': [path: string]
  'entry-moved': [entry: MovedEntry]
  'open-settings': []
}>()

const fileExplorer = ref<InstanceType<typeof FileExplorer> | null>(null)

// Shared by the project menu and the empty-state button.
function openProject() {
  return fileExplorer.value?.openProject()
}

const items: DropdownMenuItem[][] = [[
  {
    label: 'Open Project',
    onSelect: () => { void openProject() },
  },
  {
    label: 'Settings',
    onSelect: () => emit('open-settings'),
  },
]]

function onProjectOpened(path: string) {
  activeCategory.value = 'Explorer'
  activeProject.value = path
  projectVersion.value++
  invoke('lsp_set_workspace', { path })
  emit('project-opened', path)
}
</script>

<template>
  <main class="explorer">
    <div class="titlebar">
      <UDropdownMenu :items="items" :content="{ align: 'start', side: 'right' }">
        <UButton color="neutral" variant="link" trailing-icon="i-tabler-menu-2" aria-label="Project menu" />
      </UDropdownMenu>
      <UButton @click="activeCategory = 'Explorer'" :class="{ active: activeCategory === 'Explorer' }" color="neutral"
        variant="link" trailing-icon="i-tabler-file" aria-label="Project Explorer" />
      <UButton @click="activeCategory = 'Search'" :class="{ active: activeCategory === 'Search' }" color="neutral"
        variant="link" trailing-icon="i-tabler-search" aria-label="Project Search" />
      <UButton @click="activeCategory = 'Git'" :class="{ active: activeCategory === 'Git' }" color="neutral"
        variant="link" trailing-icon="i-tabler-brand-git" aria-label="Project Git" />
    </div>

    <!-- Keep FileExplorer mounted so its openProject method remains available. -->
    <FileExplorer ref="fileExplorer" v-show="activeProject && activeCategory === 'Explorer'" :active-path="props.activePath"
      @project-opened="onProjectOpened" @open-file="emit('open-file', $event)"
      @entry-deleted="emit('entry-deleted', $event)" @entry-moved="emit('entry-moved', $event)" />
    <template v-if="activeProject">
      <SearchExplorer v-show="activeCategory === 'Search'" :project-path="activeProject" :open-paths="props.openPaths"
        @open-match="(path, range) => emit('open-match', path, range)" />
      <GitInterface v-show="activeCategory === 'Git'" :visible="activeCategory === 'Git'"
        :project-path="activeProject" :project-version="projectVersion" @open-file="emit('open-file', $event)" />
    </template>
    <div v-else class="sidebar-empty">
      <div class="empty-icon" aria-hidden="true">
        <UIcon name="i-tabler-folder-open" />
      </div>
      <h3>No project open</h3>
      <p>{{ emptyMessages[activeCategory] }}</p>
      <button type="button" class="open-project-button" @click="openProject">
        <UIcon name="i-tabler-folder-open" aria-hidden="true" />
        Open Project
      </button>
    </div>
  </main>
</template>

<style scoped>
.active {
  color: var(--ui-text) !important;
}

.explorer {
  position: absolute;
  inset: 0;
  display: flex;
  flex-direction: column;
  overflow: hidden;
}

.titlebar {
  display: flex;
  align-items: center;
  flex-shrink: 0;
  height: 32px;
  margin: 6px 3px 0;
  border-bottom: 1px solid var(--lux-glass-border);
}

.sidebar-empty {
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
  color: var(--ui-text-muted, #94a3b8);
  font: 12px / 1.6 system-ui, sans-serif;
  text-align: center;
  user-select: none;
}

.empty-icon {
  display: grid;
  place-items: center;
  flex-shrink: 0;
  width: 44px;
  height: 44px;
  margin-bottom: 2px;
  border: 1px solid var(--lux-glass-border, rgb(255 255 255 / 10%));
  border-radius: 12px;
  color: var(--lux-accent, #b49aff);
  background: rgb(255 255 255 / 4%);
}

.empty-icon :deep(.iconify) {
  width: 23px;
  height: 23px;
}

.sidebar-empty h3 {
  margin: 0;
  color: var(--ui-text-highlighted, #e0e7f0);
  font-size: 13px;
  font-weight: 600;
}

.sidebar-empty p {
  max-width: 250px;
  margin: 0;
}

.open-project-button {
  display: inline-flex;
  flex-shrink: 0;
  align-items: center;
  justify-content: center;
  gap: 7px;
  min-height: 32px;
  max-width: 100%;
  margin-top: 5px;
  padding: 5px 12px;
  border: 1px solid rgb(180 154 255 / 25%);
  border-radius: 6px;
  color: #e0d3ff;
  background: rgb(167 139 250 / 15%);
  box-shadow: inset 0 1px 0 rgb(255 255 255 / 4%);
  font: inherit;
  font-weight: 500;
  cursor: pointer;
  transition: background-color 140ms ease, border-color 140ms ease;
}

.open-project-button :deep(.iconify) {
  flex-shrink: 0;
  width: 16px;
  height: 16px;
}

.open-project-button:hover {
  border-color: rgb(180 154 255 / 45%);
  background: rgb(167 139 250 / 23%);
}

.open-project-button:active {
  background: rgb(167 139 250 / 28%);
}

.open-project-button:focus-visible {
  outline: 2px solid var(--lux-accent, #b49aff);
  outline-offset: 3px;
}

@media (prefers-reduced-motion: reduce) {
  .open-project-button { transition: none; }
}
</style>



