<script setup lang="ts">
// Internal share dialog: mint review links for a content item and manage the
// existing ones. The raw token is returned once on creation and never listed.
import { ref, watch } from 'vue'
import api from '@/api'
import { t } from '@/core/i18n'
import Dialog from '@/components/overlays/Dialog.vue'
import type { ReviewDecision, ReviewLinkCreated, ReviewLinkSummary } from '@/api/contract'

const open = defineModel<boolean>({ default: false })
const props = defineProps<{ contentId: string }>()

const links = ref<ReviewLinkSummary[]>([])
const loading = ref(false)
const loadError = ref('')
const creating = ref(false)
const createError = ref('')
const created = ref<ReviewLinkCreated | null>(null)
const copied = ref(false)
const revokingId = ref('')
const revokeError = ref('')
const expiresHours = ref(72)

function errorText(error: unknown): string {
  return error instanceof Error ? error.message : String(error)
}

function formatStamp(stamp: string): string {
  const date = new Date(stamp)
  return Number.isNaN(date.getTime())
    ? stamp
    : date.toLocaleString(undefined, {
        year: 'numeric',
        month: 'short',
        day: 'numeric',
        hour: '2-digit',
        minute: '2-digit',
      })
}

async function loadLinks(): Promise<void> {
  if (!props.contentId) return
  loading.value = true
  loadError.value = ''
  try {
    links.value = await api.listReviewLinks(props.contentId)
  } catch (error) {
    loadError.value = errorText(error)
  } finally {
    loading.value = false
  }
}

watch(
  open,
  (isOpen) => {
    if (!isOpen) {
      created.value = null
      copied.value = false
      return
    }
    created.value = null
    createError.value = ''
    revokeError.value = ''
    void loadLinks()
  },
  { immediate: true },
)

watch(() => props.contentId, () => {
  if (open.value) void loadLinks()
})

async function createLink(): Promise<void> {
  if (creating.value || !props.contentId) return
  creating.value = true
  createError.value = ''
  try {
    const link = await api.createReviewLink(props.contentId, {
      expiresHours: expiresHours.value,
    })
    created.value = link
    copied.value = false
    await loadLinks()
  } catch (error) {
    createError.value = errorText(error)
  } finally {
    creating.value = false
  }
}

async function copyCreated(): Promise<void> {
  if (!created.value) return
  try {
    await navigator.clipboard.writeText(created.value.url)
    copied.value = true
    window.setTimeout(() => { copied.value = false }, 1500)
  } catch {
    createError.value = t('review.copyFailed')
  }
}

async function revoke(link: ReviewLinkSummary): Promise<void> {
  if (revokingId.value) return
  revokingId.value = link.id
  revokeError.value = ''
  try {
    await api.revokeReviewLink(link.id)
    await loadLinks()
  } catch (error) {
    revokeError.value = errorText(error)
  } finally {
    revokingId.value = ''
  }
}

function isExpired(link: ReviewLinkSummary): boolean {
  return new Date(link.expiresAt).getTime() <= Date.now()
}

function linkState(link: ReviewLinkSummary): string {
  if (link.revoked) return t('review.revoked')
  if (isExpired(link)) return t('review.expired')
  return t('review.active')
}

function decisionLabel(decision: ReviewDecision | null): string {
  if (decision === 'approved') return t('review.statusApproved')
  if (decision === 'changes_requested') return t('review.statusChanges')
  return t('review.awaitingDecision')
}
</script>

<template>
  <Dialog v-model="open" :title="t('review.shareTitle')">
    <div class="grid gap-4">
      <p class="m-0 text-sm text-muted">{{ t('review.shareHint') }}</p>

      <div class="grid gap-2.5 sm:flex sm:items-end sm:flex-wrap">
        <label class="grid gap-1 text-sm font-semibold" for="review-expiry">
          {{ t('review.expiry') }}
          <select id="review-expiry" v-model.number="expiresHours" class="field" :disabled="creating">
            <option :value="24">{{ t('review.expiry24') }}</option>
            <option :value="72">{{ t('review.expiry72') }}</option>
            <option :value="168">{{ t('review.expiry168') }}</option>
            <option :value="720">{{ t('review.expiry720') }}</option>
          </select>
        </label>
        <button
          type="button"
          class="btn btn-primary w-auto"
          data-testid="review-create-link"
          :disabled="creating"
          @click="createLink"
        >{{ creating ? t('review.creating') : t('review.createLink') }}</button>
      </div>
      <p v-if="createError" class="m-0 text-sm text-danger" role="alert">{{ createError }}</p>

      <div
        v-if="created"
        class="grid gap-2 border border-accent-line rounded-card bg-accent-wash/40 p-3.5"
        data-testid="review-created-link"
      >
        <strong class="text-sm">{{ t('review.createdOnce') }}</strong>
        <div class="flex flex-wrap items-center gap-2">
          <input
            class="field flex-1 min-w-0"
            :value="created.url"
            readonly
            data-testid="review-created-url"
            :aria-label="t('review.createdLink')"
            @focus="($event.target as HTMLInputElement).select()"
          />
          <button type="button" class="btn w-auto" data-testid="review-copy-link" @click="copyCreated">
            {{ copied ? t('review.copied') : t('review.copy') }}
          </button>
        </div>
        <p class="m-0 text-xs-plus text-muted">{{ t('review.expires', { date: formatStamp(created.expiresAt) }) }}</p>
      </div>

      <section class="grid gap-2">
        <div class="flex items-center justify-between gap-2 flex-wrap">
          <h4 class="m-0 text-base font-bold">{{ t('review.existingLinks') }}</h4>
          <button type="button" class="btn w-auto" :disabled="loading" @click="loadLinks">
            {{ t('review.refresh') }}
          </button>
        </div>
        <p v-if="loading" class="m-0 text-sm text-muted">{{ t('review.loadingLinks') }}</p>
        <p v-else-if="loadError" class="m-0 text-sm text-danger" role="alert">{{ loadError }}</p>
        <p v-else-if="!links.length" class="m-0 text-sm text-muted">{{ t('review.noLinks') }}</p>
        <ul v-else class="list-none p-0 m-0 grid gap-2">
          <li
            v-for="link in links"
            :key="link.id"
            class="grid gap-1.5 border border-line rounded-card p-3"
            data-testid="review-link-row"
          >
            <div class="flex items-center justify-between gap-2 flex-wrap">
              <strong class="text-sm">{{ link.id }}</strong>
              <span class="chip">{{ linkState(link) }}</span>
            </div>
            <p class="m-0 text-xs-plus text-muted">
              {{ t('review.createdAt', { date: formatStamp(link.createdAt) }) }}
              · {{ t('review.expiresAt', { date: formatStamp(link.expiresAt) }) }}
            </p>
            <p class="m-0 text-xs-plus text-muted">
              {{ t('review.commentCount', { n: link.commentCount }) }}
              · {{ decisionLabel(link.decision) }}
              <template v-if="link.allowDownload"> · {{ t('review.downloadAllowed') }}</template>
            </p>
            <div v-if="!link.revoked" class="flex justify-end">
              <button
                type="button"
                class="btn w-auto"
                data-testid="review-revoke"
                :disabled="revokingId === link.id"
                @click="revoke(link)"
              >{{ revokingId === link.id ? t('review.revoking') : t('review.revoke') }}</button>
            </div>
          </li>
        </ul>
        <p v-if="revokeError" class="m-0 text-sm text-danger" role="alert">{{ revokeError }}</p>
      </section>
    </div>
  </Dialog>
</template>
