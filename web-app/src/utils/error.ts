export const OUT_OF_CONTEXT_SIZE =
  'the request exceeds the available context size.'

// Context-overflow wordings by source, so cloud overflows reach the same
// context banner as local ones (the banner keeps a provider's own text):
//   llama-server: "request (N tokens) exceeds the available context size ..."
//   Anthropic:    "prompt is too long: ...",
//                 "input length and `max_tokens` exceed context limit: ..."
//   OpenAI:       "This model's maximum context length is N tokens ...",
//                 code context_length_exceeded
// Anthropic's 413 request_too_large is deliberately absent: it is a byte limit
// on the HTTP body (large images/files), not the token window, so it keeps the
// provider's own message instead of the generic context banner.
const LOCAL_CONTEXT_OVERFLOW = /exceeds the available context size/i

const CONTEXT_OVERFLOW_PATTERNS = [
  LOCAL_CONTEXT_OVERFLOW,
  /prompt is too long/i,
  /exceed context limit/i,
  /context_length_exceeded/i,
  /maximum context length/i,
]

export function isContextOverflowMessage(message: string): boolean {
  return CONTEXT_OVERFLOW_PATTERNS.some((pattern) => pattern.test(message))
}

// llama-server's own wording, which the banner localizes; anything else that
// matched isContextOverflowMessage came from a cloud provider.
export function isLocalContextOverflowMessage(message: string): boolean {
  return LOCAL_CONTEXT_OVERFLOW.test(message)
}

export interface ContextOverflowInfo {
  requestTokens: number
  contextTokens: number
}

// Pulls the two token counts out of an overflow message so the banner/popup
// can show the request that actually overflowed (the popup's own usage
// reflects the last *successful* turn, not this failed one). Each pattern
// captures the request first, then the window, unless marked `windowFirst`:
//   llama-server: "request (N tokens) exceeds the available context size (M tokens)…"
//                 "input (N tokens) is larger than the max context size (M tokens)…"
//   vLLM/others:  "The prompt is too long: N, model maximum context length: M"
//   Anthropic:    "prompt is too long: N tokens > M maximum"
//   OpenAI:       "maximum context length is M tokens. However, your messages
//                  resulted in N tokens"
const OVERFLOW_COUNTS: { re: RegExp; windowFirst?: boolean }[] = [
  { re: /\((\d+)\s+tokens?\)[^(]*?\((\d+)\s+tokens?\)/i },
  { re: /too long:\s*(\d+)[^\d]*?maximum context length:?\s*(?:is\s*)?(\d+)/i },
  { re: /too long:\s*(\d+)\s*tokens?\s*>\s*(\d+)/i },
  {
    re: /maximum context length is\s*(\d+)\s*tokens?[\s\S]*?resulted in\s*(\d+)\s*tokens?/i,
    windowFirst: true,
  },
]

export function parseContextOverflow(
  message: string
): ContextOverflowInfo | null {
  return parseWith(OVERFLOW_COUNTS, message)
}

/** llama-server's wordings only: the chat banner localizes those, and shows a
 * cloud provider's own text as is, since it already says what to cut. */
export function parseLocalContextOverflow(
  message: string
): ContextOverflowInfo | null {
  return parseWith(OVERFLOW_COUNTS.slice(0, 1), message)
}

function parseWith(
  patterns: typeof OVERFLOW_COUNTS,
  message: string
): ContextOverflowInfo | null {
  for (const { re, windowFirst } of patterns) {
    const m = message.match(re)
    if (!m) continue
    const a = parseInt(m[1], 10)
    const b = parseInt(m[2], 10)
    if (!Number.isFinite(a) || !Number.isFinite(b)) continue
    return windowFirst
      ? { requestTokens: b, contextTokens: a }
      : { requestTokens: a, contextTokens: b }
  }
  return null
}
