<script setup lang="ts">
import { ref } from 'vue'

const open = defineModel<boolean>('open', { default: false })
const categories = [
  { label: 'General', icon: 'i-tabler-settings' },
  { label: 'Editor', icon: 'i-tabler-code' },
  { label: 'Appearance', icon: 'i-tabler-palette' },
  { label: 'Files & Explorer', icon: 'i-tabler-folder' },
  { label: 'Terminal', icon: 'i-tabler-terminal' },
  { label: 'Keybindings', icon: 'i-tabler-keyboard' },
  { label: 'Extensions', icon: 'i-tabler-square-plus-2' },
  
] as const
const activeCategory = ref<typeof categories[number]['label']>('Appearance')
</script>

<template>
  <UModal
    v-model:open="open"
    title="Settings"
    :ui="{
      overlay: 'settings-overlay',
      content: 'settings-modal',
      header: 'settings-header',
      body: 'settings-body',
    }"
  >
    <template #body>
      <nav class="settings-sidebar" aria-label="Settings categories">
        <UButton
          v-for="category in categories"
          :key="category.label"
          :icon="category.icon"
          color="neutral"
          variant="ghost"
          class="settings-category"
          :class="{ 'settings-category-active': activeCategory === category.label }"
          :aria-current="activeCategory === category.label ? 'page' : undefined"
          @click="activeCategory = category.label"
        >
          {{ category.label }}
        </UButton>
      </nav>

      <section class="settings-content" aria-labelledby="settings-category-heading" tabindex="0">
        <h2 id="settings-category-heading">{{ activeCategory }}</h2>
        <p v-if="activeCategory === 'Appearance'">Appearance settings will go here.</p>
        <p v-else>Editor settings will go here.</p>
      </section>
    </template>
  </UModal>
</template>

<!-- UModal teleports its content outside the workspace. -->
<style>
.settings-overlay {
  background: rgb(0 0 0 / 55%);
}

.settings-modal {
  width: 90vw;
  max-width: 1100px;
  height: 85dvh;
  max-height: 85dvh;
  overflow: hidden;
  color: var(--ui-text);
  background: var(--lux-glass-bg);
  backdrop-filter: blur(var(--lux-glass-blur));
  -webkit-backdrop-filter: blur(var(--lux-glass-blur));
  border: 1px solid var(--lux-glass-border);
  border-radius: var(--lux-panel-radius);
  box-shadow: 0 24px 80px rgb(0 0 0 / 40%);
}

.settings-header {
  flex-shrink: 0;
  background: var(--lux-glass-header);
  border-bottom: 1px solid var(--lux-glass-border);
}

.settings-body {
  display: flex;
  flex: 1;
  min-height: 0;
  padding: 0;
  overflow: hidden;
}

.settings-sidebar {
  display: flex;
  flex-direction: column;
  gap: 4px;
  flex: 0 0 clamp(130px, 20vw, 200px);
  padding: 12px 8px;
  overflow-y: auto;
  background: var(--lux-glass-header);
  border-right: 1px solid var(--lux-glass-border);
}

.settings-category {
  width: 100%;
  justify-content: flex-start;
  color: var(--ui-text-muted);
}

.settings-category:hover {
  background: var(--lux-hover);
}

.settings-category-active,
.settings-category-active:hover {
  color: var(--ui-text-highlighted);
  background: var(--lux-selected);
}

.settings-content {
  flex: 1;
  min-width: 0;
  padding: 24px;
  overflow-y: auto;
}

.settings-content h2 {
  margin: 0 0 8px;
  color: var(--ui-text-highlighted);
  font-size: 18px;
  font-weight: 600;
}

.settings-content p {
  margin: 0;
  color: var(--ui-text-muted);
  font-size: 14px;
}
</style>
