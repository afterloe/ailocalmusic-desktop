import { useEffect } from 'react'
import { open } from '@tauri-apps/plugin-dialog'
import {
  isTauri,
  librarySetFavorite,
  playerPlayLibrarySong,
} from '../api/ipc'
import type { SongDto, SongSort } from '../api/types'
import { formatDuration } from '../lib/format'
import { formatAppError } from '../lib/errors'
import { runPlayerAction } from '../lib/playerActions'
import { useLibraryStore } from '../stores/libraryStore'
import { usePlayerStore } from '../stores/playerStore'
import { useUiStore } from '../stores/uiStore'
import { EmptyState } from '../components/ui/EmptyState'
import { Icon } from '../components/ui/Icon'
import { PageHeader } from '../components/ui/PageHeader'

const SORT_OPTIONS: { value: SongSort; label: string }[] = [
  { value: 'added', label: '最近添加' },
  { value: 'title', label: '歌曲名' },
  { value: 'artist', label: '艺术家' },
  { value: 'plays', label: '播放最多' },
  { value: 'duration', label: '时长' },
]

export function LibraryPage() {
  const stats = useLibraryStore((state) => state.stats)
  const songs = useLibraryStore((state) => state.songs)
  const folders = useLibraryStore((state) => state.folders)
  const query = useLibraryStore((state) => state.query)
  const sort = useLibraryStore((state) => state.sort)
  const scanning = useLibraryStore((state) => state.scanning)
  const scanProgress = useLibraryStore((state) => state.scanProgress)
  const setQuery = useLibraryStore((state) => state.setQuery)
  const setSort = useLibraryStore((state) => state.setSort)
  const loadSongs = useLibraryStore((state) => state.loadSongs)
  const addFolder = useLibraryStore((state) => state.addFolder)
  const scan = useLibraryStore((state) => state.scan)
  const currentSongId = usePlayerStore((state) => state.snapshot.currentSong?.id)
  const isPlaying = usePlayerStore((state) => state.snapshot.isPlaying)
  const showToast = useUiStore((state) => state.showToast)

  useEffect(() => {
    const timer = window.setTimeout(() => {
      void loadSongs()
    }, 150)
    return () => window.clearTimeout(timer)
  }, [query, sort, loadSongs])

  const pickFolders = async (): Promise<void> => {
    if (!isTauri) {
      showToast('文件夹扫描只在桌面版可用。')
      return
    }
    let selected: string | string[] | null = null
    try {
      selected = await open({
        directory: true,
        multiple: true,
        title: '选择音乐文件夹',
      })
    } catch (error) {
      showToast(formatAppError(error), 'error')
      return
    }
    if (!selected) {
      return
    }
    const paths = Array.isArray(selected) ? selected : [selected]
    try {
      for (const path of paths) {
        await addFolder(path)
      }
      const summary = await scan()
      showToast(
        `扫描完成：新增 ${summary.imported} 首，跳过 ${summary.skipped} 首`,
      )
    } catch (error) {
      showToast(formatAppError(error), 'error')
    }
  }

  const scanNow = async (): Promise<void> => {
    if (folders.length === 0) {
      await pickFolders()
      return
    }
    try {
      const summary = await scan()
      showToast(
        `扫描完成：新增 ${summary.imported} 首，跳过 ${summary.skipped} 首`,
      )
    } catch (error) {
      showToast(formatAppError(error), 'error')
    }
  }

  const playSong = (song: SongDto): void => {
    const visibleIds = songs.map((item) => item.id)
    void runPlayerAction(() =>
      playerPlayLibrarySong(song.id, visibleIds, '本地歌曲'),
    )
  }

  const toggleFavorite = async (song: SongDto): Promise<void> => {
    try {
      await librarySetFavorite(song.id, !song.favorite)
      await loadSongs()
    } catch (error) {
      showToast(formatAppError(error), 'error')
    }
  }

  const progressPercent = scanProgress
    ? Math.min(
        100,
        Math.round(
          (scanProgress.current / Math.max(scanProgress.total, 1)) * 100,
        ),
      )
    : 0

  return (
    <div className="page">
      <PageHeader
        title="曲库"
        subtitle={`共 ${stats.songCount} 首本地歌曲${
          folders.length > 0 ? ` · ${folders.length} 个文件夹` : ''
        }`}
        actions={
          <>
            <button
              type="button"
              className="btn btn-ghost"
              onClick={() => void pickFolders()}
              disabled={scanning}
            >
              <Icon name="folder" size={15} />
              添加文件夹
            </button>
            <button
              type="button"
              className="btn btn-primary"
              onClick={() => void scanNow()}
              disabled={scanning}
            >
              <Icon name="search" size={15} />
              {scanning ? '扫描中…' : '扫描曲库'}
            </button>
          </>
        }
      />

      <div className="toolbar">
        <label className="search-field">
          <Icon name="search" size={17} />
          <input
            value={query}
            onChange={(event) => setQuery(event.target.value)}
            placeholder="搜索歌曲 / 艺术家 / 专辑"
            aria-label="搜索歌曲"
          />
        </label>
        <select
          className="sort-select"
          value={sort}
          onChange={(event) => setSort(event.target.value as SongSort)}
          aria-label="排序方式"
        >
          {SORT_OPTIONS.map((option) => (
            <option key={option.value} value={option.value}>
              {option.label}
            </option>
          ))}
        </select>
      </div>

      {scanning ? (
        <div className="scan-banner">
          <div className="scan-banner-copy">
            <strong>正在扫描本地音乐…</strong>
            <span>
              {scanProgress
                ? `${scanProgress.current}/${scanProgress.total} · ${
                    scanProgress.file || '准备中'
                  }`
                : '正在准备'}
            </span>
          </div>
          <div className="scan-track">
            <div className="scan-fill" style={{ width: `${progressPercent}%` }} />
          </div>
        </div>
      ) : null}

      <section className="card library-card">
        {songs.length > 0 ? (
          <>
            <div className="library-head">
              <span>#</span>
              <span>歌曲</span>
              <span>艺术家</span>
              <span>专辑</span>
              <span>时长</span>
              <span />
            </div>
            {songs.map((song, index) => {
              const isCurrent = currentSongId === song.id
              return (
                <div
                  className={isCurrent ? 'library-row current' : 'library-row'}
                  key={song.id}
                  onClick={() => playSong(song)}
                  onKeyDown={(event) => {
                    if (event.key === 'Enter') {
                      playSong(song)
                    }
                  }}
                  role="button"
                  tabIndex={0}
                >
                  <span className="library-index">
                    {isCurrent ? (
                      <Icon name="equalizer" size={14} />
                    ) : (
                      String(index + 1).padStart(2, '0')
                    )}
                  </span>
                  <span className="song-title">
                    {song.title}
                    {isCurrent ? (
                      <span className="player-status">
                        {isPlaying ? '播放中' : '已暂停'}
                      </span>
                    ) : null}
                  </span>
                  <span className="song-artist">{song.artist || '未知艺术家'}</span>
                  <span className="song-album">{song.album || '—'}</span>
                  <span className="song-duration">
                    {formatDuration(song.durationMs)}
                  </span>
                  <button
                    type="button"
                    className={
                      song.favorite
                        ? 'icon-btn favorite-btn active'
                        : 'icon-btn favorite-btn'
                    }
                    aria-label={song.favorite ? '取消收藏' : '收藏'}
                    onClick={(event) => {
                      event.stopPropagation()
                      void toggleFavorite(song)
                    }}
                  >
                    <Icon name="heart" size={16} />
                  </button>
                </div>
              )
            })}
          </>
        ) : (
          <EmptyState
            icon="note"
            title={query.length > 0 ? '没有找到匹配的歌曲' : '还没有本地歌曲'}
            description={
              query.length > 0
                ? '换一个关键词试试，或者清空搜索查看整个曲库。'
                : '选择你的音乐文件夹，曲库会扫描本机的 MP3、FLAC、M4A、OGG、WAV 等音频文件。'
            }
          >
            {query.length === 0 ? (
              <button
                type="button"
                className="btn btn-primary"
                onClick={() => void pickFolders()}
                disabled={scanning}
              >
                <Icon name="folder" size={15} />
                添加音乐文件夹
              </button>
            ) : null}
          </EmptyState>
        )}
      </section>
    </div>
  )
}
