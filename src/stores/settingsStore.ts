import { create } from 'zustand'
import type { SkinId, ThemeMode } from '../api/types'
import { isSkinId } from '../lib/theme'

interface SettingsState {
  skin: SkinId
  themeMode: ThemeMode
  setSkin: (skin: SkinId) => void
  setThemeMode: (mode: ThemeMode) => void
}

function readSkin(): SkinId {
  if (typeof localStorage === 'undefined') {
    return 'teal'
  }
  const value = localStorage.getItem('ailocalmusic-skin')
  return isSkinId(value) ? value : 'teal'
}

function readThemeMode(): ThemeMode {
  if (typeof localStorage === 'undefined') {
    return 'system'
  }
  const value = localStorage.getItem('ailocalmusic-theme-mode')
  return value === 'light' || value === 'dark' || value === 'system' ? value : 'system'
}

function persist(key: string, value: string): void {
  try {
    localStorage.setItem(key, value)
  } catch {
    /* localStorage can be unavailable in hardened webviews */
  }
}

export const useSettingsStore = create<SettingsState>((set) => ({
  skin: readSkin(),
  themeMode: readThemeMode(),
  setSkin: (skin) => {
    persist('ailocalmusic-skin', skin)
    set({ skin })
  },
  setThemeMode: (themeMode) => {
    persist('ailocalmusic-theme-mode', themeMode)
    set({ themeMode })
  },
}))
