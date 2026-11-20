// @vitest-environment happy-dom
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { mount } from '@vue/test-utils'

const replace = vi.fn()

vi.mock('vue-router', () => ({
  useRoute: () => ({ path: '/a', query: {}, params: {} }),
  useRouter: () => ({ replace }),
}))

vi.mock('@/core/screens', () => ({
  screens: [
    {
      path: '/a', to: '/a', label: 'A', match: ['/a'], sheet: '', access: '',
      component: { template: '<div><input class="probe" /></div>' },
    },
    {
      path: '/b', to: '/b', label: 'B', match: ['/b'], sheet: '', access: '',
      component: { template: '<div>B</div>' },
    },
  ],
  screenIndexOf: () => 0,
}))

import ScreensDeck from '@/components/layout/ScreensDeck.vue'

describe('ScreensDeck keyboard handling', () => {
  beforeEach(() => replace.mockClear())

  function activeIndex(w: ReturnType<typeof mount>): number {
    return w.findAll('.slide:not(.spacer)').findIndex((slide) => slide.classes().includes('active'))
  }

  it('never steals arrow keys from inputs inside a slide', async () => {
    const w = mount(ScreensDeck)
    expect(activeIndex(w)).toBe(0)

    await w.find('.probe').trigger('keydown', { key: 'ArrowRight' })
    expect(activeIndex(w)).toBe(0)
    expect(replace).not.toHaveBeenCalled()
  })

  it('still slides with arrow keys when the deck itself is focused', async () => {
    const w = mount(ScreensDeck)
    await w.find('.deck').trigger('keydown', { key: 'ArrowRight' })
    expect(activeIndex(w)).toBe(1)
  })

  it('leaves touch panning native but drags the deck with a mouse', async () => {
    const w = mount(ScreensDeck)
    const deck = w.find('.deck')

    // Touch: native panning owns the gesture; the pointer fallback ignores it.
    await deck.trigger('pointerdown', { pointerType: 'touch', button: 0, clientX: 100, clientY: 10, pointerId: 1 })
    await deck.trigger('pointermove', { pointerType: 'touch', clientX: 40, clientY: 10, pointerId: 1 })
    expect(deck.classes()).not.toContain('dragging')
    await deck.trigger('pointerup', { pointerType: 'touch', clientX: 40, clientY: 10, pointerId: 1 })
    expect(replace).not.toHaveBeenCalled()

    // Mouse: there is no native drag-to-scroll, so pointer events pan the deck.
    await deck.trigger('pointerdown', { pointerType: 'mouse', button: 0, clientX: 100, clientY: 10, pointerId: 2 })
    await deck.trigger('pointermove', { pointerType: 'mouse', clientX: 40, clientY: 10, pointerId: 2 })
    expect(deck.classes()).toContain('dragging')
    await deck.trigger('pointerup', { pointerType: 'mouse', clientX: 40, clientY: 10, pointerId: 2 })
    expect(deck.classes()).not.toContain('dragging')
    expect(replace).toHaveBeenCalledWith(expect.objectContaining({ path: '/b' }))
  })

  it('flips one card per horizontal touchpad gesture, ignores vertical scroll', async () => {
    const w = mount(ScreensDeck)
    const deck = w.find('.deck')
    await deck.trigger('wheel', { deltaX: 1, deltaY: 40 })
    expect(replace).not.toHaveBeenCalled()
    await deck.trigger('wheel', { deltaX: 40, deltaY: 2 })
    expect(replace).toHaveBeenCalledWith(expect.objectContaining({ path: '/b' }))
  })

  it('flips one card on a horizontal touch swipe', async () => {
    const w = mount(ScreensDeck)
    const deck = w.find('.deck')
    await deck.trigger('touchstart', { touches: [{ clientX: 220, clientY: 100 }] })
    await deck.trigger('touchmove', { touches: [{ clientX: 80, clientY: 104 }] })
    await deck.trigger('touchend', { touches: [] })
    expect(replace).toHaveBeenCalledWith(expect.objectContaining({ path: '/b' }))
  })

  it('no longer renders the deck meta row or the dots', () => {
    const w = mount(ScreensDeck)
    expect(w.find('.deck-meta').exists()).toBe(false)
    expect(w.find('.dots').exists()).toBe(false)
  })

  it('flanks the deck with two invisible spacer slides outside card indexing', async () => {
    const w = mount(ScreensDeck)
    expect(w.findAll('.slide.spacer')).toHaveLength(2)
    expect(w.findAll('.slide:not(.spacer)')).toHaveLength(2)
    // Arrow-key navigation still addresses real cards only.
    await w.find('.deck').trigger('keydown', { key: 'ArrowRight' })
    expect(activeIndex(w)).toBe(1)
  })
})
