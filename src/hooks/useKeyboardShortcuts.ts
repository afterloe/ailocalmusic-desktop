import { useEffect } from 'react'
import { playerSeek, playerToggle } from '../api/ipc'
import { runPlayerAction } from '../lib/playerActions'
import { usePlayerStore } from '../stores/playerStore'

const INTERACTIVE_SELECTOR = 'input, textarea, select, button, a, [contenteditable="true"]'

export function useKeyboardShortcuts(): void {
  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent): void => {
      const target = event.target as HTMLElement | null
      if (target?.closest(INTERACTIVE_SELECTOR)) {
        return
      }
      if (event.code === 'Space') {
        event.preventDefault()
        void runPlayerAction(playerToggle)
        return
      }
      if (event.key === 'ArrowLeft' || event.key === 'ArrowRight') {
        const snapshot = usePlayerStore.getState().snapshot
        if (!snapshot.currentSong) {
          return
        }
        event.preventDefault()
        const delta = event.key === 'ArrowLeft' ? -5000 : 5000
        const position = Math.max(
          0,
          Math.min(
            snapshot.durationMs > 0 ? snapshot.durationMs : snapshot.positionMs + delta,
            snapshot.positionMs + delta,
          ),
        )
        void runPlayerAction(() => playerSeek(position))
      }
    }
    window.addEventListener('keydown', onKeyDown)
    return () => window.removeEventListener('keydown', onKeyDown)
  }, [])
}
