<script setup lang="ts">
import { nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { login, register } from '@/core/auth'
import { t } from '@/core/i18n'
import Drawer from '@/components/overlays/Drawer.vue'

const props = defineProps<{ open: boolean; initialMode?: 'login' | 'register' }>()
const emit = defineEmits<{ close: []; success: [mode: 'login' | 'register'] }>()

const mode = ref<'login' | 'register'>('login')
const name = ref('')
const username = ref('')
const email = ref('')
const password = ref('')
const confirmPassword = ref('')
const busy = ref(false)
const error = ref('')
const firstField = ref<HTMLInputElement | null>(null)

watch(
  () => props.open,
  async (open) => {
    if (!open) return
    mode.value = props.initialMode ?? 'login'
    error.value = ''
    // Never keep another user's name/email in the form.
    name.value = ''
    username.value = ''
    email.value = ''
    password.value = ''
    confirmPassword.value = ''
    await nextTick()
    firstField.value?.focus()
  },
  { immediate: true },
)

function onKey(e: KeyboardEvent): void {
  if (e.key === 'Escape' && props.open && !busy.value) emit('close')
}
onMounted(() => window.addEventListener('keydown', onKey))
onBeforeUnmount(() => window.removeEventListener('keydown', onKey))

function toggleMode(): void {
  mode.value = mode.value === 'login' ? 'register' : 'login'
  error.value = ''
}

async function submit(): Promise<void> {
  if (busy.value) return
  if (mode.value === 'register' && password.value !== confirmPassword.value) {
    error.value = t('auth.passwordMismatch')
    return
  }
  busy.value = true
  error.value = ''
  const m = mode.value
  try {
    if (m === 'login') await login(email.value, password.value)
    else await register({
      name: name.value,
      username: username.value,
      email: email.value,
      password: password.value,
    })
    emit('success', m)
    emit('close')
  } catch (e) {
    error.value = e instanceof Error ? e.message : String(e)
  } finally {
    busy.value = false
  }
}
</script>

<template>
  <Drawer
    :model-value="open"
    :title="mode === 'login' ? t('auth.login') : t('auth.registerTitle')"
    side="bottom"
    @update:model-value="(val) => !val && (!busy && emit('close'))"
  >
    <div class="backdrop" style="position: static; inset: auto; background: none; backdrop-filter: none; padding: 0; display: block;" @click.self="!busy && emit('close')">
      <div class="modal" style="position: static; border: 0; padding: 0; box-shadow: none; background: transparent; max-width: none;" role="region" aria-labelledby="auth-title">
        <h3 id="auth-title" style="display: none;">{{ mode === 'login' ? t('auth.login') : t('auth.registerTitle') }}</h3>
        <form @submit.prevent="submit" class="flex flex-col gap-3">
          <template v-if="mode === 'register'">
            <label class="lbl" for="auth-name">{{ t('auth.name') }}</label>
            <input id="auth-name" ref="firstField" v-model="name" class="field" type="text" autocomplete="name" required />
            <label class="lbl" for="auth-username">{{ t('auth.username') }}</label>
            <input id="auth-username" v-model="username" class="field" type="text" autocomplete="username"
              required minlength="3" maxlength="30" pattern="[A-Za-z0-9._\-]+" :title="t('auth.usernameHint')" />
          </template>
          <label class="lbl" for="auth-email">{{ mode === 'login' ? t('auth.loginIdentifier') : t('auth.email') }}</label>
          <input v-if="mode === 'login'" id="auth-email" ref="firstField" v-model="email" class="field" type="text"
            autocomplete="username" required />
          <input v-else id="auth-email" v-model="email" class="field" type="email" autocomplete="email" required />
          <label class="lbl" for="auth-password">{{ t('auth.password') }}</label>
          <input id="auth-password" v-model="password" class="field" type="password" required minlength="8"
            :autocomplete="mode === 'login' ? 'current-password' : 'new-password'" />
          <template v-if="mode === 'register'">
            <label class="lbl" for="auth-confirm-password">{{ t('auth.confirmPassword') }}</label>
            <input id="auth-confirm-password" v-model="confirmPassword" class="field" type="password"
              required minlength="8" autocomplete="new-password" />
          </template>
          <p v-if="error" class="mt-2 text-sm font-bold text-danger" role="alert">{{ error }}</p>
          <button type="button" class="inline-block mt-2 p-0 border-0 bg-transparent text-sm underline cursor-pointer text-ink hover:text-muted text-left" @click="toggleMode">
            {{ mode === 'login' ? t('auth.noAccount') : t('auth.haveAccount') }}
          </button>
          <p v-if="mode === 'register'" class="mt-3 text-xs text-muted">
            {{ t('auth.legalPrefix') }}
            <a href="https://www.teenueng.com/terms" target="_blank" rel="noopener noreferrer" class="underline">{{ t('auth.terms') }}</a>
            {{ t('auth.and') }}
            <a href="https://www.teenueng.com/privacy" target="_blank" rel="noopener noreferrer" class="underline">{{ t('auth.privacy') }}</a>.
          </p>
          <div class="actions flex justify-end gap-2 mt-4 pt-4 border-t border-line">
            <button type="button" class="btn" :disabled="busy" @click="emit('close')">{{ t('common.cancel') }}</button>
            <button type="submit" class="btn btn-primary" :disabled="busy">
              {{ mode === 'login' ? t('auth.login') : t('auth.register') }}
            </button>
          </div>
        </form>
      </div>
    </div>
  </Drawer>
</template>
