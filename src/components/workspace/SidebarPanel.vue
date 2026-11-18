<script setup lang="ts">

import type { DropdownMenuItem } from '@nuxt/ui'
import {
  ref,
} from 'vue'
import FileExplorer from './Sidebar/FileExplorer.vue';
import SearchExplorer from './Sidebar/SearchExplorer.vue';
import GitInterface from "./Sidebar/GitInterface.vue";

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
const props = defineProps<{
  activePath: string | null
}>()

const emit = defineEmits<{
  'project-opened': [path: string]
  'open-file': [path: string]
  'entry-deleted': [path: string]
  'entry-moved': [entry: MovedEntry]
  'open-settings': []
}>()

const fileExplorer = ref<InstanceType<typeof FileExplorer> | null>(null)

const items: DropdownMenuItem[][] = [[
  {
    label: 'Open Project',
    onSelect: () => fileExplorer.value?.openProject(),
  },
  {
    label: 'Settings',
    onSelect: () => emit('open-settings'),
  },
]]

function onProjectOpened(path: string) {
  activeCategory.value = 'Explorer'
  activeProject.value = path
  emit('project-opened', path)
}

</script>

<template>
  <main class="explorer">
    <div class="titlebar">
      <UDropdownMenu :items="items" :content="{ align: 'start', side: 'right' }">
        <UButton color="neutral" variant="link" trailing-icon="i-tabler-menu-2" aria-label="Project menu" />
      </UDropdownMenu>
      <UButton @click="activeCategory = 'Explorer'" :class="{ 'active': activeCategory === 'Explorer' }" color="neutral"
        variant="link" trailing-icon="i-tabler-file" aria-label="Project Explorer" />
      <UButton @click="activeCategory = 'Search'" :class="{ 'active': activeCategory === 'Search' }" color="neutral"
        variant="link" trailing-icon="i-tabler-search" aria-label="Project Search" />
      <UButton @click="activeCategory = 'Git'" :class="{ 'active': activeCategory === 'Git' }" color="neutral"
        variant="link" trailing-icon="i-tabler-brand-git" aria-label="Project Git" />
    </div>

    <FileExplorer ref="fileExplorer" v-show="activeProject && activeCategory === 'Explorer'" :active-path="props.activePath"
      @project-opened="onProjectOpened" @open-file="emit('open-file', $event)"
      @entry-deleted="emit('entry-deleted', $event)" @entry-moved="emit('entry-moved', $event)" />
    <template v-if="activeProject">
      <SearchExplorer v-show="activeCategory === 'Search'" />
      <GitInterface v-show="activeCategory === 'Git'" />
    </template>
    <div v-else class="sidebar-empty">
      <UIcon name="i-tabler-file" />
      <span>{{ emptyMessages[activeCategory] }}</span>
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
  flex-direction: column;
  align-items: center;
  gap: 7px;
  padding: 24px 8px;
  color: var(--ui-text-muted, #94a3b8);
  font-size: 12px;
  text-align: center;
}

.sidebar-empty > :deep(.iconify) {
  width: 24px;
  height: 24px;
  margin-bottom: 5px;
  opacity: 0.5;
}
</style>
