// janhq/jan#9809: a failed delete's error survives closing and reopening the dialog.
import { describe, it, expect, vi } from 'vitest'
import { act, fireEvent, render, screen } from '@testing-library/react'
import { DeleteAssistantDialog } from '../DeleteAssistantDialog'

vi.mock('@/i18n/react-i18next-compat', () => ({
  useTranslation: () => ({ t: (key: string) => key }),
}))

describe('janhq/jan#9809 stale delete error', () => {
  it('reopening the dialog shows no error from the previous attempt', async () => {
    const onConfirm = vi.fn(() => Promise.reject(new Error('Delete failed')))
    const onOpenChange = vi.fn()
    const { rerender } = render(
      <DeleteAssistantDialog open onConfirm={onConfirm} onOpenChange={onOpenChange} />
    )
    await act(async () => {
      fireEvent.click(screen.getByRole('button', { name: 'assistants:delete' }))
    })
    expect(await screen.findByRole('alert')).toHaveTextContent('Delete failed')

    rerender(<DeleteAssistantDialog open={false} onConfirm={onConfirm} onOpenChange={onOpenChange} />)
    rerender(<DeleteAssistantDialog open onConfirm={onConfirm} onOpenChange={onOpenChange} />)

    expect(screen.queryByRole('alert')).toBeNull()
  })
})
