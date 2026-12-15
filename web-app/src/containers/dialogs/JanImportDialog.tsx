import { useCallback, useEffect, useState } from 'react'
import { useTranslation } from '@/i18n/react-i18next-compat'
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from '@/components/ui/dialog'
import { Button } from '@/components/ui/button'
import { Progress } from '@/components/ui/progress'
import { useServiceHub } from '@/hooks/useServiceHub'
import { formatBytes } from '@/lib/utils'
import {
  cancelJanImport,
  JAN_IMPORT_PROGRESS_EVENT,
  JAN_IMPORT_REPORT_KEY,
  modelBytesToImport,
  modelsToImport,
  runJanImport,
  type ImportProgress,
  type JanInstall,
  type ModelMode,
} from '@/lib/janImport'

type ModeId = ModelMode['mode']

interface JanImportDialogProps {
  install: JanInstall
  open: boolean
  onOpenChange: (open: boolean) => void
}

interface CheckRowProps {
  checked: boolean
  disabled?: boolean
  onChange: (checked: boolean) => void
  title: string
  description: string
  testId: string
}

function CheckRow({
  checked,
  disabled,
  onChange,
  title,
  description,
  testId,
}: CheckRowProps) {
  return (
    <label
      className={`flex items-start gap-2 ${disabled ? 'opacity-50' : 'cursor-pointer'}`}
    >
      <input
        type="checkbox"
        checked={checked}
        disabled={disabled}
        data-testid={testId}
        onChange={(e) => onChange(e.target.checked)}
        className="mt-0.5 h-4 w-4 rounded border-border accent-primary cursor-pointer"
      />
      <div className="flex flex-col">
        <span className="text-sm font-medium text-foreground">{title}</span>
        <span className="text-xs text-muted-foreground">{description}</span>
      </div>
    </label>
  )
}

/**
 * Lets the user pick which parts of Jan's data to import and, for models, how:
 * each mode's trade-off is spelled out, because the right one depends on the
 * user's disks and on whether they keep Jan.
 */
export function JanImportDialog({
  install,
  open,
  onOpenChange,
}: JanImportDialogProps) {
  const { t } = useTranslation()
  const serviceHub = useServiceHub()
  const models = modelsToImport(install)
  const modelBytes = modelBytesToImport(install)
  const hasSettings = install.settings > 0 || install.mcpServers > 0
  const hasKeys = install.apiKeys !== 0

  const [conversations, setConversations] = useState(install.conversations > 0)
  const [settings, setSettings] = useState(hasSettings)
  const [apiKeys, setApiKeys] = useState(hasKeys)
  const [includeModels, setIncludeModels] = useState(models.length > 0)
  const copyFits =
    install.freeBytes === null || install.freeBytes >= modelBytes
  const [mode, setMode] = useState<ModeId>(
    install.sameVolume ? 'link' : 'shared'
  )
  const [folder, setFolder] = useState('')
  const [running, setRunning] = useState(false)
  const [progress, setProgress] = useState<ImportProgress | null>(null)
  const [error, setError] = useState<string | null>(null)

  useEffect(() => {
    if (!running) return
    let unlisten: (() => void) | undefined
    serviceHub
      .events()
      .listen(JAN_IMPORT_PROGRESS_EVENT, (event) =>
        setProgress(event.payload as ImportProgress)
      )
      .then((fn) => {
        unlisten = fn
      })
      .catch(() => {})
    return () => unlisten?.()
  }, [running, serviceHub])

  const pickFolder = useCallback(async () => {
    const picked = await serviceHub.dialog().open({ directory: true })
    if (typeof picked === 'string') setFolder(picked)
  }, [serviceHub])

  const modeAvailable = (id: ModeId) =>
    id === 'link' ? install.sameVolume : id === 'copy' ? copyFits : true

  const modelMode: ModelMode | null = !includeModels
    ? null
    : mode === 'shared'
      ? { mode: 'shared', folder }
      : { mode }

  const nothingChosen =
    !conversations && !settings && !apiKeys && !includeModels
  const blocked =
    nothingChosen ||
    (includeModels &&
      (!modeAvailable(mode) || (mode === 'shared' && folder === '')))

  const start = async () => {
    setError(null)
    setProgress(null)
    setRunning(true)
    try {
      const report = await runJanImport({
        conversations,
        settings,
        apiKeys,
        models: modelMode,
      })
      // Reload straight away: imported settings live in the backend store, and
      // the stores in this page would otherwise write their old state over
      // them. The report is shown after the reload.
      sessionStorage.setItem(JAN_IMPORT_REPORT_KEY, JSON.stringify(report))
      window.location.reload()
    } catch (err) {
      setError(String(err))
      setRunning(false)
    }
  }

  const stepLabel = (step: string) => {
    switch (step) {
      case 'conversations':
        return t('janImport:stepConversations')
      case 'settings':
        return t('janImport:stepSettings')
      case 'apiKeys':
        return t('janImport:stepApiKeys')
      case 'models':
        return t('janImport:stepModels')
      default:
        return t('janImport:stepStarting')
    }
  }

  const modeOptions: {
    id: ModeId
    title: string
    pro: string
    con: string
    unavailable?: string
  }[] = [
    {
      id: 'link',
      title: t('janImport:modeLinkTitle'),
      pro: t('janImport:modeLinkPro'),
      con: t('janImport:modeLinkCon'),
      unavailable: install.sameVolume
        ? undefined
        : t('janImport:modeLinkUnavailable'),
    },
    {
      id: 'copy',
      title: t('janImport:modeCopyTitle'),
      pro: t('janImport:modeCopyPro'),
      con: t('janImport:modeCopyCon', { size: formatBytes(modelBytes) }),
      unavailable: copyFits
        ? undefined
        : t('janImport:modeCopyUnavailable', {
            free: formatBytes(install.freeBytes ?? 0),
          }),
    },
    {
      id: 'shared',
      title: t('janImport:modeSharedTitle'),
      pro: t('janImport:modeSharedPro'),
      con: t('janImport:modeSharedCon'),
    },
  ]

  const percent =
    progress && progress.bytesTotal > 0
      ? Math.min(100, (progress.bytesDone / progress.bytesTotal) * 100)
      : undefined

  return (
    <Dialog
      open={open}
      onOpenChange={(next) => {
        if (!running) onOpenChange(next)
      }}
    >
      <DialogContent
        className="sm:max-w-[520px] max-w-[90vw] max-h-[90vh] overflow-y-auto"
        data-testid="jan-import-dialog"
      >
        <DialogHeader>
          <DialogTitle>{t('janImport:title')}</DialogTitle>
          <DialogDescription>
            {t('janImport:description', { folder: install.dataFolder })}
          </DialogDescription>
        </DialogHeader>

        {running ? (
          <div className="flex flex-col gap-3 py-2" data-testid="jan-import-progress">
            <span className="text-sm text-foreground">
              {stepLabel(progress?.step ?? '')}
              {progress?.item ? `: ${progress.item}` : ''}
            </span>
            {percent !== undefined && <Progress value={percent} />}
            {progress && progress.bytesTotal > 0 && (
              <span className="text-xs text-muted-foreground">
                {formatBytes(progress.bytesDone)} /{' '}
                {formatBytes(progress.bytesTotal)}
              </span>
            )}
          </div>
        ) : (
          <div className="flex flex-col gap-3 pt-1">
            <CheckRow
              testId="jan-import-conversations"
              checked={conversations}
              disabled={install.conversations === 0}
              onChange={setConversations}
              title={t('janImport:conversations')}
              description={t('janImport:conversationsDesc', {
                count: install.conversations,
                assistants: install.assistants,
              })}
            />
            <CheckRow
              testId="jan-import-settings"
              checked={settings}
              disabled={!hasSettings}
              onChange={setSettings}
              title={t('janImport:settings')}
              description={t('janImport:settingsDesc', {
                servers: install.mcpServers,
              })}
            />
            <CheckRow
              testId="jan-import-api-keys"
              checked={apiKeys}
              disabled={!hasKeys}
              onChange={setApiKeys}
              title={t('janImport:apiKeys')}
              description={
                install.apiKeys === null
                  ? t('janImport:apiKeysUnknownDesc')
                  : t('janImport:apiKeysDesc', { count: install.apiKeys })
              }
            />
            <CheckRow
              testId="jan-import-models"
              checked={includeModels}
              disabled={models.length === 0}
              onChange={setIncludeModels}
              title={t('janImport:models')}
              description={t('janImport:modelsDesc', {
                count: models.length,
                size: formatBytes(modelBytes),
              })}
            />

            {includeModels && (
              <div
                className="ml-6 flex flex-col gap-2"
                role="radiogroup"
                aria-label={t('janImport:modeLabel')}
              >
                {modeOptions.map((option) => {
                  const available = !option.unavailable
                  return (
                    <label
                      key={option.id}
                      className={`flex items-start gap-2 rounded-lg border p-2.5 ${
                        mode === option.id ? 'border-primary' : 'border-border'
                      } ${available ? 'cursor-pointer' : 'opacity-50'}`}
                    >
                      <input
                        type="radio"
                        name="jan-import-model-mode"
                        data-testid={`jan-import-mode-${option.id}`}
                        checked={mode === option.id}
                        disabled={!available}
                        onChange={() => setMode(option.id)}
                        className="mt-1 h-3.5 w-3.5 accent-primary"
                      />
                      <div className="flex flex-col gap-0.5">
                        <span className="text-sm font-medium text-foreground">
                          {option.title}
                        </span>
                        <span className="text-xs text-muted-foreground">
                          + {option.pro}
                        </span>
                        <span className="text-xs text-muted-foreground">
                          − {option.con}
                        </span>
                        {option.unavailable && (
                          <span className="text-xs text-destructive">
                            {option.unavailable}
                          </span>
                        )}
                        {option.id === 'shared' && mode === 'shared' && (
                          <div className="mt-1.5 flex flex-col gap-1.5">
                            <div className="flex items-center gap-2">
                              <Button
                                variant="outline"
                                size="sm"
                                onClick={(e) => {
                                  e.preventDefault()
                                  void pickFolder()
                                }}
                              >
                                {t('janImport:chooseFolder')}
                              </Button>
                              <span
                                className="truncate text-xs text-foreground"
                                title={folder}
                              >
                                {folder || t('janImport:noFolder')}
                              </span>
                            </div>
                            {install.janRunning && (
                              <span className="text-xs text-destructive">
                                {t('janImport:quitJan')}
                              </span>
                            )}
                          </div>
                        )}
                      </div>
                    </label>
                  )
                })}
              </div>
            )}

            {error && (
              <p className="text-xs text-destructive" role="alert">
                {error}
              </p>
            )}
          </div>
        )}

        <DialogFooter className="flex flex-col-reverse sm:flex-row sm:justify-end gap-2">
          {running ? (
            <Button
              variant="ghost"
              size="sm"
              onClick={() => void cancelJanImport()}
            >
              {t('janImport:cancelImport')}
            </Button>
          ) : (
            <>
              <Button
                variant="ghost"
                size="sm"
                onClick={() => onOpenChange(false)}
              >
                {t('common:cancel')}
              </Button>
              <Button
                size="sm"
                disabled={blocked}
                onClick={() => void start()}
                data-testid="jan-import-start"
              >
                {t('janImport:start')}
              </Button>
            </>
          )}
        </DialogFooter>
      </DialogContent>
    </Dialog>
  )
}
