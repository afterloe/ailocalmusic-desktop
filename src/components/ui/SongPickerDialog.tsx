import { useMemo, useState } from 'react'
import type { SongDto } from '../../api/types'
import { formatDuration } from '../../lib/format'
import { dialogPortal } from './DialogPortal'
import { Icon } from './Icon'

interface SongPickerDialogProps {
  title?: string
  songs: SongDto[]
  existingIds: Set<number>
  onCancel: () => void
  onConfirm: (songIds: number[]) => void
}

export function SongPickerDialog({
  title = '从曲库添加歌曲',
  songs,
  existingIds,
  onCancel,
  onConfirm,
}: SongPickerDialogProps) {
  const [query, setQuery] = useState('')
  const [selected, setSelected] = useState<Set<number>>(new Set())

  const filtered = useMemo(() => {
    const keyword = query.trim().toLowerCase()
    if (!keyword) {
      return songs
    }
    return songs.filter(
      (song) =>
        song.title.toLowerCase().includes(keyword) ||
        song.artist.toLowerCase().includes(keyword) ||
        song.album.toLowerCase().includes(keyword),
    )
  }, [songs, query])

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

  return dialogPortal(
    <div className="dialog-backdrop" onClick={onCancel}>
      <div
        className="dialog-card picker-card"
        onClick={(event) => event.stopPropagation()}
      >
        <div className="picker-head">
          <div>
            <h2 className="dialog-title">{title}</h2>
            <p className="dialog-copy">已选 {selected.size} 首</p>
          </div>
          <button type="button" className="icon-btn" aria-label="关闭" onClick={onCancel}>
            <Icon name="close" size={18} />
          </button>
        </div>
        <label className="search-field picker-search">
          <Icon name="search" size={16} />
          <input
            value={query}
            placeholder="搜索歌曲 / 艺术家 / 专辑"
            onChange={(event) => setQuery(event.target.value)}
            autoFocus
          />
        </label>
        <div className="picker-list">
          {filtered.length === 0 ? (
            <div className="picker-empty">没有匹配的歌曲</div>
          ) : (
            filtered.map((song) => {
              const exists = existingIds.has(song.id)
              const checked = selected.has(song.id)
              return (
                <button
                  key={song.id}
                  type="button"
                  className={checked ? 'picker-row checked' : 'picker-row'}
                  disabled={exists}
                  onClick={() => toggle(song.id)}
                >
                  <span className={checked ? 'picker-check checked' : 'picker-check'}>
                    {checked ? '✓' : ''}
                  </span>
                  <span className="picker-copy">
                    <span className="picker-title">{song.title}</span>
                    <span className="picker-sub">
                      {song.artist || '未知艺术家'} · {formatDuration(song.durationMs)}
                    </span>
                  </span>
                  {exists ? <span className="chip">已在歌单</span> : null}
                </button>
              )
            })
          )}
        </div>
        <div className="dialog-actions">
          <button type="button" className="btn btn-ghost" onClick={onCancel}>
            取消
          </button>
          <button
            type="button"
            className="btn btn-primary"
            disabled={selected.size === 0}
            onClick={() => onConfirm([...selected])}
          >
            添加 {selected.size} 首
          </button>
        </div>
      </div>
    </div>,
  )
}
