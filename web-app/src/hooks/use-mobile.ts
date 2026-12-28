import * as React from 'react'

/**
 * The exact opposite of Tailwind's `md:`. The sidebar is hidden by an `md:`
 * class and its header button is shown by this hook, so the two must agree at
 * every width. `md` is 48rem, not 768px: where the default font size isn't
 * 16px (text scaling on Linux), a pixel width leaves a range with neither.
 */
export const MOBILE_QUERY = 'not all and (min-width: 48rem)'

function subscribe(onChange: () => void) {
  const query = window.matchMedia(MOBILE_QUERY)
  query.addEventListener('change', onChange)
  // The change event alone can miss the resize a window manager does at launch.
  window.addEventListener('resize', onChange)
  return () => {
    query.removeEventListener('change', onChange)
    window.removeEventListener('resize', onChange)
  }
}

// The query's own answer, not innerWidth, which can still be the old width.
const isMobile = () => window.matchMedia(MOBILE_QUERY).matches

export function useIsMobile() {
  return React.useSyncExternalStore(subscribe, isMobile, () => false)
}
