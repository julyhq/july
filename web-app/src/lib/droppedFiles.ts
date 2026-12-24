import { invoke } from '@tauri-apps/api/core'

/**
 * Save a file dropped onto the page and return its path. The webview gives a
 * dropped file's contents but not its location, and documents are parsed from
 * a path. The backend deletes these copies the next time the app starts.
 */
export async function saveDroppedFile(file: File): Promise<string> {
  const dataUrl = await new Promise<string>((resolve, reject) => {
    const reader = new FileReader()
    reader.onload = () => resolve(String(reader.result))
    // A dropped folder also ends up here: it has a name but can't be read.
    reader.onerror = () => reject(new Error(`Couldn't read ${file.name}`))
    reader.readAsDataURL(file)
  })
  return invoke<string>('save_dropped_file', {
    name: file.name,
    data: dataUrl.slice(dataUrl.indexOf(',') + 1),
  })
}
