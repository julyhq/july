import { createFileRoute } from '@tanstack/react-router'
import { invoke } from '@tauri-apps/api/core'
import { useState } from 'react'
import { IconTerminal2 } from '@tabler/icons-react'
import { toast } from 'sonner'

import IntegrationModelSelector from '@/containers/IntegrationModelSelector'
import JulyCodeRecommendation from '@/containers/JulyCodeRecommendation'
import SettingsIntegrationPage from '@/containers/SettingsIntegrationPage'
import { Card, CardItem } from '@/containers/Card'
import { Button } from '@/components/ui/button'
import { useLocalApiServer } from '@/hooks/useLocalApiServer'
import { useAppState } from '@/hooks/useAppState'
import { useModelProvider } from '@/hooks/useModelProvider'
import { useServiceHub } from '@/hooks/useServiceHub'
import { useCodexSettings } from '@/hooks/useCodexSettings'
import { getLocalPropsExtension, readCtxLen } from '@/lib/llamacppRouterProps'
import { getModelToStart } from '@/utils/getModelToStart'

export const Route = createFileRoute('/settings/codex')({
  component: CodexIntegration,
})

const isLlamacppOption = (model: { providerName: string }) =>
  model.providerName === 'llamacpp'

function CodexIntegration() {
  const serviceHub = useServiceHub()
  const {
    corsEnabled,
    verboseLogs,
    serverHost,
    serverPort,
    setServerPort,
    apiPrefix,
    apiKey,
    trustedHosts,
    proxyTimeout,
    setLastServerModels,
  } = useLocalApiServer()
  const { serverStatus, setServerStatus } = useAppState()
  const { providers, selectedModel, selectedProvider, getProviderByName } =
    useModelProvider()
  const setActiveModels = useAppState((state) => state.setActiveModels)
  const { settings, setModel, clearSettings } = useCodexSettings()
  const [isSaving, setIsSaving] = useState(false)

  const ensureServerReady = async (): Promise<{
    model: string | null
    port: number
    host: string
  }> => {
    const llamacppProvider = providers.find(
      (provider) => provider.provider === 'llamacpp'
    )
    const isLlamacppModel = (id: string | null | undefined) =>
      Boolean(id && llamacppProvider?.models.some((model) => model.id === id))
    const started = getModelToStart({
      selectedModel,
      selectedProvider,
      getProviderByName,
    })
    const fallbackModel =
      started?.provider.provider === 'llamacpp'
        ? started.model
        : (llamacppProvider?.models[0]?.id ?? null)
    const targetModel =
      (settings.model && isLlamacppModel(settings.model)
        ? settings.model
        : null) ?? fallbackModel

    const loadedModels = (await serviceHub.models().getActiveModels()) || []
    if (targetModel && !loadedModels.includes(targetModel)) {
      const providerWithModel = providers.find((provider) =>
        provider.models.some((model) => model.id === targetModel)
      )

      if (providerWithModel) {
        await serviceHub.models().startModel(providerWithModel, targetModel, true)
        await serviceHub
          .models()
          .getActiveModels()
          .then((models) => setActiveModels(models || []))
      }
    }

    let actualPort: number | undefined
    try {
      actualPort = await window.core?.api?.startServer({
        host: serverHost,
        port: serverPort,
        prefix: apiPrefix,
        apiKey,
        trustedHosts,
        isCorsEnabled: corsEnabled,
        isVerboseEnabled: verboseLogs,
        proxyTimeout,
      })
    } catch (error) {
      const message = error instanceof Error ? error.message : String(error)
      if (!message.includes('already running')) {
        throw new Error(`Failed to start the local API server: ${message}`)
      }
    }

    if (actualPort && actualPort !== serverPort) {
      setServerPort(actualPort)
    }
    setServerStatus('running')

    const activeModels = await serviceHub.models().getActiveModels().catch(() => [] as string[])
    if (activeModels.length > 0) {
      const serverModels = activeModels.flatMap((id) => {
        const provider = providers.find((item) => item?.models?.some((model) => model.id === id))
        return provider ? [{ model: id, provider: provider.provider }] : []
      })
      if (serverModels.length > 0) setLastServerModels(serverModels)
    }

    return {
      model: targetModel,
      port: actualPort ?? serverPort,
      host: serverHost === '0.0.0.0' ? '127.0.0.1' : serverHost,
    }
  }

  const resolveContextWindow = async (
    modelId: string | null
  ): Promise<number | undefined> => {
    if (!modelId) return undefined
    const provider = providers.find((item) =>
      item.models.some((model) => model.id === modelId)
    )
    const model = provider?.models.find((item) => item.id === modelId)
    const configured = readCtxLen(model?.settings?.ctx_len?.controller_props?.value)
    if (configured) return configured
    const launched = readCtxLen(
      (
        await getLocalPropsExtension(provider?.provider)
          ?.getModelProps?.(modelId)
          .catch(() => undefined)
      )?.nCtx
    )
    if (launched) return launched
    if (!provider) return undefined
    return serviceHub
      .models()
      .getModelContextLimit(modelId, provider.provider)
      .catch(() => undefined)
  }

  const handleSave = async () => {
    try {
      setIsSaving(true)
      if (serverStatus === 'stopped') {
        toast.info('Starting server...', {
          description: 'Preparing server for Codex',
        })
      }

      const { model: targetModel, port, host } = await ensureServerReady()
      const contextWindow = await resolveContextWindow(targetModel)
      await invoke('write_codex_config', {
        baseUrl: `http://${host}:${port}${apiPrefix}`,
        apiKey: apiKey || null,
        model: targetModel,
        contextWindow,
      })
      if (!settings.model && targetModel) {
        setModel(targetModel)
      }
      toast.success('Codex configured to use July with the july profile', {
        description: 'Start Codex with: codex --profile july',
      })
    } catch (error) {
      const message = error instanceof Error ? error.message : String(error)
      if (message.startsWith('Failed to start the local API server')) {
        toast.error('Failed to start the local API server', {
          description: message.replace('Failed to start the local API server: ', ''),
        })
      } else {
        toast.error('Failed to update Codex config', {
          description: message,
        })
      }
    } finally {
      setIsSaving(false)
    }
  }

  const handleReset = async () => {
    try {
      await invoke('clear_codex_config')
      clearSettings()
      toast.success('Codex settings cleared')
    } catch (error) {
      const message = error instanceof Error ? error.message : String(error)
      toast.error('Failed to clear Codex config', {
        description: message,
      })
    }
  }

  return (
    <SettingsIntegrationPage>
      <Card
        header={
          <div className="mb-3 flex w-full items-center gap-3">
            <div className="flex h-5 w-5 items-center justify-center rounded-sm border border-border/60 bg-secondary/40 shrink-0">
              <IconTerminal2 size={13} className="text-foreground" />
            </div>
            <h1 className="text-foreground font-studio font-medium text-base">
              Codex integration
            </h1>
          </div>
        }
      >
        <CardItem
          title="Model"
          description="Codex"
          actions={
            <IntegrationModelSelector
              providers={providers}
              selectedModel={settings.model}
              onSelect={setModel}
              placeholder="Select Model"
              allowEmptyOption
              filterModel={isLlamacppOption}
              showSize
            />
          }
          descriptionOutside={
            <div className="flex flex-col gap-2">
              <JulyCodeRecommendation
                selectedModel={settings.model}
                onSelect={setModel}
              />
            </div>
          }
        />
        <div className="flex mt-2 justify-end gap-2 border-t pt-4">
          <div className="flex gap-2">
            <Button size="sm" variant="outline" onClick={handleReset}>
              Reset
            </Button>
            <Button size="sm" onClick={handleSave} disabled={isSaving}>
              {isSaving ? 'Saving...' : 'Save & Enable'}
            </Button>
          </div>
        </div>
      </Card>
    </SettingsIntegrationPage>
  )
}
