import { useEffect, useState } from 'react'
import { detectJan, type JanInstall } from '@/lib/janImport'

/**
 * Jan's data on this computer, if any. Detection only reads files: it never
 * touches the keyring, so it can run without the user asking.
 */
export function useJanInstall() {
  const [install, setInstall] = useState<JanInstall | null>(null)
  const [checked, setChecked] = useState(false)

  useEffect(() => {
    let alive = true
    // Inside a promise, so a hub without core() (the web build, a test's
    // mock) reads as "no Jan" instead of throwing during render.
    Promise.resolve()
      .then(detectJan)
      .then((found) => {
        if (alive) setInstall(found)
      })
      .catch(() => {
        if (alive) setInstall(null)
      })
      .finally(() => {
        if (alive) setChecked(true)
      })
    return () => {
      alive = false
    }
  }, [])

  return { install, checked }
}
