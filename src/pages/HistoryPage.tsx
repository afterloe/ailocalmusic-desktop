import { useEffect, useMemo, useState } from 'react'
import { historyList, historyOverview, playerPlayQueue } from '../api/ipc'
import { onHistoryChanged } from '../api/events'
import type { HistoryEntryDto, HistoryOverviewDto } from '../api/types'
import { groupHistory, type HistoryItem, type HistorySort } from '../lib/historyGroups'
import { runPlayerAction } from '../lib/playerActions'
import { EmptyState } from '../components/ui/EmptyState'
import { Icon } from '../components/ui/Icon'
import { PageHeader } from '../components/ui/PageHeader'

export function HistoryPage() {
  const [entries, setEntries] = useState<HistoryEntryDto[]>([])
  const [overview, setOverview] = useState<HistoryOverviewDto>({
    totalPlays: 0,
    songCount: 0,
    topArtist: '',
  })
  const [sort, setSort] = useState<HistorySort>('time')
  const [loading, setLoading] = useState(true)

  useEffect(() => {
    let alive = true
    const load = async (): Promise<void> => {
      try {
        const [nextEntries, nextOverview] = await Promise.all([
          historyList(200),
          historyOverview(),
        ])
        if (alive) {
          setEntries(nextEntries)
          setOverview(nextOverview)
        }
      } finally {
        if (alive) {
          setLoading(false)
        }
      }
    }
    void load()
    let unlisten: (() => void) | undefined
    void onHistoryChanged(() => {
      void load()
    }).then((cleanup) => {
      if (alive) {
        unlisten = cleanup
      } else {
        cleanup()
      }
    })
    return () => {
      alive = false
      unlisten?.()
    }
  }, [])

  const groups = useMemo(() => groupHistory(entries, sort), [entries, sort])

  const playItem = (target: HistoryItem): void => {
    const ids: number[] = []
    for (const group of groups) {
      for (const item of group.items) {
        if (!ids.includes(item.songId)) {
          ids.push(item.songId)
        }
      }
    }
    const index = ids.indexOf(target.songId)
    if (index < 0) {
      return
    }
    void runPlayerAction(() =>
      playerPlayQueue(ids, index, '听歌历史', 'sequence', true),
    )
  }

  return (
    <div className="page">
      <PageHeader
        title="最近播放"
        subtitle="最近 7 天的听歌记录"
        actions={
          <div className="segmented">
            <button
              type="button"
              className={sort === 'time' ? 'active' : ''}
              onClick={() => setSort('time')}
            >
              按时间
            </button>
            <button
              type="button"
              className={sort === 'count' ? 'active' : ''}
              onClick={() => setSort('count')}
            >
              按次数
            </button>
          </div>
        }
      />

      <div className="history-overview">
        <div className="history-stat">
          <span>已听次数</span>
          <strong>{overview.totalPlays}</strong>
        </div>
        <div className="history-stat">
          <span>听过歌曲</span>
          <strong>{overview.songCount}</strong>
        </div>
        <div className="history-stat">
          <span>常听歌手</span>
          <strong>{overview.topArtist || '—'}</strong>
        </div>
      </div>

      {loading ? (
        <section className="card history-loading">正在读取听歌历史…</section>
      ) : groups.length === 0 ? (
        <section className="card">
          <EmptyState
            icon="clock"
            title="还没有播放记录"
            description="播放一首歌后，这里会记录最近 7 天的听歌历史；暂停、拖动进度不会重复计数。"
          >
            <button
              type="button"
              className="btn btn-primary"
              onClick={() => {
                location.hash = '#/library'
              }}
            >
              <Icon name="note" size={15} />
              去曲库播放
            </button>
          </EmptyState>
        </section>
      ) : (
        <div className="history-groups">
          {groups.map((group) => (
            <section className="card history-group" key={group.key}>
              <header className="history-group-head">
                <span>{group.label}</span>
                <span>{group.items.reduce((sum, item) => sum + item.count, 0)} 次</span>
              </header>
              {group.items.map((item) => (
                <button
                  type="button"
                  className="history-row"
                  key={item.songId}
                  onClick={() => playItem(item)}
                >
                  <span className="history-icon">
                    <Icon name="note" size={15} />
                  </span>
                  <span className="history-copy">
                    <span className="song-title">{item.title}</span>
                    <span className="song-artist">{item.artist || '未知艺术家'}</span>
                  </span>
                  {sort === 'count' ? (
                    <span className="history-count">{item.count} 次</span>
                  ) : (
                    <span className="history-time">
                      {new Date(item.lastPlayedAt).toLocaleTimeString('zh-CN', {
                        hour: '2-digit',
                        minute: '2-digit',
                      })}
                    </span>
                  )}
                </button>
              ))}
            </section>
          ))}
        </div>
      )}
    </div>
  )
}
