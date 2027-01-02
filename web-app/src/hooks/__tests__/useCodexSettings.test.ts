import { describe, it, expect, beforeEach } from 'vitest'
import { renderHook, act } from '@testing-library/react'

import { useCodexSettings } from '../useCodexSettings'

describe('useCodexSettings', () => {
  beforeEach(() => {
    localStorage.clear()
  })

  it('initializes with defaults when storage is empty', () => {
    const { result } = renderHook(() => useCodexSettings())

    expect(result.current.settings).toEqual({ model: null })
  })

  it('loads the saved model from storage', () => {
    localStorage.setItem('codex-helper-settings', JSON.stringify({ model: 'july-nano' }))

    const { result } = renderHook(() => useCodexSettings())

    expect(result.current.settings.model).toBe('july-nano')
  })

  it('persists a selected model', () => {
    const { result } = renderHook(() => useCodexSettings())

    act(() => {
      result.current.setModel('july-pro')
    })

    expect(result.current.settings.model).toBe('july-pro')
    expect(JSON.parse(localStorage.getItem('codex-helper-settings')!).model).toBe('july-pro')
  })

  it('clears settings', () => {
    const { result } = renderHook(() => useCodexSettings())

    act(() => {
      result.current.setModel('july-pro')
    })

    act(() => {
      result.current.clearSettings()
    })

    expect(result.current.settings).toEqual({ model: null })
  })
})
