<script setup lang="ts">
// Card-slide navigation: every screen lives on one horizontal track.
// Drag / touch / arrow keys / dots slide the deck; the URL follows the slide.
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import { animate } from 'motion-v'
import { screens } from '@/core/screens'
import type { Screen } from '@/core/screens'
import { WARM_SCREEN_EVENT, deckFull, deckPeek } from '@/core/deck'
import { currentRole } from '@/core/auth'
import { getRememberedTab } from '@/core/subnav'
import NotFoundPage from '@/pages/NotFoundPage.vue'

const route = useRoute()
const router = useRouter()

// Client accounts get a one-card deck (their Content Studio); staff see the
// whole journey. `currentRole` is plain session state, so this stays
// query-client free for unit tests.
const visible = computed<Screen[]>(() =>
  currentRole.value === 'Client'
    ? screens.filter((s) => s.match.some((m) => m.startsWith('/content')))
    : screens,
)

/** Segment match: '/plan' matches '/plan' and '/plan/…', never '/plans'. */
function matches(m: string, path: string): boolean {
  if (m === '/') return path === '/'
  return path === m || path.startsWith(m + '/')
}

function visibleIndexOf(path: string): number {
  return visible.value.findIndex((s) => s.match.some((m) => matches(m, path)))
}

/** True when the current path matches no screen (renders the 404 card). */
const notFound = computed(() => visibleIndexOf(route.path) < 0)

/** Route params a screen consumes. No screen takes params today (the planner
 * month travels via navDate + query), so this always returns {} — kept as the
 * single call-site for page props. */
function pageProps(_s: Screen): Record<string, unknown> {
  return {}
}
const track = ref<HTMLElement | null>(null)
const rail = ref<HTMLElement | null>(null)
// Start on the route's card (not card 0) so the first paint never flashes
// the wrong hub before the mount scroll runs.
const index = ref(notFound.value ? 0 : visibleIndexOf(route.path))
const full = ref(false)

// Performance optimization: mount the active slide plus its immediate left/right
// neighbors, and keep slides the user has already visited mounted. Tearing down
// the heavy Studio editor while mounting Dashboard caused a multi-hundred-ms
// long task during navigation; keeping visited slides alive makes return trips
// and neighbouring slides cheap.
const visited = ref<Set<number>>(new Set())
let warmId: number | ReturnType<typeof setTimeout> | undefined
let warmNeighborsTimer: number | undefined
let warmAllTimer: number | undefined
let warmAllIdle: number | undefined

function markVisited(i: number): void {
  if (i < 0 || visited.value.has(i)) return
  const next = new Set(visited.value)
  next.add(i)
  visited.value = next
}

function shouldRender(i: number): boolean {
  // The active screen is always rendered; other screens mount only once the
  // user has reached them. Pre-mounting a neighbour here made the *incoming*
  // transition pay for a heavy neighbour (Content Studio was the worst
  // offender); neighbours are warmed after the slide settles.
  return i === index.value || visited.value.has(i)
}

/** Warm the left/right neighbours after the current slide has settled, so the
 * next navigation is cheap without mounting a heavy screen mid-animation. */
function scheduleWarmNeighbors(center: number): void {
  window.clearTimeout(warmNeighborsTimer)
  const warm = (): void => {
    markVisited(center - 1)
    markVisited(center + 1)
  }
  const idle = (window as Window & {
    requestIdleCallback?: (cb: () => void, opts?: { timeout: number }) => number
  }).requestIdleCallback
  warmNeighborsTimer = window.setTimeout(() => {
    if (idle) idle(warm, { timeout: 900 })
    else warm()
  }, 650)
}

// Publish the full-page state so pages can reflow (e.g. calendar 2 columns).
watch(full, (value) => { deckFull.value = value }, { immediate: true })
let settle = 0

function prefersReduced(): boolean {
  return window.matchMedia?.('(prefers-reduced-motion: reduce)').matches ?? false
}

// Full-page toggle — GPU-composited container FLIP animation: transforms
// the card box from the deck slot into the full page (and back) via transform
// (scale + translate) to prevent layout reflows and stutter at 60-120fps.
type FullAnim = ReturnType<typeof animate>
let fullAnim: FullAnim | null = null
let fullBusy = false

function raf(): Promise<void> {
  return new Promise((resolve) => requestAnimationFrame(() => resolve()))
}

async function setFull(on: boolean, fromIndex?: number): Promise<void> {
  if (fullBusy || full.value === on) return
  const el = track.value
  const card = slides()[fromIndex ?? index.value]?.querySelector<HTMLElement>('.slide-card') ?? null
  if (!el || !card || prefersReduced()) {
    full.value = on
    await nextTick()
    if (!on) scrollToIndex(index.value, false)
    return
  }

  fullBusy = true
  fullAnim?.stop()
  fullAnim = null

  const first = card.getBoundingClientRect()
  const deckRect = el.getBoundingClientRect()

  const pin = (rect: { top: number; left: number; width: number; height: number }, initialTransform?: string): void => {
    card.style.position = 'fixed'
    card.style.top = `${rect.top}px`
    card.style.left = `${rect.left}px`
    card.style.width = `${rect.width}px`
    card.style.height = `${rect.height}px`
    card.style.margin = '0'
    card.style.zIndex = '20'
    card.style.transformOrigin = 'top left'
    card.style.willChange = 'transform, opacity'
    if (initialTransform) card.style.transform = initialTransform
  }
  const unpin = (): void => {
    for (const prop of ['position', 'top', 'left', 'width', 'height', 'margin', 'z-index', 'will-change', 'transform', 'transform-origin']) {
      card.style.removeProperty(prop)
    }
  }

  let startTransform = 'translate3d(0, 0, 0) scale(1, 1)'
  let targetTransform = 'translate3d(0, 0, 0) scale(1, 1)'

  if (on) {
    full.value = true
    const target = {
      top: deckRect.top,
      left: deckRect.left,
      width: Math.max(1, deckRect.width),
      height: Math.max(1, deckRect.height),
    }
    const dx = first.left - target.left
    const dy = first.top - target.top
    const sx = Math.max(0.01, first.width / target.width)
    const sy = Math.max(0.01, first.height / target.height)
    startTransform = `translate3d(${dx}px, ${dy}px, 0) scale(${sx}, ${sy})`
    targetTransform = 'translate3d(0, 0, 0) scale(1, 1)'
    pin(target, startTransform)
    el.classList.add('fading')
  } else {
    full.value = false
    await nextTick()
    scrollToIndex(index.value, false)
    await raf()
    const slot = card.getBoundingClientRect()
    const dx = slot.left - first.left
    const dy = slot.top - first.top
    const sx = Math.max(0.01, slot.width / Math.max(1, first.width))
    const sy = Math.max(0.01, slot.height / Math.max(1, first.height))
    startTransform = 'translate3d(0, 0, 0) scale(1, 1)'
    targetTransform = `translate3d(${dx}px, ${dy}px, 0) scale(${sx}, ${sy})`
    pin(first, startTransform)
  }

  await raf()
  const a = animate(
    card,
    {
      transform: [startTransform, targetTransform],
    },
    { duration: on ? 0.36 : 0.3, ease: [0.22, 1, 0.36, 1] },
  )
  fullAnim = a
  a.finished
    .then(async () => {
      if (fullAnim !== a) return
      fullAnim = null
      el.classList.remove('fading')
      unpin()
      fullBusy = false
    })
    .catch(() => {
      el.classList.remove('fading')
      unpin()
      fullBusy = false
    })
}

function slides(): HTMLElement[] {
  // Edge spacers are layout only — every index in this file addresses real
  // cards, so they are excluded here.
  return track.value ? Array.from(track.value.querySelectorAll<HTMLElement>('.slide:not(.spacer)')) : []
}

// scroll-padding keeps a 1-column peek on the leading edge (12.5vw on desktop, 10px on phone)
function padOf(el: HTMLElement): number {
  return Number.parseFloat(window.getComputedStyle(el).scrollPaddingLeft) || 0
}

function nearestIndex(): number {
  const el = track.value
  if (!el) return index.value
  const pad = padOf(el)
  let best = index.value
  let bestDist = Number.POSITIVE_INFINITY
  slides().forEach((s, i) => {
    if (s.offsetWidth === 0) return // collapsed slides share an offsetLeft
    // Mirror scrollToIndex's clamp: the first card snaps at 0, so without the
    // max() it could never be nearest and a drag there snapped back.
    const d = Math.abs(Math.max(0, s.offsetLeft - pad) - el.scrollLeft)
    if (d < bestDist) {
      bestDist = d
      best = i
    }
  })
  return best
}

// Programmatic navigation is a compositor-friendly FLIP: the scroll container
// jumps to the target instantly, while the rail holds the previous visual
// position and slides back to zero. Native smooth scroll and per-frame
// scrollLeft writes are visibly choppier on Firefox; a transform animation
// keeps the slide off the main thread, so mounting a heavy screen cannot
// stall it.
let slideAnim: Animation | null = null
let snapRestore = 0
let animating = false

function railOffset(): number {
  const el = rail.value
  if (!el) return 0
  const t = window.getComputedStyle(el).transform
  if (!t || t === 'none') return 0
  return new DOMMatrixReadOnly(t).m41
}

function restoreSnap(): void {
  window.clearTimeout(snapRestore)
  snapRestore = window.setTimeout(() => {
    if (track.value) track.value.style.scrollSnapType = ''
  }, 60)
}

/** Cancel any tween and park the scroll container where the deck currently
 * looks, so a new slide starts from the visible position without a jump. */
function settleVisual(): number {
  const el = track.value
  // A positive rail offset moves content right, so it reveals an earlier
  // content coordinate than scrollLeft.
  const visual = el ? el.scrollLeft - railOffset() : 0
  if (slideAnim) {
    slideAnim.onfinish = null
    slideAnim.cancel()
    slideAnim = null
  }
  if (rail.value) rail.value.style.transform = ''
  if (el) {
    // Flush the old transform out of the scrollable overflow before parking.
    if (rail.value) void rail.value.offsetWidth
    el.scrollLeft = visual
  }
  animating = false
  return visual
}

function scrollToIndex(i: number, smooth = true): void {
  const el = track.value
  const target = slides()[i]
  if (!el || !target) return
  const left = Math.max(0, target.offsetLeft - padOf(el))
  const visual = settleVisual()
  window.clearTimeout(snapRestore)
  const distance = Math.abs(left - visual)
  if (!smooth || prefersReduced() || distance < 1) {
    el.scrollLeft = left
    el.style.scrollSnapType = ''
    return
  }
  // Park the scroll at the target, then hold the old view with a positive
  // rail offset and ease it to zero. The offset only ever grows the scrollable
  // overflow, which avoids Firefox clamping scrollLeft mid-slide.
  el.style.scrollSnapType = 'none'
  el.scrollLeft = left
  animating = true
  // One card ≈ 400ms; longer jumps get a little more time.
  const duration = Math.min(560, 320 + distance * 0.06)
  const anim = rail.value?.animate(
    [
      { transform: `translate3d(${left - visual}px, 0, 0)` },
      { transform: 'translate3d(0, 0, 0)' },
    ],
    { duration, easing: 'cubic-bezier(0.45, 0, 0.55, 1)' },
  )
  if (!anim) {
    animating = false
    el.style.scrollSnapType = ''
    return
  }
  slideAnim = anim
  anim.onfinish = () => {
    if (slideAnim !== anim) return
    slideAnim = null
    animating = false
    restoreSnap()
  }
}

function queryForScreen(s: Screen): Record<string, string> {
  // Studio ids and the one-shot onboarding flag are screen-local. Do not leak
  // them into Dashboard/Plan/Promote URLs — nor between hubs.
  const { tab: _currentTab, id, onboarding, ...rest } = (route.query ?? {}) as Record<string, string>
  const onContent = route.path === '/content' || route.path.startsWith('/content/')
  if (s.path === '/content' && onContent && typeof id === 'string' && id) rest.id = id
  if (s.path === '/branding' && onboarding === '1') rest.onboarding = '1'
  const remembered = getRememberedTab(s.path)
  if (remembered) return { ...rest, tab: remembered }
  return rest
}

async function goTo(i: number): Promise<void> {
  const clamped = Math.min(visible.value.length - 1, Math.max(0, i))
  index.value = clamped
  markVisited(clamped)
  await nextTick()
  scrollToIndex(clamped)
  scheduleWarmNeighbors(clamped)
  const s = visible.value[clamped]
  if (s && !s.match.some((m) => matches(m, route.path))) {
    router.replace({ path: s.to, query: queryForScreen(s) })
  }
}

function commit(): void {
  if (animating || full.value) return
  const i = nearestIndex()
  index.value = i
  // Glue the peek to the settled card so the hub label never flashes back
  // to the pre-drag route while the router replace is in flight.
  deckPeek.value = visible.value[i]?.to ?? null
  const s = visible.value[i]
  if (s && !s.match.some((m) => matches(m, route.path))) {
    router.replace({ path: s.to, query: queryForScreen(s) })
  }
}

// Live leader: index of the card covering more than 51% of the deck frame
// right now (-1 when the drag sits between cards, keeping the previous
// peek so the label never flickers at the midpoint).
function leaderIndex(): number {
  const el = track.value
  if (!el || full.value || el.clientWidth === 0) return -1
  const viewL = el.scrollLeft
  const viewR = viewL + el.clientWidth
  let best = -1
  let bestCover = 0.51
  slides().forEach((s, i) => {
    if (s.offsetWidth === 0) return // collapsed slides (full-page mode) share an offsetLeft
    const overlap = Math.min(s.offsetLeft + s.offsetWidth, viewR) - Math.max(s.offsetLeft, viewL)
    const cover = overlap / el.clientWidth
    if (cover > bestCover) {
      bestCover = cover
      best = i
    }
  })
  return best
}

function onScroll(): void {
  // Synchronous peek: the hub label follows the finger mid-drag, the moment
  // the incoming card owns the frame — no waiting for release/settle.
  if (!full.value) {
    const leader = leaderIndex()
    if (leader >= 0) {
      const to = visible.value[leader]?.to ?? null
      if (to !== deckPeek.value) deckPeek.value = to
    }
  }
  window.clearTimeout(settle)
  settle = window.setTimeout(commit, 150)
}

function onWarmScreen(event: Event): void {
  const path = (event as CustomEvent<string>).detail
  const i = visibleIndexOf(path)
  if (i >= 0) markVisited(i)
}

onMounted(() => {
  markVisited(index.value)
  window.addEventListener(WARM_SCREEN_EVENT, onWarmScreen)
  // Warm every screen one at a time during idle, not during a slide. The
  // heavy Studio/Dashboard trees then exist before the user navigates, so the
  // first click does not pay their mount cost inside the animation.
  const idle = (window as Window & {
    requestIdleCallback?: (cb: () => void, opts?: { timeout: number }) => number
  }).requestIdleCallback
  // Most-likely destinations first; Branding is already the current card.
  const order = [2, 1, 3, 4, 0].filter((i) => i < visible.value.length)
  let step = 0
  const warmStep = (): void => {
    const target = order[step]
    if (target === undefined) return
    step += 1
    markVisited(target)
    if (step < order.length) {
      if (idle) warmAllIdle = idle(warmStep, { timeout: 300 })
      else warmAllTimer = window.setTimeout(warmStep, 80)
    }
  }
  warmAllTimer = window.setTimeout(() => {
    if (idle) warmAllIdle = idle(warmStep, { timeout: 450 })
    else warmStep()
  }, 150)
  // Keep a timer id for the original cancellation path; the idle chain uses
  // warmAllIdle/warmAllTimer instead.
  warmId = warmAllTimer
  if (!notFound.value) {
    index.value = visibleIndexOf(route.path)
    // Snap the track synchronously — before the first paint — so a deep
    // route never flashes card 0 for a frame; the rAF pass re-asserts
    // after fonts/layout settle.
    scrollToIndex(index.value, false)
    requestAnimationFrame(() => scrollToIndex(index.value, false))
  }
  // Non-passive so onWheel may preventDefault horizontal gestures; the
  // template keeps no @wheel binding (a .passive template listener could
  // never preventDefault and the console warns on every swipe).
  track.value?.addEventListener('wheel', onWheel, { passive: false })
  track.value?.addEventListener('touchstart', onTouchStart, { passive: true })
  window.addEventListener('resize', onResize)
  window.addEventListener('keydown', onKeyGlobal)
})

// A role change can shrink the deck (staff 6 → Client 1): clamp the index so
// it never points past the last card, then snap the track to it.
watch(visible, (list) => {
  if (!list.length) return
  const clamped = Math.min(index.value, list.length - 1)
  if (clamped !== index.value) {
    index.value = clamped
    scrollToIndex(clamped, false)
  }
})

function onKeyGlobal(e: KeyboardEvent): void {
  if (e.key === 'Escape' && full.value) void setFull(false)
}

let resizeRaf: number | null = null
function onResize(): void {
  if (resizeRaf) return
  resizeRaf = requestAnimationFrame(() => {
    resizeRaf = null
    scrollToIndex(index.value, false)
  })
}

onBeforeUnmount(() => {
  if (resizeRaf) cancelAnimationFrame(resizeRaf)
  globalThis.clearTimeout(warmAllTimer)
  const cancelIdle = (window as Window & { cancelIdleCallback?: (id: number) => void }).cancelIdleCallback
  if (warmAllIdle !== undefined && cancelIdle) cancelIdle(warmAllIdle)
  if (warmId !== undefined) globalThis.clearTimeout(warmId)
  track.value?.removeEventListener('wheel', onWheel)
  track.value?.removeEventListener('touchstart', onTouchStart)
  window.removeEventListener('resize', onResize)
  window.removeEventListener('keydown', onKeyGlobal)
  window.removeEventListener(WARM_SCREEN_EVENT, onWarmScreen)
  if (slideAnim) {
    slideAnim.cancel()
    slideAnim = null
  }
  animating = false
  window.clearTimeout(settle)
  window.clearTimeout(snapRestore)
  window.clearTimeout(warmNeighborsTimer)
})

// Route changes can arrive from the outside (deep link resolution, back/
// forward). The first one after boot must snap, so a deep link does not play
// a slide show; later ones animate.
let routeApplied = false
watch(() => route.path, async (p) => {
  const i = visibleIndexOf(p)
  if (i >= 0 && i !== index.value) {
    index.value = i
    // External navigation drops any drag peek; the jump's scroll event peeks
    // the destination as the slide starts.
    deckPeek.value = null
    await nextTick()
    markVisited(i)
    scrollToIndex(i, routeApplied)
    scheduleWarmNeighbors(i)
  }
  routeApplied = true
})

function isEditable(el: HTMLElement): boolean {
  const tag = el.tagName
  return tag === 'INPUT' || tag === 'TEXTAREA' || tag === 'SELECT' || el.isContentEditable
}

function onSlideClick(i: number): void {
  if (i !== index.value && !full.value) {
    goTo(i)
  }
}

// Touchpad two-finger swipe (deltaX) and shift+wheel flip one card per
// gesture. Runs in the capture phase so a horizontal swipe is picked up even
// when the pointer is on top of a card; vertical wheel/touchpad is left
// untouched so the card's own content keeps scrolling up and down.
let wheelAt = 0
function onWheel(e: WheelEvent): void {
  if (full.value) return
  const horizontal = Math.abs(e.deltaX) >= Math.abs(e.deltaY) || e.shiftKey
  if (!horizontal) return
  e.preventDefault()
  const delta = e.deltaX || e.deltaY
  if (Math.abs(delta) < 4) return
  const now = Date.now()
  if (now < wheelAt) return
  wheelAt = now + 450
  goTo(index.value + (delta > 0 ? 1 : -1))
}

function onTouchStart(): void {
  if (animating) {
    settleVisual()
    restoreSnap()
  }
}

function onKey(e: KeyboardEvent): void {
  if (e.key !== 'ArrowRight' && e.key !== 'ArrowLeft') return
  // Never steal arrow keys from form fields or nested controls — only react
  // when the deck itself is the focused target.
  const target = e.target as HTMLElement | null
  if (target !== e.currentTarget || (target && isEditable(target))) return
  e.preventDefault()
  goTo(index.value + (e.key === 'ArrowRight' ? 1 : -1))
}

</script>

<template>
  <NotFoundPage v-if="notFound" />
  <div v-else class="deck-container">
    <div ref="track" class="deck" :class="{ full }" role="region" aria-roledescription="carousel" aria-label="Screens" tabindex="0"
      @scroll.passive="onScroll" @keydown="onKey">
      <div ref="rail" class="deck-rail">
        <div class="slide spacer" aria-hidden="true" />
        <section v-for="(s, i) in visible" :key="s.path" class="slide"
          :class="{ active: i === index }" :aria-label="`${i + 1} of ${visible.length}`"
          @click="onSlideClick(i)">
          <div class="slide-card">
            <div class="card-scroll" :class="{ 'card-scroll-brand': s.path === '/branding' }">
              <component v-if="shouldRender(i)" :is="s.component" v-bind="pageProps(s)" />
            </div>
          </div>
          <div class="slide-dock" />
        </section>
        <div class="slide spacer" aria-hidden="true" />
      </div>
    </div>
  </div>
</template>
