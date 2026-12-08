import { useEffect, useRef } from 'react'
import { useNavigate } from 'react-router-dom'
import {
  playerNext,
  playerPrevious,
  playerSetMode,
  playerSetVolume,
  playerToggle,
} from '../../api/ipc'
import type { PlayMode } from '../../api/types'
import { formatClock } from '../../lib/format'
import { runPlayerAction } from '../../lib/playerActions'
import { usePlayerStore } from '../../stores/playerStore'
import { useUiStore } from '../../stores/uiStore'
import { Icon } from '../ui/Icon'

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

export function BottomPlayer() {
  const navigate = useNavigate()
  const snapshot = usePlayerStore((state) => state.snapshot)
  const setQueueOpen = useUiStore((state) => state.setQueueOpen)
  const showToast = useUiStore((state) => state.showToast)
  const lastError = useRef<string | null>(null)
  const current = snapshot.currentSong
  const hasSong = current !== null
  const progress =
    snapshot.durationMs > 0
      ? Math.min(100, (snapshot.positionMs / snapshot.durationMs) * 100)
      : 0
  const modeIcon =
    snapshot.mode === 'shuffle'
      ? 'shuffle'
      : snapshot.mode === 'single'
        ? 'loop'
        : 'seq'

  useEffect(() => {
    if (snapshot.audioError && snapshot.audioError !== lastError.current) {
      lastError.current = snapshot.audioError
      showToast(snapshot.audioError, 'error')
    }
    if (!snapshot.audioError) {
      lastError.current = null
    }
  }, [snapshot.audioError, showToast])

  return (
    <section className="bottom-player" aria-label="正在播放">
      <button
        type="button"
        className="player-now"
        aria-label="打开播放页"
        onClick={() => navigate('/player')}
      >
        <div className="player-cover">
          <img src="/disc_cover.png" alt="" />
          {hasSong ? null : <Icon name="note" size={18} />}
        </div>

        <div className="player-meta">
          <div className="player-title">
            {hasSong ? current.title : '未在播放'}
            {hasSong ? (
              <span className="player-status">
                {snapshot.isPlaying ? '播放中' : '已暂停'}
              </span>
            ) : null}
          </div>
          <div className="player-sub">
            {hasSong
              ? `${current.artist || '未知艺术家'}${
                  snapshot.source ? ` · ${snapshot.source}` : ''
                }`
              : '从曲库选择一首歌开始'}
          </div>
        </div>
      </button>

      <div className="player-center">
        <div className="player-controls">
          <button
            type="button"
            className="icon-btn"
            aria-label="上一首"
            disabled={!hasSong}
            onClick={() => void runPlayerAction(playerPrevious)}
          >
            <Icon name="prev" size={17} />
          </button>
          <button
            type="button"
            className="play-fab"
            aria-label={snapshot.isPlaying ? '暂停' : '播放'}
            disabled={!hasSong}
            onClick={() => void runPlayerAction(playerToggle)}
          >
            <Icon name={snapshot.isPlaying ? 'pause' : 'play'} size={18} />
          </button>
          <button
            type="button"
            className="icon-btn"
            aria-label="下一首"
            disabled={!hasSong}
            onClick={() => void runPlayerAction(playerNext)}
          >
            <Icon name="next" size={17} />
          </button>
        </div>
        <div className="player-progress">
          <span>{formatClock(snapshot.positionMs)}</span>
          <div className="progress-track">
            <div className="progress-fill" style={{ width: `${progress}%` }} />
          </div>
          <span>{formatClock(snapshot.durationMs)}</span>
        </div>
      </div>

      <div className="player-side">
        <button
          type="button"
          className="icon-btn"
          aria-label={MODE_LABEL[snapshot.mode]}
          title={MODE_LABEL[snapshot.mode]}
          disabled={!hasSong}
          onClick={() =>
            void runPlayerAction(() => playerSetMode(nextMode(snapshot.mode)))
          }
        >
          <Icon name={modeIcon} size={17} />
        </button>
        <div className="volume-wrap">
          <Icon name="volume" size={14} />
          <input
            className="range"
            type="range"
            min="0"
            max="1"
            step="0.01"
            value={snapshot.volume}
            aria-label="音量"
            disabled={!hasSong}
            onChange={(event) =>
              void runPlayerAction(() =>
                playerSetVolume(Number(event.target.value)),
              )
            }
          />
        </div>
        <button
          type="button"
          className="icon-btn"
          aria-label="打开播放队列"
          onClick={() => setQueueOpen(true)}
        >
          <Icon name="queue" size={18} />
        </button>
      </div>
    </section>
  )
}
