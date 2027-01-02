import { describe, it, expect, vi } from 'vitest'
import {
  AGENT_CONTEXT_POLICY,
  compactionPoint,
  readContextPolicy,
  budgetContextWindow,
  compactionTriggerTokens,
  readReportedContextWindow,
  reportedContextWindow,
  cachedReportedContextWindow,
} from '../model-window'

describe('readReportedContextWindow', () => {
  it("reads vLLM's max_model_len", () => {
    expect(
      readReportedContextWindow({ id: 'qwen', max_model_len: 131072 })
    ).toBe(131072)
  })

  it('reads context_length, also when sent as a string', () => {
    expect(readReportedContextWindow({ context_length: 200000 })).toBe(200000)
    expect(readReportedContextWindow({ context_length: '200000' })).toBe(
      200000
    )
  })

  it('reads context_window', () => {
    expect(readReportedContextWindow({ context_window: 32768 })).toBe(32768)
  })

  it('returns undefined when the entry reports no usable window', () => {
    expect(readReportedContextWindow({ id: 'gpt-4o' })).toBeUndefined()
    expect(readReportedContextWindow({ max_model_len: 0 })).toBeUndefined()
    expect(readReportedContextWindow({ context_length: 'n/a' })).toBeUndefined()
    expect(readReportedContextWindow('gpt-4o')).toBeUndefined()
    expect(readReportedContextWindow(null)).toBeUndefined()
  })
})

describe('reportedContextWindow cache', () => {
  let servers = 0
  const provider = () =>
    ({ provider: 'vllm', base_url: `http://cache-${++servers}.test/v1` }) as never

  it('reads a window only from a listing already fetched', async () => {
    const p = provider()
    const fetchModelContextWindows = vi.fn().mockResolvedValue({ qwen: 32768 })
    const providers = { fetchModelContextWindows } as never

    expect(cachedReportedContextWindow(p, 'qwen')).toBeUndefined()
    expect(fetchModelContextWindows).not.toHaveBeenCalled()

    await expect(reportedContextWindow(providers, p, 'qwen')).resolves.toBe(
      32768
    )
    expect(cachedReportedContextWindow(p, 'qwen')).toBe(32768)
    expect(fetchModelContextWindows).toHaveBeenCalledTimes(1)
  })

  it('caches a failed listing for the session instead of retrying', async () => {
    const p = provider()
    const fetchModelContextWindows = vi
      .fn()
      .mockRejectedValue(new Error('no /models'))
    const providers = { fetchModelContextWindows } as never

    await expect(
      reportedContextWindow(providers, p, 'qwen')
    ).resolves.toBeUndefined()
    await expect(
      reportedContextWindow(providers, p, 'qwen')
    ).resolves.toBeUndefined()
    expect(fetchModelContextWindows).toHaveBeenCalledTimes(1)
    expect(cachedReportedContextWindow(p, 'qwen')).toBeUndefined()
  })
})

describe('compactionTriggerTokens', () => {
  it('compacts at 80% of the window by default', () => {
    expect(compactionTriggerTokens(131072)).toBe(104857)
    expect(compactionTriggerTokens(131072, 0)).toBe(104857)
  })

  it('keeps an explicit reserve free instead of the ratio', () => {
    expect(compactionTriggerTokens(131072, 40000)).toBe(91072)
    expect(compactionTriggerTokens(1_000_000, 40000)).toBe(960000)
  })

  it('never goes below zero when the reserve exceeds the window', () => {
    expect(compactionTriggerTokens(8192, 16384)).toBe(0)
  })
})

describe('budgetContextWindow', () => {
  it('clamps the assistant budget to the model window', () => {
    expect(budgetContextWindow(200000, 131072)).toBe(131072)
    expect(budgetContextWindow(32000, 131072)).toBe(32000)
  })

  it('uses whichever limit is known', () => {
    expect(budgetContextWindow(0, 131072)).toBe(131072)
    expect(budgetContextWindow(32000, undefined)).toBe(32000)
    expect(budgetContextWindow(0, undefined)).toBe(0)
    expect(budgetContextWindow(0, 0)).toBe(0)
  })
})

describe('compactionPoint', () => {
  it('is undefined when the thread leaves its context alone', () => {
    expect(compactionPoint(readContextPolicy({}), 131072, 2048)).toBeUndefined()
  })

  it('compacts at 80% of the model window by default', () => {
    expect(
      compactionPoint(readContextPolicy({ auto_compact: true }), 131072, 2048)
    ).toEqual({ mode: 'compact', atTokens: 104857, budgetTokens: 131072 })
  })

  it('keeps the reserve the assistant sets free', () => {
    expect(
      compactionPoint(
        readContextPolicy({
          auto_compact: 'true',
          compaction_reserve_tokens: 40000,
        }),
        131072,
        2048
      )?.atTokens
    ).toBe(91072)
  })

  it('trims within the assistant limit when Auto Compact is off', () => {
    expect(
      compactionPoint(
        readContextPolicy({ max_context_tokens: 8000 }),
        131072,
        2048
      )
    ).toEqual({ mode: 'trim', atTokens: 5952, budgetTokens: 8000 })
  })

  it('trims where the transport cannot compact', () => {
    expect(
      compactionPoint(AGENT_CONTEXT_POLICY, 32768, undefined, false)?.mode
    ).toBe('trim')
  })

  it('is undefined when no budget is known', () => {
    expect(compactionPoint(AGENT_CONTEXT_POLICY, undefined, 2048)).toBeUndefined()
  })
})
