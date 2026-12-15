#!/usr/bin/env node
// Fails when a rolldown build left a compile-time constant unreplaced.
//
// Rolldown 1.x reads `define` from `transform.define` and ignores a top-level
// `define` without a warning, so a bundle can build cleanly and then throw
// "Can't find variable: SETTINGS" when the app loads it. This reads each
// rolldown config, refuses a top-level `define`, and checks that none of the
// defined names is left in the built output.
import { existsSync, readdirSync, readFileSync } from 'node:fs'
import { dirname, join, resolve } from 'node:path'
import { fileURLToPath, pathToFileURL } from 'node:url'

// No git here: the Windows build runs this from a shell without git on PATH.
const root = resolve(dirname(fileURLToPath(import.meta.url)), '..')
const CONFIG = 'rolldown.config.mjs'
const packageDirs = ['core', 'extensions', 'extensions-samples'].flatMap((top) => {
  if (top === 'core') return ['core']
  const base = join(root, top)
  if (!existsSync(base)) return []
  return readdirSync(base, { withFileTypes: true })
    .filter((d) => d.isDirectory())
    .map((d) => join(top, d.name))
})
const configs = packageDirs
  .map((dir) => join(dir, CONFIG))
  .filter((rel) => existsSync(join(root, rel)))

const problems = configs.length ? [] : [`no ${CONFIG} found under ${root}`]
let checked = 0
for (const rel of configs) {
  const dir = dirname(join(root, rel))
  const mod = await import(pathToFileURL(join(root, rel)).href)
  const entries = [mod.default].flat()
  for (const entry of entries) {
    if (entry.define) {
      problems.push(`${rel}: top-level define is ignored by rolldown; move it under transform.define`)
    }
    const names = Object.keys(entry.transform?.define ?? {})
    if (names.length === 0) continue
    const file = entry.output?.file
    if (!file) continue
    const out = join(dir, file)
    if (!existsSync(out)) {
      problems.push(`${rel}: ${file} is not built; build it before this check`)
      continue
    }
    const code = readFileSync(out, 'utf8')
    for (const name of names) {
      if (new RegExp(`\\b${name}\\b`).test(code)) {
        problems.push(`${rel}: ${file} still refers to ${name}`)
      }
    }
    checked++
  }
}

if (problems.length) {
  console.error('Unreplaced build-time constants:\n  ' + problems.join('\n  '))
  process.exit(1)
}
console.log(`Build-time constants replaced in ${checked} bundle(s).`)
