import { useEffect, useState } from 'react'
import {
  libraryFavorites,
  librarySetFavorite,
  playerPlayQueue,
} from '../api/ipc'
import type { SongDto } from '../api/types'
import { formatAppError } from '../lib/errors'
import { formatDuration } from '../lib/format'
import { runPlayerAction } from '../lib/playerActions'
import { usePlayerStore } from '../stores/playerStore'
import { useUiStore } from '../stores/uiStore'
import { EmptyState } from '../components/ui/EmptyState'
import { Icon } from '../components/ui/Icon'
import { PageHeader } from '../components/ui/PageHeader'

export function FavoritesPage() {
  const showToast = useUiStore((state) => state.showToast)
  const currentSongId = usePlayerStore((state) => state.snapshot.currentSong?.id)
  const isPlaying = usePlayerStore((state) => state.snapshot.isPlaying)
  const [songs, setSongs] = useState<SongDto[]>([])
  const [loading, setLoading] = useState(true)

  const load = async (): Promise<void> => {
    try {
      const value = await libraryFavorites('', 'added')
      setSongs(value)
    } catch (error) {
      showToast(formatAppError(error), 'error')
    } finally {
      setLoading(false)
    }
  }

  useEffect(() => {
    void load()
  }, [])

  const playAt = (index: number): void => {
    if (songs.length === 0) {
      return
    }
    const ids = songs.map((song) => song.id)
    void runPlayerAction(() =>
      playerPlayQueue(ids, index, '我的收藏', 'sequence', true),
    )
  }

  const playAll = (): void => {
    playAt(0)
  }

  const unfavorite = async (song: SongDto): Promise<void> => {
    try {
      await librarySetFavorite(song.id, false)
      await load()
      showToast('已取消收藏')
    } catch (error) {
      showToast(formatAppError(error), 'error')
    }
  }

  return (
    <div className="page">
      <PageHeader
        title="收藏"
        subtitle={`共 ${songs.length} 首喜欢的歌曲`}
        actions={
          <button
            type="button"
            className="btn btn-primary"
            disabled={songs.length === 0}
            onClick={playAll}
          >
            <Icon name="play" size={15} />
            播放全部
          </button>
        }
      />

      {loading ? (
        <section className="card history-loading">正在读取收藏…</section>
      ) : songs.length === 0 ? (
        <section className="card">
          <EmptyState
            icon="heart"
            title="还没有收藏"
            description="在曲库歌曲右侧点击心形按钮，把喜欢的歌收藏起来。"
          >
            <button
              type="button"
              className="btn btn-primary"
              onClick={() => {
                location.hash = '#/library'
              }}
            >
              <Icon name="note" size={15} />
              去曲库看看
            </button>
          </EmptyState>
        </section>
      ) : (
        <section className="card library-card">
          <div className="library-head">
            <span>#</span>
            <span>歌曲</span>
            <span>艺术家</span>
            <span>专辑</span>
            <span>时长</span>
            <span />
          </div>
          {songs.map((song, index) => {
            const current = currentSongId === song.id
            return (
              <div
                className={current ? 'library-row current' : 'library-row'}
                key={song.id}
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
                <span className="song-title">
                  {song.title}
                  {current ? (
                    <span className="player-status">
                      {isPlaying ? '播放中' : '已暂停'}
                    </span>
                  ) : null}
                </span>
                <span className="song-artist">{song.artist || '未知艺术家'}</span>
                <span className="song-album">{song.album || '—'}</span>
                <span className="song-duration">{formatDuration(song.durationMs)}</span>
                <button
                  type="button"
                  className="icon-btn favorite-btn active"
                  aria-label="取消收藏"
                  onClick={(event) => {
                    event.stopPropagation()
                    void unfavorite(song)
                  }}
                >
                  <Icon name="heart" size={16} />
                </button>
              </div>
            )
          })}
        </section>
      )}
    </div>
  )
}
