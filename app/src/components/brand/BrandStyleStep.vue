<script setup lang="ts">
import { computed } from 'vue'
import { t } from '@/core/i18n'

const props = defineProps<{
  styleDraft: { radius: number; fillOpacity: number; strokeWidth: number; shadow: string }
  canWrite: boolean
  busy: boolean
  styleBusy: boolean
  styleNotice: string
  styleErr: string
}>()

const emit = defineEmits<{
  (e: 'save-style'): void
  (e: 'set-shadow', shadow: string): void
  (e: 'copy-style-css'): void
  (e: 'download-brand-json'): void
  (e: 'import-brand-json', event: Event): void
}>()

function clamp(value: number, min: number, max: number): number {
  if (!Number.isFinite(value)) return min
  return Math.min(max, Math.max(min, value))
}

const radius = computed(() => clamp(Number(props.styleDraft.radius), 0, 24))
const fill = computed(() => clamp(Number(props.styleDraft.fillOpacity), 5, 100))
const stroke = computed(() => clamp(Number(props.styleDraft.strokeWidth), 0, 3))
const shadowLabel = computed(() => {
  const labels: Record<string, string> = { none: 'None', soft: 'Soft', strong: 'Strong' }
  return labels[props.styleDraft.shadow] ?? 'Soft'
})

const previewCardStyle = computed(() => {
  const shadow =
    props.styleDraft.shadow === 'strong'
      ? '0 24px 60px rgba(10, 10, 10, 0.18), 0 6px 18px rgba(10, 10, 10, 0.10)'
      : props.styleDraft.shadow === 'none'
        ? 'none'
        : '0 14px 34px rgba(10, 10, 10, 0.10), 0 3px 10px rgba(10, 10, 10, 0.06)'
  return {
    borderRadius: `${radius.value}px`,
    borderWidth: `${stroke.value}px`,
    borderStyle: 'solid',
    borderColor: 'color-mix(in srgb, var(--ink) 14%, transparent)',
    boxShadow: shadow,
  }
})

const previewButtonStyle = computed(() => ({
  borderRadius: `${radius.value}px`,
  background: `color-mix(in srgb, var(--accent) ${fill.value}%, white)`,
  color: 'var(--accent-strong-ink, var(--accent-ink))',
  borderWidth: `${stroke.value}px`,
  borderStyle: 'solid',
  borderColor: 'color-mix(in srgb, var(--accent) 22%, transparent)',
}))

const previewLinkStyle = computed(() => ({
  color: `color-mix(in srgb, var(--accent) 82%, black)`,
}))
</script>

<template>
  <section class="brand-style-step" aria-labelledby="brand-style-title">
    <div class="style-workbench">
      <div class="style-controls">
        <header class="style-controls-head">
          <div>
            <h2 id="brand-style-title">{{ t('brand.styleTitle') }}</h2>
            <p>{{ t('brand.styleHint') }}</p>
          </div>
          <span class="style-save-state">Saved automatically</span>
        </header>

        <section class="style-group" aria-labelledby="style-shape-title">
          <div class="style-group-head">
            <span id="style-shape-title" class="style-group-title">Shape</span>
            <span class="style-group-hint">Radius and border weight</span>
          </div>

          <div class="style-control-row">
            <div class="style-control-copy">
              <label for="style-radius">{{ t('brand.styleRadius') }}</label>
              <span>Softer cards, buttons and inputs.</span>
            </div>
            <div class="style-control-input">
              <input
                id="style-radius"
                class="style-range"
                type="range"
                min="0"
                max="24"
                step="1"
                :value="props.styleDraft.radius"
                :disabled="!canWrite || busy"
                :aria-label="t('brand.styleRadius')"
                @input="props.styleDraft.radius = Number(($event.target as HTMLInputElement).value)"
                @change="emit('save-style')"
              />
              <span class="style-value">
                <input
                  class="style-num"
                  type="number"
                  min="0"
                  max="24"
                  step="1"
                  :value="props.styleDraft.radius"
                  :disabled="!canWrite || busy"
                  :aria-label="t('brand.styleRadius')"
                  @input="props.styleDraft.radius = Number(($event.target as HTMLInputElement).value)"
                  @change="emit('save-style')"
                />
                <span class="style-unit">px</span>
              </span>
            </div>
          </div>

          <div class="style-control-row">
            <div class="style-control-copy">
              <label for="style-stroke">{{ t('brand.styleStroke') }}</label>
              <span>Outline weight on surfaces.</span>
            </div>
            <div class="style-control-input">
              <input
                id="style-stroke"
                class="style-range"
                type="range"
                min="0"
                max="3"
                step="1"
                :value="props.styleDraft.strokeWidth"
                :disabled="!canWrite || busy"
                :aria-label="t('brand.styleStroke')"
                @input="props.styleDraft.strokeWidth = Number(($event.target as HTMLInputElement).value)"
                @change="emit('save-style')"
              />
              <span class="style-value">
                <input
                  class="style-num"
                  type="number"
                  min="0"
                  max="3"
                  step="1"
                  :value="props.styleDraft.strokeWidth"
                  :disabled="!canWrite || busy"
                  :aria-label="t('brand.styleStroke')"
                  @input="props.styleDraft.strokeWidth = Number(($event.target as HTMLInputElement).value)"
                  @change="emit('save-style')"
                />
                <span class="style-unit">px</span>
              </span>
            </div>
          </div>
        </section>

        <section class="style-group" aria-labelledby="style-surface-title">
          <div class="style-group-head">
            <span id="style-surface-title" class="style-group-title">Surface</span>
            <span class="style-group-hint">Fill strength and shadows</span>
          </div>

          <div class="style-control-row">
            <div class="style-control-copy">
              <label for="style-fill">{{ t('brand.styleFill') }}</label>
              <span>How strongly the accent fills buttons and links.</span>
            </div>
            <div class="style-control-input">
              <input
                id="style-fill"
                class="style-range"
                type="range"
                min="5"
                max="100"
                step="1"
                :value="props.styleDraft.fillOpacity"
                :disabled="!canWrite || busy"
                :aria-label="t('brand.styleFill')"
                @input="props.styleDraft.fillOpacity = Number(($event.target as HTMLInputElement).value)"
                @change="emit('save-style')"
              />
              <span class="style-value">
                <input
                  class="style-num"
                  type="number"
                  min="5"
                  max="100"
                  step="1"
                  :value="props.styleDraft.fillOpacity"
                  :disabled="!canWrite || busy"
                  :aria-label="t('brand.styleFill')"
                  @input="props.styleDraft.fillOpacity = Number(($event.target as HTMLInputElement).value)"
                  @change="emit('save-style')"
                />
                <span class="style-unit">%</span>
              </span>
            </div>
          </div>

          <div class="style-control-row">
            <div class="style-control-copy">
              <span>{{ t('brand.styleShadow') }}</span>
              <span>How raised surfaces feel.</span>
            </div>
            <div class="style-segmented" role="group" :aria-label="t('brand.styleShadow')">
              <button
                v-for="option in ['none', 'soft', 'strong']"
                :key="option"
                type="button"
                :class="{ on: props.styleDraft.shadow === option }"
                :disabled="!canWrite || busy"
                @click="emit('set-shadow', option)"
              >
                {{ t('brand.styleShadow' + option.charAt(0).toUpperCase() + option.slice(1)) }}
              </button>
            </div>
          </div>
        </section>

        <footer class="style-export">
          <div class="style-control-copy">
            <span class="style-group-title">{{ t('brand.styleExport') }}</span>
            <span>Share the brand tokens with the team.</span>
          </div>
          <div class="style-export-actions">
            <button class="style-export-btn" :disabled="styleBusy" @click="emit('copy-style-css')">
              {{ t('brand.styleCopyCss') }}
            </button>
            <button class="style-export-btn" :disabled="styleBusy" @click="emit('download-brand-json')">
              {{ t('brand.styleDownloadJson') }}
            </button>
            <label class="style-export-btn" :class="{ disabled: !canWrite || styleBusy }" :title="canWrite ? '' : t('auth.noPerm')">
              {{ t('brand.styleUploadJson') }}
              <input
                type="file"
                accept=".json,application/json"
                hidden
                :disabled="!canWrite || styleBusy"
                @change="emit('import-brand-json', $event)"
              />
            </label>
          </div>
        </footer>

        <p v-if="styleNotice" class="oknote" role="status">{{ styleNotice }}</p>
        <p v-if="styleErr" class="autherr" role="alert">{{ styleErr }}</p>
      </div>

      <aside class="style-preview" aria-label="Live style preview">
        <div class="style-preview-head">
          <span class="style-preview-kicker">Live preview</span>
          <span class="style-preview-note">Applied to every surface</span>
        </div>

        <div class="style-preview-stage">
          <article class="style-preview-card" :style="previewCardStyle">
            <span class="style-preview-tag">Brand card</span>
            <h3>Calm by default.</h3>
            <p>Buttons, links and cards share the same shape, fill and shadow tokens.</p>
            <div class="style-preview-actions">
              <span class="style-preview-button" :style="previewButtonStyle">Primary action</span>
              <span class="style-preview-link" :style="previewLinkStyle">Text link →</span>
            </div>
            <div class="style-preview-bars" aria-hidden="true">
              <span v-for="i in 4" :key="i" :style="{ height: `${8 + i * 3}px` }" />
            </div>
          </article>
        </div>

        <div class="style-preview-tokens">
          <span>Radius {{ radius }}px</span>
          <span>Fill {{ fill }}%</span>
          <span>Stroke {{ stroke }}px</span>
          <span>{{ shadowLabel }} shadow</span>
        </div>
      </aside>
    </div>
  </section>
</template>
