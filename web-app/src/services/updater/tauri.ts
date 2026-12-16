/**
 * Tauri Updater Service - Desktop implementation
 *
 * 1. Checks the update feed through the check_for_app_updates command, which
 *    reads the endpoints in tauri.conf.json. The request carries no install
 *    or session identifier.
 * 2. Falls back to Tauri's built-in check if that fails.
 * 3. Uses Tauri's built-in updater for download/install (with signature
 *    verification against the public key in tauri.conf.json).
 */

import { check, Update } from '@tauri-apps/plugin-updater'
import { invoke } from '@tauri-apps/api/core'
import type { UpdateInfo, UpdateProgressEvent } from './types'
import { DefaultUpdaterService } from './default'

// Get current app version
async function getCurrentVersion(): Promise<string> {
  try {
    const { getVersion } = await import('@tauri-apps/api/app')
    return await getVersion()
  } catch {
    return '0.0.0'
  }
}

export class TauriUpdaterService extends DefaultUpdaterService {
  /**
   * Check for updates through check_for_app_updates.
   * Falls back to standard Tauri updater if that check fails
   */
  async check(): Promise<UpdateInfo | null> {
    try {
      const currentVersion = await getCurrentVersion()

      // Try the app's own update check first
      try {
        const customUpdate = await invoke<{
          version: string
          notes?: string
          pub_date?: string
          url?: string
          signature?: string
        } | null>('check_for_app_updates', {
          currentVersion,
        })

        if (customUpdate) {
          console.log('Update found via custom updater:', customUpdate.version)
          return {
            version: customUpdate.version,
            date: customUpdate.pub_date,
            body: customUpdate.notes,
            signature: customUpdate.signature,
          }
        }
      } catch (customError) {
        console.warn('Custom updater check failed, falling back to standard Tauri updater:', customError)
      }

      // Fallback to standard Tauri updater (uses tauri.conf.json endpoints)
      const update: Update | null = await check()
      
      if (!update) return null

      return {
        version: update.version,
        date: update.date,
        body: update.body,
      }
    } catch (error) {
      // Rethrown so a check the user asked for can say it failed, rather than
      // reporting "latest version" when the update server was not reached.
      console.error('Error checking for updates in Tauri:', error)
      throw error
    }
  }

  async installAndRestart(): Promise<void> {
    try {
      const update = await check()
      if (update) {
        await update.downloadAndInstall()
        // Note: Auto-restart happens after installation
      }
    } catch (error) {
      console.error('Error installing update in Tauri:', error)
      throw error
    }
  }

  async downloadAndInstallWithProgress(
    progressCallback: (event: UpdateProgressEvent) => void
  ): Promise<void> {
    try {
      const update = await check()
      if (!update) {
        throw new Error('No update available')
      }

      // Download and verify first, then stop everything the app started, then
      // run the installer. `downloadAndInstall` would exit the process (Windows)
      // or swap the bundle (macOS/Linux) without raising `RunEvent::Exit`, so
      // the engine, MCP servers and agent shells would be left running. The
      // cleanup sits between the two so a failed download or signature check
      // leaves the running app untouched.
      await update.download((event) => {
        try {
          // Forward the event to the callback
          progressCallback(event as UpdateProgressEvent)
        } catch (callbackError) {
          console.warn('Error in download progress callback:', callbackError)
        }
      })
      await invoke('shutdown_for_update')
      try {
        await update.install()
      } catch (installError) {
        // The app is still running, so bring back what `shutdown_for_update`
        // stopped. The engine restarts on the next model load, MCP servers do
        // not, and a failed restart must not hide the install error.
        await invoke('restart_mcp_servers').catch((restartError) => {
          console.warn('Could not restart MCP servers after a failed install:', restartError)
        })
        throw installError
      }
    } catch (error) {
      console.error('Error downloading update with progress in Tauri:', error)
      throw error
    }
  }
}

