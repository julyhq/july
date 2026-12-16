// Fixes for bugs reported upstream on janhq/jan that also affected July; each
// test names its issue.
import { describe, it, expect, vi } from 'vitest'
import { MockLanguageModelV3 } from 'ai/test'
import type { UIMessage } from '@ai-sdk/react'

vi.mock('@/hooks/useModelProvider', () => ({
  useModelProvider: { getState: () => ({ providers: [] }) },
}))

import { cleanTitle } from '../thread-title-summarizer'
import { compactMessages, type ContextManagerConfig } from '../context-manager'
import { parseContextOverflow } from '@/utils/error'

function msg(id: string, role: 'user' | 'assistant', text: string): UIMessage {
  return { id, role, parts: [{ type: 'text' as const, text }] }
}

describe('janhq/jan#9790 title sanitizer keeps combining marks', () => {
  it('Hindi', () => {
    expect(cleanTitle('मौसम की जानकारी')).toBe('मौसम की जानकारी')
  })
  it('Thai', () => {
    expect(cleanTitle('สภาพอากาศวันนี้')).toBe('สภาพอากาศวันนี้')
  })
  it('decomposed Latin (e + U+0301)', () => {
    const decomposed = 'Café menu'
    expect(cleanTitle(decomposed)).toBe(decomposed)
  })
})

describe('janhq/jan#9824 auto-compact', () => {
  const config: ContextManagerConfig = {
    maxContextTokens: 200,
    maxOutputTokens: 50,
    autoCompact: true,
  }
  const messages = [
    msg('1', 'user', 'IMPORTANT_FACT ' + 'A'.repeat(500)),
    msg('2', 'assistant', 'B'.repeat(500)),
    msg('3', 'user', 'C'.repeat(100)),
  ]

  it('does not accept a summary cut off by the output limit (finishReason=length)', async () => {
    const model = new MockLanguageModelV3({
      doGenerate: async () => ({
        content: [{ type: 'text' as const, text: '- The user said IMPORTANT_FA' }],
        finishReason: { unified: 'length' as const, raw: 'length' },
        usage: {
          inputTokens: { total: 10, noCache: 10, cacheRead: 0, cacheWrite: 0 },
          outputTokens: { total: 512, text: 512, reasoning: 0 },
        },
        warnings: [],
      }),
    })
    const result = await compactMessages(messages, config, model)
    // Correct behaviour: a truncated summary is rejected or flagged.
    expect(result.compactedSummary).toBeUndefined()
  })

  it('reports a failed summarization instead of silently dropping messages', async () => {
    const model = new MockLanguageModelV3({
      doGenerate: async () => {
        throw new Error('HTTP 400 from provider')
      },
    })
    const result = await compactMessages(messages, config, model)
    expect(result.trimmedCount).toBeGreaterThan(0) // messages were dropped
    // Correct behaviour: the caller can tell compaction failed, so it can warn
    // the user. TrimResult has no such field today.
    expect(result).toHaveProperty('compactionFailed', true)
  })
})

describe('auto-compact summary content and placement', () => {
  const config: ContextManagerConfig = {
    maxContextTokens: 200,
    maxOutputTokens: 50,
    autoCompact: true,
  }
  const toolMessage: UIMessage = {
    id: 't',
    role: 'assistant',
    parts: [
      {
        type: 'dynamic-tool',
        toolName: 'read_file',
        toolCallId: 'c1',
        state: 'output-available',
        input: {},
        output: 'TOOL_SECRET_VALUE ' + 'x'.repeat(400),
      } as UIMessage['parts'][number],
    ],
  }
  const messages = [
    msg('1', 'user', 'D'.repeat(400)),
    toolMessage,
    msg('3', 'user', 'E'.repeat(100)),
  ]

  it('sends tool results to the summarizer and keeps the summary first', async () => {
    let prompt = ''
    const model = new MockLanguageModelV3({
      doGenerate: async (options) => {
        prompt = JSON.stringify(options.prompt)
        return {
          content: [{ type: 'text' as const, text: '- a short summary' }],
          finishReason: { unified: 'stop' as const, raw: 'stop' },
          usage: {
            inputTokens: { total: 10, noCache: 10, cacheRead: 0, cacheWrite: 0 },
            outputTokens: { total: 5, text: 5, reasoning: 0 },
          },
          warnings: [],
        }
      },
    })
    const result = await compactMessages(messages, config, model)
    expect(prompt).toContain('TOOL_SECRET_VALUE')
    expect(result.compactedSummary).toBe('- a short summary')
    expect(result.compactionFailed).toBeUndefined()
    expect(result.messages[0].role).toBe('system')
    expect(result.messages.at(-1)?.id).toBe('3')
  })
})

describe('janhq/jan#9317 context overflow wording from remote providers', () => {
  it('parses the vLLM/Ollama-style "maximum context length" error', () => {
    expect(
      parseContextOverflow(
        'The prompt is too long: 297754, model maximum context length: 262144'
      )
    ).toEqual({ requestTokens: 297754, contextTokens: 262144 })
  })
  it("parses OpenAI's context_length_exceeded wording", () => {
    expect(
      parseContextOverflow(
        "This model's maximum context length is 128000 tokens. However, your messages resulted in 130512 tokens."
      )
    ).toEqual({ requestTokens: 130512, contextTokens: 128000 })
  })
  it("parses Anthropic's wording", () => {
    expect(
      parseContextOverflow('prompt is too long: 210345 tokens > 200000 maximum')
    ).toEqual({ requestTokens: 210345, contextTokens: 200000 })
  })
  it('keeps llama-server counts in order', () => {
    expect(
      parseContextOverflow(
        'request (5000 tokens) exceeds the available context size (4096 tokens)'
      )
    ).toEqual({ requestTokens: 5000, contextTokens: 4096 })
  })
})
