// @vitest-environment happy-dom
// Review hub: public share page (content, comments, decision) and the internal
// share modal (create + revoke links) against the in-memory API.
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { mount } from '@vue/test-utils'
import { createMemoryHistory, createRouter } from 'vue-router'
import ReviewPage from '@/pages/ReviewPage.vue'
import ReviewShareModal from '@/components/review/ReviewShareModal.vue'
import * as api from '@/mock/api'
import { setup } from '@/mock/db'

async function mountReviewPage(token: string) {
  const router = createRouter({
    history: createMemoryHistory(),
    routes: [
      { path: '/', component: { template: '<div />' } },
      { path: '/read', component: { template: '<div />' } },
      { path: '/review/:token', component: ReviewPage },
    ],
  })
  await router.push(`/review/${token}`)
  await router.isReady()
  const w = mount(ReviewPage, { global: { plugins: [router] } })
  return { w, router }
}

beforeEach(() => {
  setup.authRequired = false
})

describe('public review page', () => {
  it('renders the shared content and comments, and accepts a new comment', async () => {
    const link = await api.createReviewLink('c-bts')
    await api.addReviewComment(link.token, {
      authorName: 'Client One',
      body: 'Please tighten the intro.',
    })

    const { w } = await mountReviewPage(link.token)
    await vi.waitFor(
      () => expect(w.text()).toContain('Behind the scenes: the February shoot'),
      { timeout: 5000 },
    )
    expect(w.text()).toContain('Client One')
    expect(w.text()).toContain('Please tighten the intro.')
    expect(w.find('.markdown').html()).toContain('<h2>Shot list</h2>')

    await w.find('[data-testid="review-comment-author"]').setValue('Client Two')
    await w.find('[data-testid="review-comment-body"]').setValue('Can we add a caption?')
    await w.find('[data-testid="review-comment-form"]').trigger('submit')

    await vi.waitFor(
      () => expect(w.text()).toContain('Can we add a caption?'),
      { timeout: 5000 },
    )
    expect(w.text()).toContain('Client Two')

    const fresh = await api.getPublicReview(link.token)
    expect(fresh.comments.some((comment) => comment.body === 'Can we add a caption?')).toBe(true)
    w.unmount()
  })

  it('records an approval from the public page', async () => {
    const link = await api.createReviewLink('c-bts')
    const { w } = await mountReviewPage(link.token)

    await vi.waitFor(
      () => expect(w.find('[data-testid="review-approve"]').exists()).toBe(true),
      { timeout: 5000 },
    )
    await w.find('#review-decision-note').setValue('Looks great')
    await w.find('[data-testid="review-approve"]').trigger('click')

    await vi.waitFor(
      () => expect(w.find('[data-testid="review-decision-state"]').text()).toBe('Approved'),
      { timeout: 5000 },
    )
    const fresh = await api.getPublicReview(link.token)
    expect(fresh.decision).toBe('approved')
    expect(fresh.decisionNote).toBe('Looks great')
    w.unmount()
  })

  it('shows the not-found state for a revoked link', async () => {
    const link = await api.createReviewLink('c-bts')
    await api.revokeReviewLink(link.id)
    const { w } = await mountReviewPage(link.token)

    await vi.waitFor(
      () => expect(w.find('[data-testid="review-not-found"]').exists()).toBe(true),
      { timeout: 5000 },
    )
    expect(w.text()).toContain('Review link not found')
    w.unmount()
  })
})

describe('review share modal', () => {
  it('creates a link once, lists it without the token, and revokes it', async () => {
    const w = mount(ReviewShareModal, {
      props: { contentId: 'c-welcome', modelValue: true },
    })

    await vi.waitFor(
      () => expect(w.find('[data-testid="review-create-link"]').exists()).toBe(true),
      { timeout: 5000 },
    )
    await w.find('[data-testid="review-create-link"]').trigger('click')

    await vi.waitFor(
      () => expect(w.find('[data-testid="review-created-url"]').exists()).toBe(true),
      { timeout: 5000 },
    )
    const url = (w.find('[data-testid="review-created-url"]').element as HTMLInputElement).value
    expect(url).toContain('/#/review/')
    const token = url.split('/#/review/')[1]
    expect(token).toHaveLength(64)

    const rows = await api.listReviewLinks('c-welcome')
    expect(rows).toHaveLength(1)
    expect(rows.some((row) => 'token' in row)).toBe(false)

    await w.find('[data-testid="review-revoke"]').trigger('click')

    await vi.waitFor(async () => {
      const after = await api.listReviewLinks('c-welcome')
      expect(after[0]?.revoked).toBe(true)
    }, { timeout: 5000 })
    await vi.waitFor(() => expect(w.text()).toContain('Revoked'), { timeout: 5000 })
    w.unmount()
  })
})

describe('router', () => {
  it('registers /review/:token as a standalone public route', async () => {
    const { default: router } = await import('@/app/router')
    const resolved = router.resolve('/review/abc123')
    expect(resolved.meta.public).toBe(true)
    expect(resolved.meta.standalone).toBe(true)
  })
})
