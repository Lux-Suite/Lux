<script setup lang="ts">
import { computed, ref, useId, watch } from 'vue'

const props = withDefaults(defineProps<{
  currentBranch?: string
  /** Local branch names only, without refs/heads/. */
  existingBranches?: string[]
  /** Configured Git remote names, e.g. ['origin', 'upstream']. */
  remotes?: string[]
  loading?: boolean
  /** Git/backend error. Clear this in the parent before retrying or reopening. */
  error?: string | null
}>(), {
  currentBranch: 'HEAD',
  existingBranches: () => [],
  remotes: () => [],
  loading: false,
  error: null,
})

const emit = defineEmits<{
  create: [request: {
    name: string
    checkout: boolean
    publish: { remote: string; branch: string; setUpstream: true } | null
  }]
}>()

// The parent closes the modal after Git succeeds, leaving failures visible.
const open = defineModel<boolean>('open', { default: false })
const name = ref('')
const checkout = ref(true)
const touched = ref(false)
const publish = ref(false)
const remote = ref('')
const remoteName = ref('')
const effectiveRemoteName = computed(() => remoteName.value || name.value)
const remoteInputId = `${useId()}-remote`
const remoteNameId = `${useId()}-remote-name`
const id = useId()
const inputId = `${id}-name`
const hintId = `${id}-hint`
const validationId = `${id}-validation`

function validateBranchName(value: string): string {
  if (!value) return 'Enter a branch name.'
  if (value === 'HEAD' || value === '@') return 'Choose a different branch name.'
  if (value.startsWith('-')) return 'Branch names cannot start with a dash.'
  if (/[\s\x00-\x20\x7f~^:?*\[\\]/u.test(value)) {
    return 'Avoid spaces, control characters, and ~ ^ : ? * [ or backslash.'
  }
  if (value.includes('..') || value.includes('@{')) {
    return 'Branch names cannot contain .. or @{.'
  }
  if (value.endsWith('.')) return 'Branch names cannot end with a dot.'
  const parts = value.split('/')
  if (parts.some(part => !part || part.startsWith('.') || part.endsWith('.lock'))) {
    return 'Use nonempty path segments that do not start with a dot or end in .lock.'
  }
  return ''
}

const validation = computed(() => {
  const value = name.value
  const invalid = validateBranchName(value)
  if (invalid) return invalid
  if (props.existingBranches.includes(value)) return 'A local branch with this name already exists.'
  if (props.existingBranches.some(branch =>
    branch.startsWith(`${value}/`) || value.startsWith(`${branch}/`),
  )) return 'This name conflicts with an existing local branch path.'
  return ''
})

const visibleValidation = computed(() => touched.value ? validation.value : '')
const remoteValidation = computed(() => {
  if (!publish.value) return ''
  if (!props.remotes.includes(remote.value)) return 'Select a configured remote.'
  return validateBranchName(effectiveRemoteName.value)
})
const canSubmit = computed(() => !validation.value && !remoteValidation.value && !props.loading)

watch(open, (isOpen) => {
  if (!isOpen) return
  name.value = ''
  checkout.value = true
  touched.value = false
  publish.value = false
  remote.value = props.remotes.includes('origin') ? 'origin' : (props.remotes[0] ?? '')
  remoteName.value = ''
}, { immediate: true })

watch(() => props.remotes, (remotes) => {
  if (!remotes.includes(remote.value)) {
    remote.value = remotes.includes('origin') ? 'origin' : (remotes[0] ?? '')
  }
})

function submit() {
  touched.value = true
  if (!canSubmit.value) return
  // Rust must validate again with Git and handle concurrent repository changes.
  emit('create', {
    name: name.value,
    checkout: checkout.value,
    publish: publish.value
      ? { remote: remote.value, branch: effectiveRemoteName.value, setUpstream: true }
      : null,
  })
}
</script>

<template>
  <UModal
    v-model:open="open"
    title="Create branch"
    description="Create a branch from the current commit and optionally publish it."
    :dismissible="!loading"
    :close="loading ? false : {
      color: 'neutral', variant: 'ghost',
      class: 'text-slate-400 hover:text-violet-100 hover:bg-violet-400/10 rounded-md',
    }"
    :ui="{
      overlay: 'bg-black/20 backdrop-blur-sm',
      content: 'lux-branch-modal-surface w-[calc(100vw-32px)] max-w-[420px] rounded-xl border shadow-xl ring-0',
      header: 'min-h-0 px-5 py-4 border-white/10',
      title: 'text-sm font-semibold text-slate-100',
      description: 'mt-1 text-xs text-slate-400',
      body: 'p-0 sm:p-0',
    }"
  >
    <template #body>
      <form class="branch-form" :aria-busy="loading" @submit.prevent="submit">
        <div class="branch-body">
          <div class="branch-source">
            <span class="source-icon"><UIcon name="i-tabler-git-branch" /></span>
            <span class="source-description">
              <span class="source-label">Branch from current commit</span>
              <span class="source-name" :title="currentBranch">{{ currentBranch }}</span>
            </span>
            <span class="local-badge">{{ publish ? 'Local + remote' : 'Local' }}</span>
          </div>

          <div class="name-field">
            <label :for="inputId">Branch name</label>
            <div class="name-input" :class="{ invalid: visibleValidation }">
              <UIcon name="i-tabler-git-branch" />
              <input
                :id="inputId"
                v-model="name"
                type="text"
                placeholder="feature/my-new-feature"
                autocomplete="off"
                autocapitalize="off"
                :spellcheck="false"
                :disabled="loading"
                :aria-invalid="Boolean(visibleValidation)"
                :aria-describedby="visibleValidation ? `${hintId} ${validationId}` : hintId"
                @blur="touched = true"
              >
            </div>
            <p :id="hintId" class="field-hint">Use / to group branches, such as feature/search.</p>
            <p v-if="visibleValidation" :id="validationId" class="field-error" role="alert">
              {{ visibleValidation }}
            </p>
          </div>

          <label class="checkout-option">
            <input v-model="checkout" type="checkbox" :disabled="loading">
            <span>
              <span class="option-title">Switch to branch after creating</span>
              <span class="option-description">Continue working on the new branch.</span>
            </span>
          </label>

          <div class="publish-section">
            <label class="checkout-option">
              <input v-model="publish" type="checkbox" :disabled="loading || !remotes.length">
              <span>
                <span class="option-title">Publish to remote</span>
                <span class="option-description">
                  {{ remotes.length ? 'Push the new branch and set its upstream.' : 'Add a Git remote to enable publishing.' }}
                </span>
              </span>
            </label>

            <div v-if="publish" class="publish-fields">
              <div class="name-field">
                <label :for="remoteInputId">Remote</label>
                <select :id="remoteInputId" v-model="remote" class="remote-select" :disabled="loading">
                  <option v-for="item in remotes" :key="item" :value="item">{{ item }}</option>
                </select>
              </div>
              <div class="name-field">
                <label :for="remoteNameId">Remote branch name</label>
                <div class="name-input">
                  <UIcon name="i-tabler-cloud-upload" />
                  <input
                    :id="remoteNameId" v-model="remoteName" type="text"
                    :placeholder="name || 'Same as local branch'"
                    :disabled="loading" autocomplete="off" autocapitalize="off" :spellcheck="false"
                    :aria-invalid="Boolean(remoteValidation)" :aria-describedby="`${remoteNameId}-hint`"
                  >
                </div>
                <p :id="`${remoteNameId}-hint`" class="field-hint">Leave empty to use the local branch name.</p>
              </div>
              <p v-if="remoteValidation" class="field-error" role="alert">{{ remoteValidation }}</p>
            </div>
          </div>

          <div v-if="error" class="backend-error" role="alert">
            <UIcon name="i-tabler-alert-circle" />
            <span>{{ error }}</span>
          </div>
        </div>

        <footer class="branch-footer">
          <button class="modal-button cancel-button" type="button" :disabled="loading" @click="open = false">
            Cancel
          </button>
          <button class="modal-button create-button" type="submit" :disabled="!canSubmit">
            <UIcon :name="loading ? 'i-tabler-loader-2' : 'i-tabler-plus'" :class="{ spinning: loading }" />
            {{ loading ? 'Working…' : publish ? 'Create & publish' : 'Create branch' }}
          </button>
        </footer>
      </form>
    </template>
  </UModal>
</template>

<style scoped>
.branch-form {
  --branch-accent: #b49aff;
  color: #c4c8d5;
  font: 12px / 1.5 system-ui, sans-serif;
}
.branch-body { display: grid; gap: 20px; padding: 16px 20px 20px; }
.branch-source {
  display: flex; align-items: center; gap: 10px; min-width: 0;
  padding: 10px 12px; border: 1px solid rgb(192 180 235 / 9%);
  border-radius: 8px; background: rgb(255 255 255 / 3%);
}
.source-icon {
  display: grid; place-items: center; flex-shrink: 0; width: 30px; height: 30px;
  border-radius: 7px; color: var(--branch-accent); background: rgb(167 139 250 / 10%);
}
.source-description { display: flex; flex: 1; flex-direction: column; min-width: 0; gap: 2px; }
.source-label { color: #8d96ac; font-size: 10px; }
.source-name { overflow: hidden; color: #e0deeb; text-overflow: ellipsis; white-space: nowrap; }
.local-badge {
  flex-shrink: 0; padding: 1px 6px; border: 1px solid rgb(180 154 255 / 16%);
  border-radius: 4px; color: #b6a5db; font-size: 10px; background: rgb(167 139 250 / 6%);
}
.name-field > label { display: block; margin-bottom: 7px; color: #dedee8; font-weight: 500; }
.name-input {
  display: flex; align-items: center; gap: 8px; padding: 0 11px;
  border: 1px solid rgb(192 180 235 / 16%); border-radius: 7px;
  color: #8d96ac; background: rgb(255 255 255 / 4%);
  transition: border-color 140ms ease, box-shadow 140ms ease;
}
.name-input:focus-within { border-color: rgb(180 154 255 / 60%); box-shadow: 0 0 0 3px rgb(167 139 250 / 9%); }
.name-input.invalid { border-color: rgb(240 140 155 / 65%); }
.name-input input {
  width: 100%; min-width: 0; height: 36px; padding: 0; border: 0;
  outline: none; color: #e0deeb; background: transparent; font: inherit;
}
.name-input input::placeholder { color: #616b82; }
.field-hint { margin: 6px 0 0; color: #778298; font-size: 10px; }
.field-error { margin: 6px 0 0; color: #eea0ac; font-size: 11px; }
.checkout-option { display: flex; align-items: flex-start; gap: 9px; cursor: pointer; }
.checkout-option input { flex-shrink: 0; width: 14px; height: 14px; margin: 2px 0 0; accent-color: var(--branch-accent); }
.checkout-option > span { display: flex; flex-direction: column; gap: 2px; }
.option-title { color: #d2cede; }
.option-description { color: #778298; font-size: 11px; }
.backend-error {
  display: flex; align-items: flex-start; gap: 8px; padding: 10px;
  border: 1px solid rgb(240 140 155 / 20%); border-radius: 7px;
  color: #eea0ac; background: rgb(240 140 155 / 6%); overflow-wrap: anywhere;
}
.branch-footer {
  display: flex; flex-wrap: wrap; justify-content: flex-end; gap: 8px; padding: 12px 20px;
  border-top: 1px solid rgb(192 180 235 / 9%); background: rgb(255 255 255 / 2%);
}
.modal-button {
  display: inline-flex; align-items: center; justify-content: center; gap: 7px;
  min-height: 31px; padding: 5px 11px; border: 1px solid rgb(192 180 235 / 14%);
  border-radius: 6px; font: inherit; font-weight: 500; cursor: pointer;
  transition: background-color 140ms ease, border-color 140ms ease;
}
.cancel-button { color: #a9aec0; background: rgb(255 255 255 / 3%); }
.cancel-button:hover:not(:disabled) { color: #e0deeb; background: rgb(255 255 255 / 6%); }
.create-button {
  color: #e0d3ff; border-color: rgb(180 154 255 / 25%);
  background: rgb(167 139 250 / 15%); box-shadow: inset 0 1px 0 rgb(255 255 255 / 4%);
}
.create-button:hover:not(:disabled) { border-color: rgb(180 154 255 / 45%); background: rgb(167 139 250 / 23%); }
.modal-button:disabled { opacity: 0.4; cursor: not-allowed; }
.modal-button:focus-visible,
.checkout-option input:focus-visible { outline: 2px solid var(--branch-accent); outline-offset: 3px; }
.iconify { flex-shrink: 0; width: 16px; height: 16px; }
.spinning { animation: spin 900ms linear infinite; }
@keyframes spin { to { transform: rotate(360deg); } }
@media (prefers-reduced-motion: reduce) {
  .modal-button, .name-input { transition: none; }
  .spinning { animation: none; }
}
.publish-section { display: grid; gap: 12px; }
.publish-fields { display: grid; gap: 12px; padding-left: 23px; }
.remote-select {
  width: 100%; height: 36px; padding: 0 10px; border: 1px solid rgb(192 180 235 / 16%);
  border-radius: 7px; color: #e0deeb; background: rgb(255 255 255 / 4%); font: inherit;
  color-scheme: dark;
}
.remote-select:focus-visible { outline: 2px solid var(--branch-accent); outline-offset: 2px; }
</style>

<!-- Portal content lives outside the component tree; use a unique global class. -->
<style>
.lux-branch-modal-surface {
  background: var(--lux-surface-floating, rgb(42 49 67 / 78%));
  border-color: var(--lux-glass-border, rgb(255 255 255 / 14%));
  backdrop-filter: blur(24px) saturate(130%);
  -webkit-backdrop-filter: blur(24px) saturate(130%);
}
</style>



