import { create } from 'zustand'
import {
  getLibraryStats,
  libraryAddFolder,
  libraryFolders,
  libraryList,
  libraryRemoveFolder,
  libraryScan,
} from '../api/ipc'
import type { LibraryStats, ScanSummary, SongDto, SongSort } from '../api/types'

interface ScanProgress {
  current: number
  total: number
  file: string
}

interface LibraryState {
  stats: LibraryStats
  songs: SongDto[]
  folders: string[]
  query: string
  sort: SongSort
  loading: boolean
  scanning: boolean
  scanProgress: ScanProgress | null
  scanSummary: ScanSummary | null
  loadStats: () => Promise<void>
  loadSongs: () => Promise<void>
  loadFolders: () => Promise<void>
  refresh: () => Promise<void>
  addFolder: (path: string) => Promise<string[]>
  removeFolder: (path: string) => Promise<string[]>
  scan: () => Promise<ScanSummary>
  setQuery: (query: string) => void
  setSort: (sort: SongSort) => void
}

export const useLibraryStore = create<LibraryState>((set, get) => ({
  stats: { songCount: 0, playlistCount: 0, playCount: 0 },
  songs: [],
  folders: [],
  query: '',
  sort: 'added',
  loading: false,
  scanning: false,
  scanProgress: null,
  scanSummary: null,
  loadStats: async () => {
    try {
      const stats = await getLibraryStats()
      set({ stats })
    } catch {
      /* the UI keeps the last known stats */
    }
  },
  loadSongs: async () => {
    set({ loading: true })
    try {
      const songs = await libraryList(get().query, get().sort)
      set({ songs, loading: false })
    } catch {
      set({ loading: false })
    }
  },
  loadFolders: async () => {
    try {
      const folders = await libraryFolders()
      set({ folders })
    } catch {
      /* keep previous folders */
    }
  },
  refresh: async () => {
    await Promise.all([get().loadStats(), get().loadSongs(), get().loadFolders()])
  },
  addFolder: async (path) => {
    const folders = await libraryAddFolder(path)
    set({ folders })
    return folders
  },
  removeFolder: async (path) => {
    const folders = await libraryRemoveFolder(path)
    set({ folders })
    return folders
  },
  scan: async () => {
    set({ scanning: true, scanSummary: null, scanProgress: null })
    try {
      const summary = await libraryScan((event) => {
        if (event.kind === 'started') {
          set({ scanProgress: { current: 0, total: event.total, file: '' } })
        } else if (event.kind === 'progress') {
          set({
            scanProgress: {
              current: event.current,
              total: event.total,
              file: event.file,
            },
          })
        } else {
          set({ scanSummary: event.summary })
        }
      })
      await get().refresh()
      return summary
    } finally {
      set({ scanning: false, scanProgress: null })
    }
  },
  setQuery: (query) => set({ query }),
  setSort: (sort) => set({ sort }),
}))
