// @vitest-environment happy-dom
import { describe, expect, it } from 'vitest'
import * as api from '@/mock/api'

describe('Meta Facebook publishing (mock)', () => {
  it('publishes to a connected Meta Page', async () => {
    const result = await api.publishContentSocial('c-welcome', {
      platform: 'facebook',
      message: 'Hello from Huuk',
      link: 'https://example.com/post',
    })
    expect(result.platform).toBe('facebook')
    expect(result.externalId).toContain('_')
    expect(result.url).toContain('facebook.com')
    expect(result.publishedAt).toBeTruthy()
  })

  it('rejects an oversized message', async () => {
    await expect(api.publishContentSocial('c-welcome', { platform: 'facebook', message: 'x'.repeat(60001) }))
      .rejects.toThrow(/message/)
  })
})
