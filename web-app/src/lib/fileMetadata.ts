/**
 * Utility functions for embedding and extracting file metadata from user prompts
 */

export interface FileMetadata {
  id: string
  name: string
  type?: string
  size?: number
  chunkCount?: number
  injectionMode?: 'inline' | 'embeddings'
}

const FILE_METADATA_START = '[ATTACHED_FILES]'
const FILE_METADATA_END = '[/ATTACHED_FILES]'

/**
 * Inject file metadata into user prompt at the end
 * @param prompt - The user's message
 * @param files - Array of file metadata
 * @returns Prompt with embedded file metadata
 */
export function injectFilesIntoPrompt(
  prompt: string,
  files: FileMetadata[]
): string {
  if (!files || files.length === 0) return prompt

  const fileLines = files
    .map((file) => {
      const parts = [`file_id: ${file.id}`, `name: ${file.name}`]
      if (file.type) parts.push(`type: ${file.type}`)
      if (typeof file.size === 'number') parts.push(`size: ${file.size}`)
      if (typeof file.chunkCount === 'number') parts.push(`chunks: ${file.chunkCount}`)
      if (file.injectionMode) parts.push(`mode: ${file.injectionMode}`)
      return `- ${parts.join(', ')}`
    })
    .join('\n')

  const fileBlock = `\n\n${FILE_METADATA_START}\n${fileLines}\n${FILE_METADATA_END}`

  return prompt + fileBlock
}

/**
 * Extract file metadata from user prompt
 * @param prompt - The prompt potentially containing file metadata
 * @returns Object containing extracted files and clean prompt
 */
export function extractFilesFromPrompt(prompt: string): {
  files: FileMetadata[]
  cleanPrompt: string
} {
  const text = prompt.trimEnd()
  if (!text.endsWith(`\n${FILE_METADATA_END}`)) {
    return { files: [], cleanPrompt: prompt }
  }

  // Only consume the final block. Earlier markers can be part of the message.
  const lines = text.split('\n')
  lines.pop()

  let start = lines.length - 1
  for (; start >= 0; start--) {
    const line = lines[start].trimEnd()
    if (line === FILE_METADATA_START) break
    if (line === FILE_METADATA_END) return { files: [], cleanPrompt: prompt }
  }
  if (start < 0) return { files: [], cleanPrompt: prompt }

  // Parse file metadata (flexible key:value parser)
  const files: FileMetadata[] = []
  for (const line of lines.slice(start + 1)) {
    const trimmed = line.replace(/^\s*-\s*/, '').trim()
    // A comma in a filename (or fallback file_id) is data, not a field
    // boundary. Only split where a key:value field follows it.
    const parts = trimmed.split(/,\s*(?=[\w-]+\s*:)/)
    const map: Record<string, string> = {}
    for (const part of parts) {
      const [k, ...rest] = part.split(':')
      if (!k || rest.length === 0) continue
      map[k.trim()] = rest.join(':').trim()
    }
    const id = map['file_id']
    const name = map['name']
    if (!id || !name) continue
    const type = map['type']
    const size = map['size'] ? Number(map['size']) : undefined
    const chunkCount = map['chunks'] ? Number(map['chunks']) : undefined
    const fileObj: FileMetadata = { id, name };
    if (type) {
      fileObj.type = type;
    }
    if (typeof size === 'number' && !Number.isNaN(size)) {
      fileObj.size = size;
    }
    if (typeof chunkCount === 'number' && !Number.isNaN(chunkCount)) {
      fileObj.chunkCount = chunkCount;
    }
    const injectionMode = map['mode']
    if (injectionMode === 'inline' || injectionMode === 'embeddings') {
      fileObj.injectionMode = injectionMode
    }
    files.push(fileObj);
  }

  if (!files.length) return { files: [], cleanPrompt: prompt }

  return { files, cleanPrompt: lines.slice(0, start).join('\n').trim() }
}
