import { useEffect } from 'react'
import {
  playerClearQueue,
  playerPlayIndex,
  playerRemoveQueueItem,
  playerSetMode,
} from '../../api/ipc'
import type { PlayMode } from '../../api/types'
import { formatDuration } from '../../lib/format'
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

export function QueueDrawer() {
  const open = useUiStore((state) => state.queueOpen)
  const setQueueOpen = useUiStore((state) => state.setQueueOpen)
  const snapshot = usePlayerStore((state) => state.snapshot)
  const queue = snapshot.queue

  useEffect(() => {
    if (!open) {
      return
    }
    const onKeyDown = (event: KeyboardEvent): void => {
      if (event.key === 'Escape') {
        setQueueOpen(false)
      }
    }
    window.addEventListener('keydown', onKeyDown)
    return () => window.removeEventListener('keydown', onKeyDown)
  }, [open, setQueueOpen])

  return (
    <>
      {open ? (
        <div
          className="queue-backdrop"
          onClick={() => setQueueOpen(false)}
          aria-hidden="true"
        />
      ) : null}
      <aside
        className={open ? 'queue-drawer open' : 'queue-drawer'}
        aria-label="播放队列"
        aria-hidden={!open}
      >
        <header className="queue-head">
          <div>
            <h2>播放队列</h2>
            <div className="page-subtitle">
              {snapshot.source ? `播放来源：${snapshot.source}` : '还没有播放来源'}
            </div>
          </div>
          <button
            type="button"
            className="icon-btn"
            aria-label="关闭播放队列"
            onClick={() => setQueueOpen(false)}
          >
            <Icon name="close" size={18} />
          </button>
        </header>

        <div className="queue-toolbar">
          <button
            type="button"
            className="chip queue-mode-chip"
            disabled={queue.length === 0}
            onClick={() =>
              void runPlayerAction(() => playerSetMode(nextMode(snapshot.mode)))
            }
          >
            播放模式：{MODE_LABEL[snapshot.mode]} · 点击切换
          </button>
        </div>

        <div className="queue-body">
          {queue.length === 0 ? (
            <div className="queue-empty">
              <Icon name="queue" size={30} />
              <strong>队列是空的</strong>
              <span>从曲库点一首歌，或生成一次 AI 推荐，音乐会出现在这里。</span>
            </div>
          ) : (
            <>
              {queue.map((song, index) => {
                const current = index === snapshot.currentIndex
                return (
                  <div
                    key={`${song.id}-${index}`}
                    className={current ? 'queue-row current' : 'queue-row'}
                    role="button"
                    tabIndex={0}
                    onClick={() =>
                      void runPlayerAction(() => playerPlayIndex(index, true))
                    }
                    onKeyDown={(event) => {
                      if (event.key === 'Enter') {
                        void runPlayerAction(() => playerPlayIndex(index, true))
                      }
                    }}
                  >
                    <span className="queue-index">
                      {current ? (
                        <Icon name="equalizer" size={14} />
                      ) : (
                        String(index + 1).padStart(2, '0')
                      )}
                    </span>
                    <div className="queue-copy">
                      <div className="queue-title">
                        {song.title}
                        {current ? (
                          <span className="player-status">
                            {snapshot.isPlaying ? '播放中' : '已暂停'}
                          </span>
                        ) : null}
                      </div>
                      <div className="queue-sub">
                        {song.artist || '未知艺术家'}
                      </div>
                    </div>
                    <span className="queue-duration">
                      {formatDuration(song.durationMs)}
                    </span>
                    <button
                      type="button"
                      className="icon-btn queue-remove"
                      aria-label="从队列移除"
                      onClick={(event) => {
                        event.stopPropagation()
                        void runPlayerAction(() => playerRemoveQueueItem(index))
                      }}
                    >
                      <Icon name="close" size={14} />
                    </button>
                  </div>
                )
              })}
            </>
          )}
        </div>

        {queue.length > 0 ? (
          <footer className="queue-foot">
            <span>共 {queue.length} 首</span>
            <button
              type="button"
              className="btn btn-ghost"
              onClick={() => void runPlayerAction(playerClearQueue)}
            >
              清空队列
            </button>
          </footer>
        ) : null}
      </aside>
    </>
  )
}
