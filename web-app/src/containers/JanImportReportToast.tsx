import { useCallback, useEffect } from 'react'
import { toast } from 'sonner'
import { useTranslation } from '@/i18n/react-i18next-compat'
import { JAN_IMPORT_REPORT_KEY } from '@/lib/janImport'

/** Show the report an import left before the page reloaded. */
function useJanImportReportToast(
  show: (title: string, description: string) => void
) {
  const { t } = useTranslation()
  useEffect(() => {
    const stored = sessionStorage.getItem(JAN_IMPORT_REPORT_KEY)
    if (!stored) return
    sessionStorage.removeItem(JAN_IMPORT_REPORT_KEY)
    try {
      const report = JSON.parse(stored)
      const parts = [
        t('janImport:reportConversations', {
          count: report.conversationsImported ?? 0,
        }),
        t('janImport:reportSettings', {
          count: report.settingsImported?.length ?? 0,
        }),
        t('janImport:reportApiKeys', { count: report.apiKeysImported ?? 0 }),
        t('janImport:reportModels', { count: report.modelsImported ?? 0 }),
      ]
      const warnings: string[] = report.warnings ?? []
      show(
        report.cancelled
          ? t('janImport:reportCancelled')
          : t('janImport:reportDone'),
        [parts.join(' · '), ...warnings].join('\n')
      )
    } catch {
      // A report that doesn't parse has nothing worth showing.
    }
  }, [show, t])
}

/** Mounted once at the root: shows the report of an import that just ran. */
export function JanImportReportToast() {
  const show = useCallback((title: string, description: string) => {
    toast.success(title, { description, duration: 10000 })
  }, [])
  useJanImportReportToast(show)
  return null
}
