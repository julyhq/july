import '@testing-library/jest-dom/vitest'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { fireEvent, render, screen, waitFor } from '@testing-library/react'
import en from '@/locales/en/janImport.json'
import type { JanInstall } from '@/lib/janImport'

const h = vi.hoisted(() => ({
  run: vi.fn(),
  pick: vi.fn(),
}))

vi.mock('@/lib/janImport', async (original) => ({
  ...(await original<typeof import('@/lib/janImport')>()),
  runJanImport: h.run,
  cancelJanImport: vi.fn(),
}))
vi.mock('@/hooks/useServiceHub', () => ({
  useServiceHub: () => ({
    events: () => ({ listen: () => Promise.resolve(() => {}) }),
    dialog: () => ({ open: h.pick }),
  }),
}))
// Resolve keys against the real English bundle, so the copy is under test.
const t = (key: string, options?: Record<string, unknown>) => {
  const [ns, name] = key.split(':')
  if (ns !== 'janImport') return key
  const bundle = en as Record<string, string>
  const plural =
    typeof options?.count === 'number'
      ? bundle[`${name}_${options.count === 1 ? 'one' : 'other'}`]
      : undefined
  return (plural ?? bundle[name] ?? key).replace(/\{\{(\w+)\}\}/g, (_, k) =>
    String(options?.[k] ?? '')
  )
}
vi.mock('@/i18n/react-i18next-compat', () => ({ useTranslation: () => ({ t }) }))

import { JanImportDialog } from '../JanImportDialog'

const install = (over: Partial<JanInstall> = {}): JanInstall => ({
  dataFolder: '/Users/me/Library/Application Support/Jan/data',
  conversations: 3,
  assistants: 1,
  settings: 5,
  mcpServers: 2,
  apiKeys: 2,
  models: [
    { engine: 'llamacpp', id: 'qwen', sizeBytes: 4_000_000_000, inJuly: false },
    { engine: 'llamacpp', id: 'old', sizeBytes: 1_000, inJuly: true },
  ],
  modelsBytes: 4_000_001_000,
  sameVolume: true,
  freeBytes: 100_000_000_000,
  janRunning: false,
  ...over,
})

const show = (i: JanInstall) =>
  render(<JanImportDialog install={i} open onOpenChange={() => {}} />)

describe('JanImportDialog', () => {
  beforeEach(() => {
    h.run.mockReset()
    h.pick.mockReset()
    h.run.mockReturnValue(new Promise(() => {}))
  })

  it('imports everything with hard links by default when both folders share a disk', () => {
    show(install())
    fireEvent.click(screen.getByTestId('jan-import-start'))
    expect(h.run).toHaveBeenCalledWith({
      conversations: true,
      settings: true,
      apiKeys: true,
      models: { mode: 'link' },
    })
  })

  it('lets each part be left out', () => {
    show(install())
    fireEvent.click(screen.getByTestId('jan-import-conversations'))
    fireEvent.click(screen.getByTestId('jan-import-models'))
    fireEvent.click(screen.getByTestId('jan-import-start'))
    expect(h.run).toHaveBeenCalledWith({
      conversations: false,
      settings: true,
      apiKeys: true,
      models: null,
    })
  })

  it('offers no hard links across disks and no copy without the space', () => {
    show(install({ sameVolume: false, freeBytes: 1_000 }))
    expect(screen.getByTestId('jan-import-mode-link')).toBeDisabled()
    expect(screen.getByTestId('jan-import-mode-copy')).toBeDisabled()
    expect(screen.getByTestId('jan-import-mode-shared')).toBeChecked()
    expect(screen.getByText(en.modeLinkUnavailable)).toBeInTheDocument()
  })

  it('shows each mode with what it costs', () => {
    show(install())
    const dialog = screen.getByTestId('jan-import-dialog')
    for (const text of [en.modeLinkPro, en.modeLinkCon, en.modeSharedPro, en.modeSharedCon]) {
      expect(dialog).toHaveTextContent(text)
    }
    expect(dialog).toHaveTextContent(/Uses the disk space twice: 3\.7\d* GB more/)
  })

  it('needs a folder before moving models to a shared folder, and warns while Jan runs', async () => {
    h.pick.mockResolvedValue('/Volumes/Big/Models')
    show(install({ janRunning: true }))
    fireEvent.click(screen.getByTestId('jan-import-mode-shared'))
    expect(screen.getByTestId('jan-import-start')).toBeDisabled()
    expect(screen.getByText(en.quitJan)).toBeInTheDocument()
    fireEvent.click(screen.getByText(en.chooseFolder))
    await waitFor(() =>
      expect(screen.getByText('/Volumes/Big/Models')).toBeInTheDocument()
    )
    fireEvent.click(screen.getByTestId('jan-import-start'))
    expect(h.run).toHaveBeenCalledWith(
      expect.objectContaining({
        models: { mode: 'shared', folder: '/Volumes/Big/Models' },
      })
    )
  })

  it('disables parts Jan has nothing of', () => {
    show(install({ conversations: 0, apiKeys: 0, models: [] }))
    expect(screen.getByTestId('jan-import-conversations')).toBeDisabled()
    expect(screen.getByTestId('jan-import-api-keys')).toBeDisabled()
    expect(screen.getByTestId('jan-import-models')).toBeDisabled()
    expect(screen.getByTestId('jan-import-settings')).toBeChecked()
  })

  it('shows the error and stays open when the import fails', async () => {
    h.run.mockRejectedValue('Jan\'s data folder was not found.')
    show(install())
    fireEvent.click(screen.getByTestId('jan-import-start'))
    expect(await screen.findByRole('alert')).toHaveTextContent('not found')
    expect(screen.getByTestId('jan-import-start')).toBeInTheDocument()
  })
})
