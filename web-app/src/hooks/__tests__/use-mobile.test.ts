import { act, renderHook } from '@testing-library/react'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { MOBILE_QUERY, useIsMobile } from '../use-mobile'

/** A window of `width` CSS pixels whose default font size is `rem` pixels. */
const view = { width: 1200, rem: 16 }
let listeners: Set<() => void>

const narrow = () => view.width < 48 * view.rem

describe('useIsMobile', () => {
  const originalMatchMedia = window.matchMedia
  const originalWidth = window.innerWidth

  beforeEach(() => {
    listeners = new Set()
    Object.assign(view, { width: 1200, rem: 16 })
    window.matchMedia = vi.fn((query: string) => ({
      get matches() {
        const min = /min-width: ([\d.]+)rem/.exec(query)
        if (min) {
          const wide = view.width >= Number(min[1]) * view.rem
          return query.startsWith('not all') ? !wide : wide
        }
        const max = /max-width: ([\d.]+)px/.exec(query)
        return max ? view.width <= Number(max[1]) : false
      },
      addEventListener: (_: string, fn: () => void) => listeners.add(fn),
      removeEventListener: (_: string, fn: () => void) => listeners.delete(fn),
    })) as unknown as typeof window.matchMedia
  })

  afterEach(() => {
    window.matchMedia = originalMatchMedia
    window.innerWidth = originalWidth
  })

  const setWidth = (width: number) => {
    view.width = width
    window.innerWidth = width
  }

  it('is the opposite of the md breakpoint', () => {
    expect(MOBILE_QUERY).toBe('not all and (min-width: 48rem)')
  })

  it.each([
    [767, 16],
    [768, 16],
    [900, 20],
    [960, 20],
  ])('agrees with md: at %ipx with a %ipx default font', (width, rem) => {
    view.rem = rem
    setWidth(width)
    const { result } = renderHook(() => useIsMobile())
    expect(result.current).toBe(narrow())
  })

  it('goes by the query when innerWidth is still the old width', () => {
    const { result } = renderHook(() => useIsMobile())
    expect(result.current).toBe(false)
    view.width = 700
    window.innerWidth = 1200
    act(() => listeners.forEach((fn) => fn()))
    expect(result.current).toBe(true)
  })

  it('follows a resize that sends no change event, and stops on unmount', () => {
    const { result, unmount } = renderHook(() => useIsMobile())
    setWidth(700)
    act(() => {
      window.dispatchEvent(new Event('resize'))
    })
    expect(result.current).toBe(true)
    unmount()
    expect(listeners.size).toBe(0)
  })
})
