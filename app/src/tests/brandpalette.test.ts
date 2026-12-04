// @vitest-environment happy-dom
// Brand palette cards: roles, samples and copy buttons.
import { afterEach, describe, expect, it, vi } from 'vitest'
import { mount } from '@vue/test-utils'
import { QueryClient, VueQueryPlugin } from '@tanstack/vue-query'
import BrandPage from '@/pages/BrandPage.vue'
import router from '@/app/router'
import * as api from '@/mock/api'
import type { Brand } from '@/mock/db'

function brand(patch: Partial<Brand>): Brand {
  return {
    channel: '', positioning: '', slogan: '', audience: '', voice: '',
    dos: [], donts: [], palette: [], fonts: [], logos: [], moodboard: [],
    coverDesktop: '', coverMobile: '', radius: 12, fillOpacity: 100, strokeWidth: 1, shadow: 'soft', ...patch,
  }
}

function mountWithPlugins(component: unknown) {
  const qc = new QueryClient({ defaultOptions: { queries: { retry: false } } })
  return mount(component as never, {
    global: { plugins: [router, [VueQueryPlugin, { queryClient: qc }]] },
  })
}

/** BrandPage mounted on /brand, waiting until setup loaded so inputs are enabled. */
async function openBrandPage() {
  await router.push('/brand')
  await router.isReady()
  const w = mountWithPlugins(BrandPage)
  await vi.waitFor(() => {
    const input = w.find('.palette-field input.field')
    expect(input.exists()).toBe(true)
    expect(input.attributes('disabled')).toBeUndefined()
  }, { timeout: 8000 })
  return w
}

afterEach(async () => {
  // Tests in this file mutate the shared in-memory brand: restore a known kit.
  await api.saveBrand(brand({ palette: ['#111111', '#555555', '#999999', '#CCCCCC'] })).catch(() => undefined)
})

describe('brand palette cards', () => {
  it('renders four palette cards with roles, samples and copy buttons', async () => {
    const w = await openBrandPage()

    const cards = w.findAll('.palette-card')
    expect(cards).toHaveLength(4)
    for (const card of cards) {
      const tile = card.find('.palette-tile')
      expect(tile.exists()).toBe(true)
      expect(tile.find('.palette-tile-role').exists()).toBe(true)
      expect(tile.find('.palette-tile-sample').exists()).toBe(true)
      expect(card.find('.palette-copy').exists()).toBe(true)
    }
    expect(w.text()).toContain('buttons, links, nav')
    w.unmount()
  }, 15000)
})
