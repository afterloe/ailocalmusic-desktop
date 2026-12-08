import { create } from 'zustand'
import {
  playlistCreate,
  playlistDelete,
  playlistImportTxt,
  playlistList,
  playlistRename,
} from '../api/ipc'
import type { PlaylistDto, TxtImportEvent, TxtImportSummary } from '../api/types'

interface PlaylistState {
  playlists: PlaylistDto[]
  loading: boolean
  load: () => Promise<void>
  create: (name: string) => Promise<number>
  rename: (id: number, name: string) => Promise<void>
  remove: (id: number) => Promise<void>
  importTxt: (
    paths: string[],
    onEvent: (event: TxtImportEvent) => void,
  ) => Promise<TxtImportSummary>
}

export const usePlaylistStore = create<PlaylistState>((set, get) => ({
  playlists: [],
  loading: false,
  load: async () => {
    set({ loading: true })
    try {
      const playlists = await playlistList()
      set({ playlists, loading: false })
    } catch {
      set({ loading: false })
    }
  },
  create: async (name) => {
    const id = await playlistCreate(name)
    await get().load()
    return id
  },
  rename: async (id, name) => {
    await playlistRename(id, name)
    await get().load()
  },
  remove: async (id) => {
    await playlistDelete(id)
    await get().load()
  },
  importTxt: async (paths, onEvent) => {
    const summary = await playlistImportTxt(paths, onEvent)
    await get().load()
    return summary
  },
}))
