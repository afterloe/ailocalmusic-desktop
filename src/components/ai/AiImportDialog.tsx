import { useEffect, useState } from 'react'
import { open, save } from '@tauri-apps/plugin-dialog'
import { writeText } from '@tauri-apps/plugin-clipboard-manager'
import {
  aiBuildLibrary,
  aiImportExternalFile,
  aiImportExternalText,
  aiSaveLibrary,
} from '../../api/ipc'
import type {
  AiLibraryExport,
  AiOptions,
  AiRecommendationResult,
} from '../../api/types'
import { formatAppError } from '../../lib/errors'
import { dialogPortal } from '../ui/DialogPortal'
import { Icon } from '../ui/Icon'

interface AiImportDialogProps {
  options: AiOptions
  onCancel: () => void
  onImported: (result: AiRecommendationResult) => void
}

function dateStamp(): string {
  const date = new Date()
  return `${date.getFullYear()}-${String(date.getMonth() + 1).padStart(2, '0')}-${String(
    date.getDate(),
  ).padStart(2, '0')}`
}

export function AiImportDialog({
  options,
  onCancel,
  onImported,
}: AiImportDialogProps) {
  const [exportData, setExportData] = useState<AiLibraryExport | null>(null)
  const [promptExpanded, setPromptExpanded] = useState(false)
  const [jsonText, setJsonText] = useState('')
  const [status, setStatus] = useState('')
  const [error, setError] = useState('')
  const [busy, setBusy] = useState(false)

  useEffect(() => {
    let alive = true
    void aiBuildLibrary(options)
      .then((value) => {
        if (alive) {
          setExportData(value)
        }
      })
      .catch((reason) => {
        if (alive) {
          setError(formatAppError(reason))
        }
      })
    return () => {
      alive = false
    }
  }, [options])

  const saveLibrary = async (): Promise<void> => {
    if (!exportData) {
      return
    }
    setError('')
    try {
      const path = await save({
        defaultPath: `AI本地曲库_${dateStamp()}.txt`,
        filters: [{ name: '曲库文本', extensions: ['txt'] }],
      })
      if (!path) {
        return
      }
      await aiSaveLibrary(options, path)
      setStatus('曲库 TXT 已保存，可把文件作为附件发给外部模型。')
    } catch (reason) {
      setError(formatAppError(reason))
    }
  }

  const copyPrompt = async (): Promise<void> => {
    if (!exportData) {
      return
    }
    setError('')
    try {
      await writeText(exportData.prompt)
      setStatus('提示词已复制。')
    } catch (reason) {
      setError(formatAppError(reason))
    }
  }

  const importText = async (): Promise<void> => {
    if (jsonText.trim().length === 0) {
      setError('请先粘贴模型返回的 JSON')
      return
    }
    setBusy(true)
    setError('')
    try {
      const result = await aiImportExternalText(jsonText)
      onImported(result)
    } catch (reason) {
      setError(formatAppError(reason))
    } finally {
      setBusy(false)
    }
  }

  const importFile = async (): Promise<void> => {
    setError('')
    try {
      const path = await open({
        multiple: false,
        filters: [
          { name: '推荐 JSON', extensions: ['json', 'txt'] },
        ],
      })
      if (!path || Array.isArray(path)) {
        return
      }
      setBusy(true)
      const result = await aiImportExternalFile(path)
      onImported(result)
    } catch (reason) {
      setError(formatAppError(reason))
    } finally {
      setBusy(false)
    }
  }

  return dialogPortal(
    <div className="dialog-backdrop" onClick={onCancel}>
      <div
        className="dialog-card ai-import-card"
        onClick={(event) => event.stopPropagation()}
      >
        <div className="picker-head">
          <div>
            <h2 className="dialog-title">导入外部推荐</h2>
            <p className="dialog-copy">
              把其他大模型生成的歌单导入 AI 推荐；只匹配本地曲库中已有的歌曲。
            </p>
          </div>
          <button type="button" className="icon-btn" aria-label="关闭" onClick={onCancel}>
            <Icon name="close" size={18} />
          </button>
        </div>

        <div className="ai-import-step">
          <div className="ai-import-step-head">
            <span className="ai-step-index">1</span>
            <strong>保存曲库文件</strong>
            {exportData ? <span className="chip">{exportData.count} 首</span> : null}
            <button
              type="button"
              className="btn btn-soft"
              disabled={!exportData || busy}
              onClick={() => void saveLibrary()}
            >
              保存曲库TXT
            </button>
          </div>
          <p>保存后，在外部模型聊天里用附件选择该文件。</p>
        </div>

        <div className="ai-import-step">
          <div className="ai-import-step-head">
            <span className="ai-step-index">2</span>
            <strong>复制提示词</strong>
            <button
              type="button"
              className="btn btn-ghost"
              disabled={!exportData || busy}
              onClick={() => setPromptExpanded((value) => !value)}
            >
              {promptExpanded ? '收起' : '查看'}
            </button>
            <button
              type="button"
              className="btn btn-soft"
              disabled={!exportData || busy}
              onClick={() => void copyPrompt()}
            >
              复制提示词
            </button>
          </div>
          <p>提示词会要求模型读取附件曲库，并且只输出可导入的 JSON。</p>
          {promptExpanded && exportData ? (
            <pre className="ai-prompt-preview">{exportData.prompt}</pre>
          ) : null}
        </div>

        <div className="ai-import-step">
          <div className="ai-import-step-head">
            <span className="ai-step-index">3</span>
            <strong>模型返回的 JSON</strong>
            <button
              type="button"
              className="btn btn-ghost"
              disabled={busy}
              onClick={() => void importFile()}
            >
              从文件导入
            </button>
          </div>
          <textarea
            className="input ai-json-input"
            value={jsonText}
            placeholder='粘贴 {"summary":"...","items":[{"id":12,"reason":"..."}]}'
            onChange={(event) => setJsonText(event.target.value)}
          />
        </div>

        {status ? <div className="ai-import-status">{status}</div> : null}
        {error ? <div className="ai-import-error">{error}</div> : null}

        <div className="dialog-actions">
          <button type="button" className="btn btn-ghost" onClick={onCancel}>
            取消
          </button>
          <button
            type="button"
            className="btn btn-primary"
            disabled={busy || jsonText.trim().length === 0}
            onClick={() => void importText()}
          >
            {busy ? '导入中…' : '导入推荐'}
          </button>
        </div>
      </div>
    </div>,
  )
}
