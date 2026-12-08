import { useEffect, useMemo, useRef, useState } from 'react'
import { useNavigate } from 'react-router-dom'
import { open } from '@tauri-apps/plugin-dialog'
import {
  lyricsGet,
  lyricsImport,
  lyricsImportBatch,
  lyricsSetOffset,
  playerNext,
  playerPrevious,
  playerSeek,
  playerSetMode,
  playerSetVolume,
  playerToggle,
} from '../api/ipc'
import type { LyricsDto, PlayMode } from '../api/types'
import { formatAppError } from '../lib/errors'
import { formatClock } from '../lib/format'
import { runPlayerAction } from '../lib/playerActions'
import { usePlayerStore } from '../stores/playerStore'
import { useUiStore } from '../stores/uiStore'
import { SoundWave } from '../components/player/SoundWave'
import { Icon } from '../components/ui/Icon'

const MODE_LABEL: Record<PlayMode, string> = {
  sequence: '顺序播放',
  shuffle: '随机播放',
  single: '单曲循环',
}

function nextMode(mode: PlayMode): PlayMode {
  if (mode === 'sequence') {
    return 'shuffle'
  }
  if (mode === 'shuffle') {
    return 'single'
  }
  return 'sequence'
}

function activeLyricIndex(lyrics: LyricsDto | null, positionMs: number): number {
  if (!lyrics || lyrics.lines.length === 0) {
    return -1
  }
  let low = 0
  let high = lyrics.lines.length - 1
  let answer = -1
  while (low <= high) {
    const middle = Math.floor((low + high) / 2)
    if (lyrics.lines[middle].timeMs <= positionMs) {
      answer = middle
      low = middle + 1
    } else {
      high = middle - 1
    }
  }
  return answer
}

export function PlayerPage() {
  const navigate = useNavigate()
  const snapshot = usePlayerStore((state) => state.snapshot)
  const setQueueOpen = useUiStore((state) => state.setQueueOpen)
  const showToast = useUiStore((state) => state.showToast)
  const [seekDraft, setSeekDraft] = useState<number | null>(null)
  const [lyrics, setLyrics] = useState<LyricsDto | null>(null)
  const [lyricsLoading, setLyricsLoading] = useState(false)
  const activeLineRef = useRef<HTMLDivElement | null>(null)
  const current = snapshot.currentSong
  const hasSong = current !== null
  const duration = snapshot.durationMs
  const position = seekDraft ?? snapshot.positionMs
  const modeIcon =
    snapshot.mode === 'shuffle'
      ? 'shuffle'
      : snapshot.mode === 'single'
        ? 'loop'
        : 'seq'
  const lyricsIndex = useMemo(
    () => activeLyricIndex(lyrics, position),
    [lyrics, position],
  )
  const hasLyrics = lyrics !== null && lyrics.lines.length > 0

  useEffect(() => {
    setSeekDraft(null)
  }, [current?.id])

  useEffect(() => {
    if (!current) {
      setLyrics(null)
      setLyricsLoading(false)
      return
    }
    let alive = true
    setLyrics(null)
    setLyricsLoading(true)
    void lyricsGet(current.id)
      .then((value) => {
        if (alive) {
          setLyrics(value)
          setLyricsLoading(false)
        }
      })
      .catch(() => {
        if (alive) {
          setLyrics(null)
          setLyricsLoading(false)
        }
      })
    return () => {
      alive = false
    }
  }, [current?.id])

  useEffect(() => {
    activeLineRef.current?.scrollIntoView({
      block: 'center',
      behavior: 'smooth',
    })
  }, [lyricsIndex])

  const commitSeek = (): void => {
    if (seekDraft === null) {
      return
    }
    const value = seekDraft
    setSeekDraft(null)
    void runPlayerAction(() => playerSeek(value))
  }

  const importLyrics = async (): Promise<void> => {
    if (!current) {
      return
    }
    try {
      const path = await open({
        multiple: false,
        filters: [{ name: 'LRC 歌词', extensions: ['lrc'] }],
        title: '选择歌词文件',
      })
      if (!path || Array.isArray(path)) {
        return
      }
      const next = await lyricsImport(current.id, path)
      setLyrics(next)
      showToast('歌词已导入')
    } catch (reason) {
      showToast(formatAppError(reason), 'error')
    }
  }

  const shiftLyrics = async (deltaMs: number): Promise<void> => {
    if (!current || !lyrics) {
      return
    }
    try {
      const next = await lyricsSetOffset(current.id, lyrics.offsetMs + deltaMs)
      setLyrics(next)
    } catch (reason) {
      showToast(formatAppError(reason), 'error')
    }
  }

  const importLyricsBatch = async (): Promise<void> => {
    try {
      const selected = await open({
        multiple: true,
        filters: [{ name: 'LRC 歌词', extensions: ['lrc'] }],
        title: '批量导入歌词（按文件名匹配）',
      })
      if (!selected) {
        return
      }
      const paths = Array.isArray(selected) ? selected : [selected]
      const summary = await lyricsImportBatch(paths)
      showToast(
        summary.total === 0
          ? '没有可导入的 .lrc 文件'
          : `歌词导入：匹配 ${summary.matched} / 共 ${summary.total}`,
      )
      if (current) {
        const refreshed = await lyricsGet(current.id)
        setLyrics(refreshed)
      }
    } catch (reason) {
      showToast(formatAppError(reason), 'error')
    }
  }

  return (
    <div className="page player-page">
      <div className="player-topbar">
        <button
          type="button"
          className="icon-btn"
          aria-label="返回"
          onClick={() => navigate(-1)}
        >
          <Icon name="chevron_left" size={20} />
        </button>
        <span className="chip">
          <Icon name="note" size={12} />
          本地播放
        </span>
      </div>

      <div className="player-stage">
        <div className={snapshot.isPlaying ? 'vinyl-large spinning' : 'vinyl-large'}>
          <Icon name="note" size={42} />
        </div>

        <div className="player-info">
          <div className="player-kicker">
            <Icon name="ai" size={15} />
            AI 本地音乐播放器
          </div>
          <h1>{hasSong ? current.title : '未在播放'}</h1>
          <div className="player-info-sub">
            {hasSong
              ? `${current.artist || '未知艺术家'}${
                  current.album ? ` · ${current.album}` : ''
                }`
              : '从曲库选择一首歌开始'}
          </div>

          <div className="player-large-progress">
            <input
              className="range seek-range"
              type="range"
              min="0"
              max={Math.max(duration, 1)}
              step="1"
              value={position}
              disabled={!hasSong}
              aria-label="播放进度"
              onChange={(event) => setSeekDraft(Number(event.target.value))}
              onPointerUp={commitSeek}
              onKeyUp={commitSeek}
            />
            <div className="player-progress">
              <span>{formatClock(position)}</span>
              <span style={{ flex: 1 }} />
              <span>{formatClock(duration)}</span>
            </div>
          </div>

          <div className="player-large-controls">
            <button
              type="button"
              className="icon-btn"
              aria-label="上一首"
              disabled={!hasSong}
              onClick={() => void runPlayerAction(playerPrevious)}
            >
              <Icon name="prev" size={20} />
            </button>
            <button
              type="button"
              className="play-fab"
              aria-label={snapshot.isPlaying ? '暂停' : '播放'}
              disabled={!hasSong}
              onClick={() => void runPlayerAction(playerToggle)}
            >
              <Icon name={snapshot.isPlaying ? 'pause' : 'play'} size={24} />
            </button>
            <button
              type="button"
              className="icon-btn"
              aria-label="下一首"
              disabled={!hasSong}
              onClick={() => void runPlayerAction(playerNext)}
            >
              <Icon name="next" size={20} />
            </button>
            <button
              type="button"
              className="icon-btn"
              aria-label="打开播放队列"
              onClick={() => setQueueOpen(true)}
            >
              <Icon name="queue" size={20} />
            </button>
          </div>

          <div className="player-large-tools">
            <button
              type="button"
              className="chip mode-chip"
              disabled={!hasSong}
              onClick={() =>
                void runPlayerAction(() => playerSetMode(nextMode(snapshot.mode)))
              }
            >
              <Icon name={modeIcon} size={12} />
              {MODE_LABEL[snapshot.mode]}
            </button>
            <div className="player-volume">
              <Icon name="volume" size={13} />
              <input
                className="range"
                type="range"
                min="0"
                max="1"
                step="0.01"
                value={snapshot.volume}
                disabled={!hasSong}
                aria-label="音量"
                onChange={(event) =>
                  void runPlayerAction(() =>
                    playerSetVolume(Number(event.target.value)),
                  )
                }
              />
            </div>
            <span>·</span>
            <span>{snapshot.source || '未开始播放'}</span>
          </div>

          {snapshot.audioError ? (
            <div className="player-error">{snapshot.audioError}</div>
          ) : null}

          <section className="player-lyrics">
            <div className="player-lyrics-head">
              <strong>歌词</strong>
              {lyrics && lyrics.lines.length > 0 ? (
                <span className="lyrics-offset">
                  偏移 {lyrics.offsetMs >= 0 ? '+' : ''}
                  {(lyrics.offsetMs / 1000).toFixed(1)}s
                </span>
              ) : null}
              <button
                type="button"
                className="btn btn-ghost"
                disabled={!hasSong}
                onClick={() => void importLyrics()}
              >
                导入 LRC
              </button>
              <button
                type="button"
                className="btn btn-ghost"
                onClick={() => void importLyricsBatch()}
              >
                批量导入
              </button>
              {lyrics && lyrics.lines.length > 0 ? (
                <>
                  <button
                    type="button"
                    className="btn btn-ghost"
                    onClick={() => void shiftLyrics(-500)}
                  >
                    -0.5s
                  </button>
                  <button
                    type="button"
                    className="btn btn-ghost"
                    onClick={() => void shiftLyrics(500)}
                  >
                    +0.5s
                  </button>
                </>
              ) : null}
            </div>
            <SoundWave
              seed={current?.id ?? -1}
              playing={snapshot.isPlaying}
              height={hasLyrics ? 180 : 220}
            />
            {lyricsLoading ? (
              <div className="lyrics-empty">正在读取歌词…</div>
            ) : lyrics && lyrics.lines.length > 0 ? (
              <div className="lyrics-scroll">
                {lyrics.lines.map((line, index) => (
                  <div
                    key={`${line.timeMs}-${index}`}
                    ref={index === lyricsIndex ? activeLineRef : undefined}
                    className={
                      index === lyricsIndex ? 'lyric-line active' : 'lyric-line'
                    }
                    onClick={() =>
                      void runPlayerAction(() => playerSeek(line.timeMs))
                    }
                  >
                    {line.text.length > 0 ? line.text : '♪'}
                  </div>
                ))}
              </div>
            ) : (
              <div className="lyrics-empty">
                {hasSong
                  ? '暂无歌词，可导入同名 .lrc 文件，或点击右上角「导入 LRC」。'
                  : '播放歌曲后显示歌词。'}
              </div>
            )}
          </section>
        </div>
      </div>
    </div>
  )
}
