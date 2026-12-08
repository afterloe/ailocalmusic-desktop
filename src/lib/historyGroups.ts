import type { HistoryEntryDto } from '../api/types'

export type HistorySort = 'time' | 'count'

export interface HistoryItem {
  songId: number
  title: string
  artist: string
  count: number
  lastPlayedAt: number
}

export interface HistoryGroup {
  key: string
  label: string
  items: HistoryItem[]
}

function dayKey(date: Date): string {
  return `${date.getFullYear()}-${String(date.getMonth() + 1).padStart(2, '0')}-${String(
    date.getDate(),
  ).padStart(2, '0')}`
}

function dayLabel(date: Date, now: Date): string {
  const today = new Date(now.getFullYear(), now.getMonth(), now.getDate())
  const target = new Date(date.getFullYear(), date.getMonth(), date.getDate())
  const diff = Math.round((today.getTime() - target.getTime()) / 86_400_000)
  if (diff === 0) {
    return '今天'
  }
  if (diff === 1) {
    return '昨天'
  }
  return `${date.getMonth() + 1}月${date.getDate()}日`
}

export function groupHistory(
  entries: HistoryEntryDto[],
  sort: HistorySort,
  now = new Date(),
): HistoryGroup[] {
  const groups = new Map<string, { date: Date; items: Map<number, HistoryItem> }>()
  for (const entry of entries) {
    const date = new Date(entry.playedAt)
    if (Number.isNaN(date.getTime())) {
      continue
    }
    const key = dayKey(date)
    let group = groups.get(key)
    if (!group) {
      group = {
        date: new Date(date.getFullYear(), date.getMonth(), date.getDate()),
        items: new Map(),
      }
      groups.set(key, group)
    }
    const existing = group.items.get(entry.songId)
    if (existing) {
      existing.count += 1
      existing.lastPlayedAt = Math.max(existing.lastPlayedAt, entry.playedAt)
      existing.title = entry.title
      existing.artist = entry.artist
    } else {
      group.items.set(entry.songId, {
        songId: entry.songId,
        title: entry.title,
        artist: entry.artist,
        count: 1,
        lastPlayedAt: entry.playedAt,
      })
    }
  }

  return [...groups.values()]
    .sort((left, right) => right.date.getTime() - left.date.getTime())
    .map((group) => {
      const items = [...group.items.values()].sort((left, right) => {
        if (sort === 'count') {
          return right.count - left.count || right.lastPlayedAt - left.lastPlayedAt
        }
        return right.lastPlayedAt - left.lastPlayedAt
      })
      return {
        key: dayKey(group.date),
        label: dayLabel(group.date, now),
        items,
      }
    })
}
