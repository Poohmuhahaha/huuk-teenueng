<script setup lang="ts">
// Publish the current content to the workspace's connected Facebook Page.
// This is a Meta MVP: Instagram/TikTok/YouTube need separate drivers.
import { ref, watch } from 'vue'
import api from '@/api'
import { t } from '@/core/i18n'
import Dialog from '@/components/overlays/Dialog.vue'
import type { SocialPublishResult } from '@/api/contract'

const open = defineModel<boolean>({ default: false })
const props = defineProps<{ contentId: string; title: string; excerpt?: string }>()

const message = ref('')
const link = ref('')
const busy = ref(false)
const error = ref('')
const result = ref<SocialPublishResult | null>(null)

function reset(): void {
  const fallback = props.excerpt?.trim()
    ? `${props.title}\n\n${props.excerpt.trim()}`
    : props.title
  message.value = fallback
  link.value = ''
  busy.value = false
  error.value = ''
  result.value = null
}

watch(open, (isOpen) => {
  if (isOpen) reset()
})

async function publish(): Promise<void> {
  if (busy.value) return
  busy.value = true
  error.value = ''
  result.value = null
  try {
    result.value = await api.publishContentSocial(props.contentId, {
      platform: 'facebook',
      message: message.value.trim() || undefined,
      link: link.value.trim() || undefined,
    })
  } catch (e) {
    error.value = e instanceof Error ? e.message : String(e)
  } finally {
    busy.value = false
  }
}
</script>

<template>
  <Dialog v-model="open" :title="t('social.publishTitle')">
    <div class="grid gap-3.5">
      <p class="m-0 text-sm text-muted">{{ t('social.publishHint') }}</p>
      <label class="grid gap-1 text-sm font-semibold" for="social-message">
        {{ t('social.message') }}
      </label>
      <textarea
        id="social-message"
        v-model="message"
        class="field"
        rows="6"
        maxlength="60000"
        :disabled="busy || Boolean(result)"
        data-testid="social-message"
      />
      <label class="grid gap-1 text-sm font-semibold" for="social-link">
        {{ t('social.link') }}
      </label>
      <input
        id="social-link"
        v-model="link"
        class="field"
        type="url"
        placeholder="https://example.com/post"
        :disabled="busy || Boolean(result)"
        data-testid="social-link"
      />
      <p v-if="error" class="m-0 text-sm text-danger" role="alert">{{ error }}</p>
      <div v-if="result" class="grid gap-1.5 border border-accent-line rounded-card bg-accent-wash/40 p-3.5" data-testid="social-result">
        <strong class="text-sm">{{ t('social.published') }}</strong>
        <a :href="result.url" target="_blank" rel="noopener" class="text-sm break-all">{{ result.url }}</a>
      </div>
      <div class="flex justify-end gap-2">
        <button type="button" class="btn" @click="open = false">{{ t('common.close') }}</button>
        <button
          type="button"
          class="btn btn-primary w-auto"
          :disabled="busy || Boolean(result) || !message.trim()"
          data-testid="social-publish"
          @click="publish"
        >{{ busy ? t('social.publishing') : t('social.publish') }}</button>
      </div>
    </div>
  </Dialog>
</template>
