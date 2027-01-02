import { describe, it, expect, vi, beforeEach } from 'vitest'
import { render, screen, waitFor, fireEvent, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import '@testing-library/jest-dom'

const hoisted = vi.hoisted(() => ({
  getMtpInfo: vi.fn(),
  updateMtpSettings: vi.fn(),
}))

vi.mock('@/hooks/useServiceHub', () => {
  const hub = {
    models: () => ({
      getMtpInfo: hoisted.getMtpInfo,
      updateMtpSettings: hoisted.updateMtpSettings,
    }),
  }
  return { useServiceHub: () => hub, getServiceHub: () => hub }
})

vi.mock('@/i18n/react-i18next-compat', () => ({
  useTranslation: () => ({ t: (k: string) => k }),
}))

import { SpecDraftPanel } from '../ModelSetting'

const ENABLE = 'common:modelSettings.specDraft.enable'
const PROBABILISTIC = 'common:modelSettings.specDraft.probabilistic'
const DRAFT_MODEL = 'common:modelSettings.specDraft.draftModel'
const SPEC_TYPE = 'common:modelSettings.specDraft.specType'

const model = (id: string, extra: Record<string, unknown> = {}) =>
  ({ id, displayName: id, ...extra }) as unknown as Model

// llama.cpp is linked into the worker at a pinned version, so there is no
// backend build number left to gate MTP on.
describe('SpecDraftPanel', () => {
  beforeEach(() => {
    vi.clearAllMocks()
    hoisted.updateMtpSettings.mockResolvedValue(undefined)
  })

  it('offers the toggle for a model with MTP heads', async () => {
    hoisted.getMtpInfo.mockResolvedValue({ mtp_layers: 2, mtp: false })
    render(<SpecDraftPanel modelId="glm" models={[]} />)

    const toggle = await screen.findByRole('switch', { name: ENABLE })
    expect(toggle).toBeEnabled()
    // The draft tunables only appear once speculative decoding is on.
    expect(
      screen.queryByRole('switch', { name: PROBABILISTIC })
    ).not.toBeInTheDocument()
  })

  it('reports a model whose MTP is already on as on', async () => {
    hoisted.getMtpInfo.mockResolvedValue({ mtp_layers: 2, mtp: true })
    render(<SpecDraftPanel modelId="glm" models={[]} />)

    const toggle = await screen.findByRole('switch', { name: ENABLE })
    expect(toggle).toBeChecked()
  })

  // greedy is upstream's default, so turning probabilistic off clears the key
  // rather than writing `greedy`.
  it('persists probabilistic draft sampling and clears it when turned off', async () => {
    hoisted.getMtpInfo.mockResolvedValue({
      mtp_layers: 2,
      mtp: true,
      spec_draft_sampling: 'probabilistic',
    })
    render(<SpecDraftPanel modelId="glm" models={[]} />)

    const toggle = await screen.findByRole('switch', { name: PROBABILISTIC })
    expect(toggle).toBeChecked()
    fireEvent.click(toggle)
    await waitFor(() =>
      expect(hoisted.updateMtpSettings).toHaveBeenCalledWith('glm', {
        spec_draft_sampling: null,
      })
    )
    fireEvent.click(toggle)
    await waitFor(() =>
      expect(hoisted.updateMtpSettings).toHaveBeenLastCalledWith('glm', {
        spec_draft_sampling: 'probabilistic',
      })
    )
  })

  it('offers n-gram speculation and a draft model without MTP heads', async () => {
    hoisted.getMtpInfo.mockResolvedValue({ mtp_layers: 0, mtp: false })
    render(<SpecDraftPanel modelId="llama" models={[]} />)

    await waitFor(() => expect(hoisted.getMtpInfo).toHaveBeenCalled())
    expect(screen.queryByRole('switch')).not.toBeInTheDocument()
    expect(screen.getByRole('group', { name: DRAFT_MODEL })).toBeInTheDocument()
    expect(screen.getByRole('group', { name: SPEC_TYPE })).toBeInTheDocument()
  })

  it('lists only other non-embedding models as draft candidates', async () => {
    hoisted.getMtpInfo.mockResolvedValue({ mtp_layers: 0, mtp: false })
    const user = userEvent.setup()
    render(
      <SpecDraftPanel
        modelId="main"
        models={[
          model('main'),
          model('draft-3b', { displayName: 'Draft 3B' }),
          model('embedder', { embedding: true }),
        ]}
      />
    )

    const group = await screen.findByRole('group', { name: DRAFT_MODEL })
    await user.click(within(group).getByRole('button'))
    expect(
      await screen.findByRole('menuitem', { name: 'Draft 3B' })
    ).toBeInTheDocument()
    expect(screen.queryByRole('menuitem', { name: 'main' })).toBeNull()
    expect(screen.queryByRole('menuitem', { name: 'embedder' })).toBeNull()

    await user.click(screen.getByRole('menuitem', { name: 'Draft 3B' }))
    await waitFor(() =>
      expect(hoisted.updateMtpSettings).toHaveBeenCalledWith('main', {
        draft_model_id: 'draft-3b',
      })
    )
  })

  it('clears the draft model when None is picked', async () => {
    hoisted.getMtpInfo.mockResolvedValue({
      mtp_layers: 0,
      mtp: false,
      draft_model_id: 'draft-3b',
    })
    const user = userEvent.setup()
    render(
      <SpecDraftPanel
        modelId="main"
        models={[model('main'), model('draft-3b', { displayName: 'Draft 3B' })]}
      />
    )

    const group = await screen.findByRole('group', { name: DRAFT_MODEL })
    await user.click(within(group).getByRole('button'))
    await user.click(
      await screen.findByRole('menuitem', {
        name: 'common:modelSettings.specDraft.draftModelNone',
      })
    )
    await waitFor(() =>
      expect(hoisted.updateMtpSettings).toHaveBeenCalledWith('main', {
        draft_model_id: null,
      })
    )
  })

  it('persists a model-free n-gram speculative type', async () => {
    hoisted.getMtpInfo.mockResolvedValue({ mtp_layers: 0, mtp: false })
    const user = userEvent.setup()
    render(<SpecDraftPanel modelId="main" models={[model('main')]} />)

    const group = await screen.findByRole('group', { name: SPEC_TYPE })
    await user.click(within(group).getByRole('button'))
    await user.click(await screen.findByRole('menuitem', { name: 'ngram-mod' }))
    await waitFor(() =>
      expect(hoisted.updateMtpSettings).toHaveBeenCalledWith('main', {
        ngram_type: 'ngram-mod',
      })
    )
  })
})
