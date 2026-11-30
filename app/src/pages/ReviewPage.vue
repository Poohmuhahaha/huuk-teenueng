<script setup lang="ts">
// Public review view: renders a shared draft at /#/review/{token}. The endpoint
// is unauthenticated, so comments and decisions are open to anyone with the link.
import { computed, ref, watch } from 'vue'
import { useRoute } from 'vue-router'
import api from '@/api'
import type { PublicReview, ReviewComment, ReviewDecision } from '@/api/contract'
import { renderMarkdown } from '@/core/markdown'
import { t } from '@/core/i18n'

const route = useRoute()
const token = computed(() => (typeof route.params.token === 'string' ? route.params.token : ''))

const review = ref<PublicReview | null>(null)
const loading = ref(true)
const missing = ref(false)
const loadError = ref('')

const bodyHtml = computed(() => {
  const raw = review.value?.content.body ?? ''
  const title = review.value?.content.title?.trim() ?? ''
  const lines = raw.split('\n')
  // The page already renders the title; drop a leading duplicate markdown H1.
  if (title && lines[0]?.replace(/^#\s+/, '').trim() === title) {
    lines.shift()
    while (lines[0]?.trim() === '') lines.shift()
  }
  return renderMarkdown(lines.join('\n'))
})
const comments = computed<ReviewComment[]>(() => review.value?.comments ?? [])

const AUTHOR_KEY = 'huuk.review.authorName'

function storedAuthor(): string {
  try {
    return localStorage.getItem(AUTHOR_KEY) ?? ''
  } catch {
    return ''
  }
}

const authorName = ref(storedAuthor())
const commentBody = ref('')
const commentBusy = ref(false)
const commentError = ref('')
const commentNotice = ref('')

const decisionNote = ref('')
const decisionBusy = ref(false)
const decisionError = ref('')
const decisionNotice = ref('')

const canComment = computed(() =>
  Boolean(authorName.value.trim() && commentBody.value.trim()) && !commentBusy.value,
)

function errorText(error: unknown): string {
  return error instanceof Error ? error.message : String(error)
}

function isMissing(error: unknown): boolean {
  const status = (error as { status?: number } | null)?.status
  return status === 404 || /review not found/i.test(errorText(error))
}

async function load(): Promise<void> {
  if (!token.value) {
    missing.value = true
    loading.value = false
    return
  }
  loading.value = true
  missing.value = false
  loadError.value = ''
  try {
    const data = await api.getPublicReview(token.value)
    review.value = data
    decisionNote.value = data.decisionNote
  } catch (error) {
    review.value = null
    if (isMissing(error)) missing.value = true
    else loadError.value = errorText(error)
  } finally {
    loading.value = false
  }
}

watch(token, () => { void load() }, { immediate: true })

async function submitComment(): Promise<void> {
  if (!canComment.value || !review.value) return
  commentBusy.value = true
  commentError.value = ''
  commentNotice.value = ''
  const name = authorName.value.trim()
  try {
    const result = await api.addReviewComment(token.value, {
      authorName: name,
      body: commentBody.value.trim(),
    })
    review.value = { ...review.value, comments: [...review.value.comments, result.comment] }
    commentBody.value = ''
    commentNotice.value = t('review.commentPosted')
    try {
      localStorage.setItem(AUTHOR_KEY, name)
    } catch {
      // Remembering the name is optional.
    }
  } catch (error) {
    commentError.value = errorText(error)
  } finally {
    commentBusy.value = false
  }
}

async function submitDecision(decision: ReviewDecision): Promise<void> {
  if (!review.value || decisionBusy.value) return
  decisionBusy.value = true
  decisionError.value = ''
  decisionNotice.value = ''
  try {
    const result = await api.submitReviewDecision(token.value, {
      decision,
      note: decisionNote.value.trim() || undefined,
    })
    review.value = {
      ...review.value,
      decision: result.decision,
      decisionNote: result.decisionNote,
      decidedAt: result.decidedAt,
    }
    decisionNotice.value = result.decision === 'approved'
      ? t('review.approved')
      : t('review.changesRequested')
  } catch (error) {
    decisionError.value = errorText(error)
  } finally {
    decisionBusy.value = false
  }
}

function decisionLabel(decision: ReviewDecision | null): string {
  if (decision === 'approved') return t('review.statusApproved')
  if (decision === 'changes_requested') return t('review.statusChanges')
  return t('review.awaitingDecision')
}

function formatStamp(stamp: string | null | undefined): string {
  if (!stamp) return ''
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
</script>

<template>
  <div class="max-w-article mx-auto px-4 pt-5 pb-15">
    <header class="flex justify-between items-center gap-3 flex-wrap mb-6">
      <RouterLink class="font-bold no-underline text-inherit" to="/">
        Huuk <span class="text-muted">· Studio</span>
      </RouterLink>
      <RouterLink class="btn w-auto" to="/read">{{ t('review.publicReader') }}</RouterLink>
    </header>

    <div v-if="loading" class="text-muted">{{ t('review.loading') }}</div>

    <div v-else-if="missing" class="card" data-testid="review-not-found">
      <h1>{{ t('review.notFound') }}</h1>
      <p class="text-muted">{{ t('review.notFoundHint') }}</p>
    </div>

    <div v-else-if="loadError" class="card">
      <h1>{{ t('review.loadError') }}</h1>
      <p class="text-muted">{{ loadError }}</p>
      <button type="button" class="btn w-auto" @click="load">{{ t('common.tryAgain') }}</button>
    </div>

    <template v-else-if="review">
      <div class="flex items-center gap-2 flex-wrap text-xs-plus text-muted mb-2">
        <span class="chip">{{ review.workspaceName }}</span>
        <span>{{ t('review.expires', { date: formatStamp(review.expiresAt) }) }}</span>
      </div>

      <article>
        <p class="text-xs-plus text-muted">
          {{ review.content.author }}
          <template v-if="review.content.updatedAt">
            · {{ t('review.updated', { date: formatStamp(review.content.updatedAt) }) }}
          </template>
        </p>
        <h1 class="text-2xl font-bold my-2">{{ review.content.title }}</h1>
        <p v-if="review.content.excerpt" class="text-lg text-muted my-2">{{ review.content.excerpt }}</p>
        <img
          v-if="review.content.heroImageUrl"
          :src="review.content.heroImageUrl"
          :alt="review.content.title"
          class="max-w-full rounded-media my-3"
        />
        <!-- sanitized by renderMarkdown -->
        <div class="markdown" v-html="bodyHtml" />
      </article>

      <section class="card mt-8" aria-labelledby="review-decision-title">
        <div class="flex items-center justify-between gap-2 flex-wrap">
          <h2 id="review-decision-title" class="m-0 text-lg font-bold">{{ t('review.decisionTitle') }}</h2>
          <span class="chip" data-testid="review-decision-state">{{ decisionLabel(review.decision) }}</span>
        </div>
        <p class="text-sm text-muted">{{ t('review.decisionHint') }}</p>
        <p v-if="review.decidedAt" class="text-xs-plus text-muted">
          {{ t('review.decidedAt', { date: formatStamp(review.decidedAt) }) }}
        </p>
        <p
          v-if="review.decisionNote"
          class="text-sm whitespace-pre-line border border-faint rounded-card p-3 bg-wash/40"
        >{{ review.decisionNote }}</p>
        <label class="grid gap-1 text-sm font-semibold" for="review-decision-note">
          {{ t('review.decisionNote') }}
        </label>
        <textarea
          id="review-decision-note"
          v-model="decisionNote"
          class="field"
          rows="2"
          maxlength="2000"
          :placeholder="t('review.decisionNotePlaceholder')"
          :disabled="decisionBusy"
        />
        <div class="flex flex-wrap gap-2">
          <button
            type="button"
            class="btn btn-primary w-auto"
            data-testid="review-approve"
            :disabled="decisionBusy"
            @click="submitDecision('approved')"
          >{{ t('review.approve') }}</button>
          <button
            type="button"
            class="btn w-auto"
            data-testid="review-request-changes"
            :disabled="decisionBusy"
            @click="submitDecision('changes_requested')"
          >{{ t('review.requestChanges') }}</button>
        </div>
        <p v-if="decisionNotice" class="m-0 text-sm text-success" role="status">{{ decisionNotice }}</p>
        <p v-if="decisionError" class="m-0 text-sm text-danger" role="alert">{{ decisionError }}</p>
      </section>

      <section class="mt-8" aria-labelledby="review-comments-title">
        <h2 id="review-comments-title" class="text-lg font-bold mb-2">
          {{ t('review.comments', { n: comments.length }) }}
        </h2>
        <p v-if="!comments.length" class="text-muted text-sm">{{ t('review.noComments') }}</p>
        <ul v-else class="list-none p-0 grid gap-2.5">
          <li
            v-for="comment in comments"
            :key="comment.id"
            class="border border-faint rounded-card bg-surface p-3.5"
            data-testid="review-comment"
          >
            <div class="flex items-center justify-between gap-2 flex-wrap">
              <strong class="text-sm">{{ comment.authorName }}</strong>
              <span class="text-xs-plus text-muted">{{ formatStamp(comment.createdAt) }}</span>
            </div>
            <p class="m-0 mt-1 text-sm whitespace-pre-line">{{ comment.body }}</p>
          </li>
        </ul>

        <form
          class="card mt-4 grid gap-2.5"
          data-testid="review-comment-form"
          @submit.prevent="submitComment"
        >
          <h3 class="m-0 text-base font-bold">{{ t('review.leaveComment') }}</h3>
          <label class="grid gap-1 text-sm font-semibold" for="review-comment-author">
            {{ t('review.yourName') }}
          </label>
          <input
            id="review-comment-author"
            v-model="authorName"
            class="field"
            maxlength="80"
            data-testid="review-comment-author"
            :placeholder="t('review.namePlaceholder')"
            :disabled="commentBusy"
            required
          />
          <label class="grid gap-1 text-sm font-semibold" for="review-comment-body">
            {{ t('review.comment') }}
          </label>
          <textarea
            id="review-comment-body"
            v-model="commentBody"
            class="field"
            rows="3"
            maxlength="4000"
            data-testid="review-comment-body"
            :placeholder="t('review.commentPlaceholder')"
            :disabled="commentBusy"
            required
          />
          <div class="flex items-center justify-between gap-2 flex-wrap">
            <span class="text-xs-plus text-muted">{{ commentBody.length }} / 4000</span>
            <button
              type="submit"
              class="btn btn-primary w-auto"
              data-testid="review-comment-submit"
              :disabled="!canComment"
            >{{ commentBusy ? t('review.posting') : t('review.postComment') }}</button>
          </div>
          <p v-if="commentNotice" class="m-0 text-sm text-success" role="status">{{ commentNotice }}</p>
          <p v-if="commentError" class="m-0 text-sm text-danger" role="alert">{{ commentError }}</p>
        </form>
      </section>
    </template>
  </div>
</template>
