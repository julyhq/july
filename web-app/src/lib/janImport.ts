import { getServiceHub } from '@/hooks/useServiceHub'

/** What July found in Jan's data folder (`jan_import_detect`). */
export interface JanInstall {
  dataFolder: string
  conversations: number
  assistants: number
  settings: number
  mcpServers: number
  /** `null` when Jan keeps no index of its stored keys. */
  apiKeys: number | null
  models: { engine: string; id: string; sizeBytes: number; inJuly: boolean }[]
  modelsBytes: number
  sameVolume: boolean
  freeBytes: number | null
  janRunning: boolean
}

export type ModelMode =
  | { mode: 'link' }
  | { mode: 'copy' }
  | { mode: 'shared'; folder: string }

export interface ImportOptions {
  conversations: boolean
  settings: boolean
  apiKeys: boolean
  models: ModelMode | null
}

export interface ImportReport {
  conversationsImported: number
  conversationsSkipped: number
  assistantsImported: number
  assistantsSkipped: number
  settingsImported: string[]
  mcpServersImported: number
  mcpServersSkipped: number
  apiKeysImported: number
  apiKeysSkipped: number
  modelsImported: number
  modelsSkipped: number
  bytesCopied: number
  warnings: string[]
  cancelled: boolean
}

export interface ImportProgress {
  step: string
  item: string
  bytesDone: number
  bytesTotal: number
}

export const JAN_IMPORT_PROGRESS_EVENT = 'jan-import-progress'

/** Where the report waits across the reload that follows an import. */
export const JAN_IMPORT_REPORT_KEY = 'july-jan-import-report'

export const detectJan = () =>
  getServiceHub().core().invoke<JanInstall | null>('jan_import_detect')

export const runJanImport = (options: ImportOptions) =>
  getServiceHub().core().invoke<ImportReport>('jan_import_run', { options })

export const cancelJanImport = () =>
  getServiceHub().core().invoke<void>('jan_import_cancel')

/** Models the import would bring over: those July does not have yet. */
export const modelsToImport = (install: JanInstall) =>
  install.models.filter((m) => !m.inJuly)

export const modelBytesToImport = (install: JanInstall) =>
  modelsToImport(install).reduce((sum, m) => sum + m.sizeBytes, 0)
