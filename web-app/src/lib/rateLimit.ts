import { APICallError, RetryError } from 'ai'

/** Fallback wait: providers count tokens per minute, so a minute frees them. */
const DEFAULT_WAIT_MS = 60_000
const MIN_WAIT_MS = 1_000
const MAX_WAIT_MS = 120_000

const RATE_LIMIT_CODES = new Set(['rate_limit_exceeded'])
// Also an HTTP 429, but no wait brings the credit back.
const OUT_OF_CREDIT = 'insufficient_quota'
const RATE_LIMIT_TYPES = new Set(['too_many_requests', 'rate_limit_error'])

const clamp = (ms: number) => Math.min(MAX_WAIT_MS, Math.max(MIN_WAIT_MS, ms))

/** The provider's error body, as `{ error: {...} }` or the error itself. */
function errorBodyOf(value: unknown): { code?: unknown; type?: unknown } | undefined {
  if (!value || typeof value !== 'object') return undefined
  const inner = (value as { error?: unknown }).error
  if (inner && typeof inner === 'object') return inner as { code?: unknown; type?: unknown }
  return value as { code?: unknown; type?: unknown }
}

const isRateLimitBody = (value: unknown): boolean => {
  const body = errorBodyOf(value)
  return (
    (typeof body?.code === 'string' && RATE_LIMIT_CODES.has(body.code)) ||
    (typeof body?.type === 'string' && RATE_LIMIT_TYPES.has(body.type))
  )
}

const isOutOfCredit = (value: unknown): boolean => {
  const body = errorBodyOf(value)
  return body?.code === OUT_OF_CREDIT || body?.type === OUT_OF_CREDIT
}

const UNIT_MS: Record<string, number> = {
  ms: 1,
  s: 1_000,
  m: 60_000,
  h: 3_600_000,
}

/**
 * A wait in milliseconds, from plain seconds (`75`, as Azure and retry-after
 * give it) or a duration (`6m0s`, `20ms`, as OpenAI gives it).
 */
function parseWaitMs(value: string | undefined): number | undefined {
  const text = value?.trim()
  if (!text) return undefined
  if (/^\d+(\.\d+)?$/.test(text)) return Number(text) * 1_000
  if (!/^(\d+(\.\d+)?(ms|s|m|h))+$/.test(text)) return undefined
  let total = 0
  for (const [, amount, unit] of text.matchAll(/(\d+(?:\.\d+)?)(ms|s|m|h)/g)) {
    total += Number(amount) * UNIT_MS[unit]
  }
  return total
}

/**
 * How long to wait before trying again, from a 429's headers: the longer of
 * the token counter's reset and retry-after. Azure's retry-after is often
 * shorter than the time its token counter needs, and when it is the number of
 * requests that ran out, the token counter's reset is the shorter one.
 */
function waitFromHeaders(headers: Record<string, string> | undefined): number {
  const retryAfterMs = Number(headers?.['retry-after-ms'] || NaN)
  const waits = [
    parseWaitMs(headers?.['x-ratelimit-reset-tokens']),
    Number.isNaN(retryAfterMs)
      ? parseWaitMs(headers?.['retry-after'])
      : retryAfterMs,
  ].filter((ms) => ms !== undefined)
  if (waits.length > 0) return clamp(Math.max(...waits))
  return DEFAULT_WAIT_MS
}

/**
 * How long to wait before retrying a request the provider refused for its
 * rate limit, or null when `error` is not a rate-limit error. Covers an HTTP
 * 429 (also after the AI SDK's own retries gave up) and the error event the
 * Responses API sends when the limit is hit mid-stream, which has no headers.
 */
export function rateLimitRetryDelayMs(error: unknown): number | null {
  const last = RetryError.isInstance(error) ? error.lastError : error
  if (isOutOfCredit(APICallError.isInstance(last) ? last.data : last)) return null
  if (APICallError.isInstance(last)) {
    if (last.statusCode !== 429 && !isRateLimitBody(last.data)) return null
    return waitFromHeaders(last.responseHeaders)
  }
  return isRateLimitBody(last) ? DEFAULT_WAIT_MS : null
}
