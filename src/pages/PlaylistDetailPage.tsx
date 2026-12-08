import { useEffect, useState } from 'react'
import { useNavigate, useParams } from 'react-router-dom'
import { save } from '@tauri-apps/plugin-dialog'
import {
  libraryList,
  playerPlayQueue,
  playlistAddSongs,
  playlistDelete,
  playlistDetail,
  playlistExportTxt,
  playlistMoveSong,
  playlistRemoveSongs,
  playlistRename,
} from '../api/ipc'
import type { MoveDirection, PlaylistDetailDto, SongDto } from '../api/types'
import { formatAppError } from '../lib/errors'
import { formatDuration } from '../lib/format'
import { runPlayerAction } from '../lib/playerActions'
import { usePlayerStore } from '../stores/playerStore'
import { useUiStore } from '../stores/uiStore'
import { ConfirmDialog } from '../components/ui/ConfirmDialog'
import { EmptyState } from '../components/ui/EmptyState'
import { Icon } from '../components/ui/Icon'
import { PageHeader } from '../components/ui/PageHeader'
import { PromptDialog } from '../components/ui/PromptDialog'
import { SongPickerDialog } from '../components/ui/SongPickerDialog'

function sanitizeFileName(name: string): string {
  return name.replace(/[\\/:*?"<>|]/g, '_')
}

export function PlaylistDetailPage() {
  const navigate = useNavigate()
  const { playlistId } = useParams()
  const id = Number(playlistId)
  const showToast = useUiStore((state) => state.showToast)
  const currentSongId = usePlayerStore((state) => state.snapshot.currentSong?.id)
  const isPlaying = usePlayerStore((state) => state.snapshot.isPlaying)
  const [detail, setDetail] = useState<PlaylistDetailDto | null>(null)
  const [loading, setLoading] = useState(true)
  const [pickerOpen, setPickerOpen] = useState(false)
  const [pickerSongs, setPickerSongs] = useState<SongDto[]>([])
  const [showRename, setShowRename] = useState(false)
  const [showDelete, setShowDelete] = useState(false)

  const loadDetail = async (): Promise<void> => {
    if (!Number.isFinite(id)) {
      setLoading(false)
      return
    }
    try {
      const value = await playlistDetail(id)
      setDetail(value)
    } catch (error) {
      showToast(formatAppError(error), 'error')
    } finally {
      setLoading(false)
    }
  }

  useEffect(() => {
    void loadDetail()
  }, [id])

  const playAll = (): void => {
    if (!detail || detail.songs.length === 0) {
      return
    }
    const ids = detail.songs.map((song) => song.id)
    void runPlayerAction(() =>
      playerPlayQueue(ids, 0, `歌单：${detail.playlist.name}`, 'shuffle', true),
    )
  }

  const playAt = (index: number): void => {
    if (!detail) {
      return
    }
    const ids = detail.songs.map((song) => song.id)
    void runPlayerAction(() =>
      playerPlayQueue(ids, index, `歌单：${detail.playlist.name}`, 'shuffle', true),
    )
  }

  const openPicker = async (): Promise<void> => {
    try {
      const songs = await libraryList('', 'title')
      setPickerSongs(songs)
      setPickerOpen(true)
    } catch (error) {
      showToast(formatAppError(error), 'error')
    }
  }

  const addSongs = async (songIds: number[]): Promise<void> => {
    if (!detail) {
      return
    }
    try {
      const added = await playlistAddSongs(detail.playlist.id, songIds)
      setPickerOpen(false)
      await loadDetail()
      showToast(`已添加 ${added} 首歌曲`)
    } catch (error) {
      showToast(formatAppError(error), 'error')
    }
  }

  const removeSong = async (song: SongDto): Promise<void> => {
    if (!detail) {
      return
    }
    try {
      await playlistRemoveSongs(detail.playlist.id, [song.id])
      await loadDetail()
      showToast('已从歌单移除')
    } catch (error) {
      showToast(formatAppError(error), 'error')
    }
  }

  const moveSong = async (
    song: SongDto,
    direction: MoveDirection,
  ): Promise<void> => {
    if (!detail) {
      return
    }
    try {
      await playlistMoveSong(detail.playlist.id, song.id, direction)
      await loadDetail()
    } catch (error) {
      showToast(formatAppError(error), 'error')
    }
  }

  const doRename = async (value: string): Promise<void> => {
    if (!detail) {
      return
    }
    try {
      await playlistRename(detail.playlist.id, value)
      setShowRename(false)
      await loadDetail()
      showToast('已重命名')
    } catch (error) {
      showToast(formatAppError(error), 'error')
    }
  }

  const doDelete = async (): Promise<void> => {
    if (!detail) {
      return
    }
    try {
      await playlistDelete(detail.playlist.id)
      showToast('歌单已删除')
      navigate('/playlists')
    } catch (error) {
      showToast(formatAppError(error), 'error')
    }
  }

  const exportTxt = async (): Promise<void> => {
    if (!detail || detail.songs.length === 0) {
      showToast('歌单为空，无法导出', 'error')
      return
    }
    try {
      const path = await save({
        defaultPath: `${sanitizeFileName(detail.playlist.name)}.txt`,
        filters: [{ name: '歌单文本', extensions: ['txt'] }],
      })
      if (!path) {
        return
      }
      await playlistExportTxt(detail.playlist.id, path)
      showToast('已导出 TXT')
    } catch (error) {
      showToast(formatAppError(error), 'error')
    }
  }

  if (loading) {
    return (
      <div className="page">
        <PageHeader title="歌单详情" subtitle="正在加载…" />
      </div>
    )
  }

  if (!detail) {
    return (
      <div className="page">
        <PageHeader
          title="歌单详情"
          actions={
            <button
              type="button"
              className="btn btn-ghost"
              onClick={() => navigate('/playlists')}
            >
              <Icon name="chevron_left" size={14} />
              返回歌单
            </button>
          }
        />
        <section className="card">
          <EmptyState
            icon="list"
            title="歌单不存在"
            description="它可能已被删除，或链接已经失效。"
          >
            <button
              type="button"
              className="btn btn-primary"
              onClick={() => navigate('/playlists')}
            >
              返回歌单列表
            </button>
          </EmptyState>
        </section>
      </div>
    )
  }

  const existingIds = new Set(detail.songs.map((song) => song.id))

  return (
    <div className="page">
      <PageHeader
        title="歌单详情"
        actions={
          <button
            type="button"
            className="btn btn-ghost"
            onClick={() => navigate('/playlists')}
          >
            <Icon name="chevron_left" size={14} />
            返回歌单
          </button>
        }
      />

      <section className="playlist-hero">
        <div className="playlist-hero-cover">
          <Icon name="list" size={34} />
        </div>
        <div className="playlist-hero-copy">
          <h2>{detail.playlist.name}</h2>
          <p>共 {detail.songs.length} 首歌曲</p>
        </div>
        <div className="playlist-hero-actions">
          <button
            type="button"
            className="btn btn-primary"
            disabled={detail.songs.length === 0}
            onClick={playAll}
          >
            <Icon name="play" size={15} />
            播放全部
          </button>
          <button type="button" className="btn btn-ghost" onClick={() => void openPicker()}>
            <Icon name="plus" size={15} />
            添加歌曲
          </button>
          <button
            type="button"
            className="btn btn-ghost"
            onClick={() => void exportTxt()}
            disabled={detail.songs.length === 0}
          >
            <Icon name="import" size={15} />
            导出 TXT
          </button>
          <button type="button" className="btn btn-ghost" onClick={() => setShowRename(true)}>
            重命名
          </button>
          <button
            type="button"
            className="btn btn-danger-ghost"
            onClick={() => setShowDelete(true)}
          >
            删除
          </button>
        </div>
      </section>

      <section className="card playlist-songs-card">
        {detail.songs.length === 0 ? (
          <EmptyState
            icon="list"
            title="歌单还是空的"
            description="从曲库添加歌曲，或使用上方「添加歌曲」。"
          >
            <button type="button" className="btn btn-primary" onClick={() => void openPicker()}>
              <Icon name="plus" size={15} />
              从曲库添加
            </button>
          </EmptyState>
        ) : (
          detail.songs.map((song, index) => {
            const current = currentSongId === song.id
            return (
              <div
                key={song.id}
                className={current ? 'playlist-song-row current' : 'playlist-song-row'}
                onClick={() => playAt(index)}
                role="button"
                tabIndex={0}
                onKeyDown={(event) => {
                  if (event.key === 'Enter') {
                    playAt(index)
                  }
                }}
              >
                <span className="library-index">
                  {current ? (
                    <Icon name="equalizer" size={14} />
                  ) : (
                    String(index + 1).padStart(2, '0')
                  )}
                </span>
                <span className="playlist-song-copy">
                  <span className="song-title">
                    {song.title}
                    {current ? (
                      <span className="player-status">
                        {isPlaying ? '播放中' : '已暂停'}
                      </span>
                    ) : null}
                  </span>
                  <span className="song-artist">
                    {song.artist || '未知艺术家'}
                  </span>
                </span>
                <span className="song-duration">{formatDuration(song.durationMs)}</span>
                <span className="playlist-row-actions">
                  <button
                    type="button"
                    className="icon-btn"
                    aria-label="上移"
                    disabled={index === 0}
                    onClick={(event) => {
                      event.stopPropagation()
                      void moveSong(song, 'up')
                    }}
                  >
                    ↑
                  </button>
                  <button
                    type="button"
                    className="icon-btn"
                    aria-label="下移"
                    disabled={index === detail.songs.length - 1}
                    onClick={(event) => {
                      event.stopPropagation()
                      void moveSong(song, 'down')
                    }}
                  >
                    ↓
                  </button>
                  <button
                    type="button"
                    className="icon-btn danger"
                    aria-label="从歌单移除"
                    onClick={(event) => {
                      event.stopPropagation()
                      void removeSong(song)
                    }}
                  >
                    <Icon name="trash" size={14} />
                  </button>
                </span>
              </div>
            )
          })
        )}
      </section>

      {pickerOpen ? (
        <SongPickerDialog
          songs={pickerSongs}
          existingIds={existingIds}
          onCancel={() => setPickerOpen(false)}
          onConfirm={(ids) => void addSongs(ids)}
        />
      ) : null}
      {showRename ? (
        <PromptDialog
          title="重命名歌单"
          initialValue={detail.playlist.name}
          confirmLabel="保存"
          onCancel={() => setShowRename(false)}
          onConfirm={(value) => void doRename(value)}
        />
      ) : null}
      {showDelete ? (
        <ConfirmDialog
          title="删除歌单"
          message={`确定删除《${detail.playlist.name}》吗？歌单内的歌曲不会被删除。`}
          confirmLabel="删除"
          danger
          onCancel={() => setShowDelete(false)}
          onConfirm={() => void doDelete()}
        />
      ) : null}
    </div>
  )
}
