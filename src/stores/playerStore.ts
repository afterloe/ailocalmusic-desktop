import { create } from 'zustand'
import type { PlayerSnapshot } from '../api/types'

const EMPTY_SNAPSHOT: PlayerSnapshot = {
  currentSong: null,
  queue: [],
  currentIndex: null,
  isPlaying: false,
  mode: 'shuffle',
  volume: 0.8,
  source: '',
  positionMs: 0,
  durationMs: 0,
  audioError: null,
}

interface PlayerState {
  snapshot: PlayerSnapshot
  applySnapshot: (snapshot: PlayerSnapshot) => void
  applyProgress: (positionMs: number, durationMs: number) => void
}

export const usePlayerStore = create<PlayerState>((set) => ({
  snapshot: EMPTY_SNAPSHOT,
  applySnapshot: (snapshot) => set({ snapshot }),
  applyProgress: (positionMs, durationMs) =>
    set((state) => ({
      snapshot: {
        ...state.snapshot,
        positionMs,
        durationMs: durationMs > 0 ? durationMs : state.snapshot.durationMs,
      },
    })),
}))
