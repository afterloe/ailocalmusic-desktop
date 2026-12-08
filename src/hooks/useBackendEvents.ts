import { useEffect } from 'react'
import type { UnlistenFn } from '@tauri-apps/api/event'
import {
  onHistoryChanged,
  onLibraryChanged,
  onPlayerProgress,
  onPlayerState,
} from '../api/events'
import { playerSnapshot } from '../api/ipc'
import { useLibraryStore } from '../stores/libraryStore'
import { usePlayerStore } from '../stores/playerStore'

export function useBackendEvents(): void {
  const applySnapshot = usePlayerStore((state) => state.applySnapshot)
  const applyProgress = usePlayerStore((state) => state.applyProgress)
  const loadStats = useLibraryStore((state) => state.loadStats)
  const refresh = useLibraryStore((state) => state.refresh)

  useEffect(() => {
    let cancelled = false
    const unlisteners: UnlistenFn[] = []

    void playerSnapshot()
      .then((snapshot) => {
        if (!cancelled) {
          applySnapshot(snapshot)
        }
      })
      .catch(() => undefined)

    void (async () => {
      const unlistenState = await onPlayerState(applySnapshot)
      const unlistenProgress = await onPlayerProgress((payload) =>
        applyProgress(payload.positionMs, payload.durationMs),
      )
      const unlistenHistory = await onHistoryChanged(() => {
        void loadStats()
      })
      const unlistenLibrary = await onLibraryChanged(() => {
        void refresh()
      })
      if (cancelled) {
        unlistenState()
        unlistenProgress()
        unlistenHistory()
        unlistenLibrary()
        return
      }
      unlisteners.push(
        unlistenState,
        unlistenProgress,
        unlistenHistory,
        unlistenLibrary,
      )
    })()

    return () => {
      cancelled = true
      for (const unlisten of unlisteners) {
        unlisten()
      }
    }
  }, [applySnapshot, applyProgress, loadStats, refresh])
}
