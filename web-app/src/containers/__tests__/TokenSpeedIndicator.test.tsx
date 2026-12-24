import { describe, it, expect, vi, beforeEach } from 'vitest'
import { render, screen } from '@testing-library/react'

const settingsRef = vi.hoisted(() => ({ showTokenSpeed: true }))
vi.mock('@/hooks/useInterfaceSettings', () => ({
  useInterfaceSettings: (selector: (s: typeof settingsRef) => unknown) =>
    selector(settingsRef),
}))

import { TokenSpeedIndicator } from '../TokenSpeedIndicator'

const metadata = { tokenSpeed: { tokenSpeed: 67.4, tokenCount: 229 } }

describe('TokenSpeedIndicator', () => {
  beforeEach(() => {
    settingsRef.showTokenSpeed = true
  })

  it('shows inline stats, with the compact gauge as the narrow-column fallback', () => {
    render(<TokenSpeedIndicator metadata={metadata} />)
    const inline = screen.getByText('67 tokens/s').closest('div[class*="@max-md:hidden"]')
    expect(inline).not.toBeNull()
    // The gauge stays reachable when the inline stats give way.
    const gauge = screen.getByRole('button', { name: 'Token speed details' })
    expect(gauge.closest('div')?.className).toContain('@max-md:flex')
  })

  it('shows only the compact gauge when inline stats are off', () => {
    settingsRef.showTokenSpeed = false
    render(<TokenSpeedIndicator metadata={metadata} />)
    expect(screen.queryByText('67 tokens/s')).not.toBeInTheDocument()
    expect(
      screen.getByRole('button', { name: 'Token speed details' })
    ).toBeInTheDocument()
  })

  // A reply made of several calls: usage is the last call's, while the speed
  // block counts the whole reply.
  it("shows the whole reply's tokens and speed", () => {
    render(
      <TokenSpeedIndicator
        metadata={{
          usage: { inputTokens: 40_000, outputTokens: 5_000, totalTokens: 45_000 },
          tokenSpeed: { tokenSpeed: 46.36, tokenCount: 5_100, durationMs: 110_000 },
        }}
      />
    )

    expect(screen.getByText('46 tokens/s')).toBeInTheDocument()
    expect(screen.getByText('(5100 tokens)')).toBeInTheDocument()
  })

  it('falls back to the output tokens for a reply saved without a count', () => {
    render(
      <TokenSpeedIndicator
        metadata={{ usage: { outputTokens: 700 }, tokenSpeed: { tokenSpeed: 20 } }}
      />
    )

    expect(screen.getByText('(700 tokens)')).toBeInTheDocument()
  })
})
