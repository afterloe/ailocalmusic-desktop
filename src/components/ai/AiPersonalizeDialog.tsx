import { useState } from 'react'
import type { KeyboardEvent } from 'react'
import type { PlaylistDto } from '../../api/types'
import { dialogPortal } from '../ui/DialogPortal'

interface AiPersonalizeDialogProps {
  count: number
  theme: string
  playlists: PlaylistDto[]
  selectedIds: number[]
  onCancel: () => void
  onConfirm: (count: number, theme: string, excludePlaylistIds: number[]) => void
}

export function AiPersonalizeDialog({
  count,
  theme,
  playlists,
  selectedIds,
  onCancel,
  onConfirm,
}: AiPersonalizeDialogProps) {
  const [countText, setCountText] = useState(String(count))
  const [themeText, setThemeText] = useState(theme)
  const [selected, setSelected] = useState<Set<number>>(new Set(selectedIds))

  const normalizedCount = Math.min(
    100,
    Math.max(1, Number.parseInt(countText, 10) || 0),
  )

  const toggle = (id: number): void => {
    setSelected((current) => {
      const next = new Set(current)
      if (next.has(id)) {
        next.delete(id)
      } else {
        next.add(id)
      }
      return next
    })
  }

  const confirm = (): void => {
    onConfirm(normalizedCount, themeText.trim(), [...selected])
  }

  const handleEnter = (event: KeyboardEvent<HTMLInputElement>): void => {
    if (event.key === 'Enter') {
      event.preventDefault()
      confirm()
    }
  }

  return dialogPortal(
    <div className="dialog-backdrop" onClick={onCancel}>
      <div
        className="dialog-card ai-personalize-card"
        onClick={(event) => event.stopPropagation()}
      >
        <h2 className="dialog-title">个性化推荐</h2>

        <label className="ai-field">
          <span>推荐数量</span>
          <input
            className="input"
            type="number"
            min={1}
            max={100}
            value={countText}
            onChange={(event) => setCountText(event.target.value)}
            onKeyDown={handleEnter}
          />
        </label>

        <label className="ai-field">
          <span>推荐主题</span>
          <input
            className="input"
            value={themeText}
            placeholder="留空为综合推荐，如：适合跑步的歌"
            onChange={(event) => setThemeText(event.target.value)}
            onKeyDown={handleEnter}
          />
        </label>

        <div className="ai-field">
          <span>排除以下歌单中的歌曲</span>
          {playlists.length === 0 ? (
            <div className="ai-field-empty">还没有歌单</div>
          ) : (
            <div className="ai-exclude-list">
              {playlists.map((playlist) => (
                <label key={playlist.id} className="ai-exclude-row">
                  <input
                    type="checkbox"
                    checked={selected.has(playlist.id)}
                    onChange={() => toggle(playlist.id)}
                  />
                  <span>{playlist.name}</span>
                  <small>{playlist.songCount} 首</small>
                </label>
              ))}
            </div>
          )}
        </div>

        <div className="dialog-actions">
          <button type="button" className="btn btn-ghost" onClick={onCancel}>
            取消
          </button>
          <button type="button" className="btn btn-primary" onClick={confirm}>
            确定
          </button>
        </div>
      </div>
    </div>,
  )
}
