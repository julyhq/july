import { render, screen } from '@testing-library/react'
import { describe, expect, it, vi } from 'vitest'
import { DynamicControllerSetting } from '../dynamicControllerSetting'

const renderSlider = (disabledReason?: string) =>
  render(
    <DynamicControllerSetting
      controllerType="slider"
      controllerProps={{ value: 0.65, min: 0, max: 1, step: 0.01 }}
      disabledReason={disabledReason}
      onChange={vi.fn()}
    />
  )

describe('DynamicControllerSetting', () => {
  // jsdom doesn't implement `inert`, so check the attribute the browser acts on.
  it('makes the slider and its number box inert while disabled', () => {
    renderSlider('Temperature is 0')
    for (const role of ['slider', 'textbox']) {
      const control = screen.getByRole(role, { hidden: true })
      expect(control.closest('[inert]')).not.toBeNull()
    }
  })

  it('keeps the reason on an element that still gets hover', () => {
    renderSlider('Temperature is 0')
    expect(screen.getByTitle('Temperature is 0')).not.toHaveAttribute('inert')
  })

  it('leaves an enabled slider reachable', () => {
    renderSlider()
    expect(screen.getByRole('slider').closest('[inert]')).toBeNull()
  })
})
