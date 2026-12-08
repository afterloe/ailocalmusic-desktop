import { useEffect } from 'react'
import { useSettingsStore } from '../stores/settingsStore'

export function useTheme(): void {
  const skin = useSettingsStore((state) => state.skin)
  const themeMode = useSettingsStore((state) => state.themeMode)

  useEffect(() => {
    const root = document.documentElement
    const media = typeof window.matchMedia === 'function'
      ? window.matchMedia('(prefers-color-scheme: dark)')
      : null

    const apply = (): void => {
      const resolved = themeMode === 'system'
        ? (media?.matches ? 'dark' : 'light')
        : themeMode
      root.dataset.skin = skin
      root.dataset.theme = resolved
      root.style.colorScheme = resolved
    }

    apply()
    if (themeMode !== 'system' || media === null) {
      return
    }
    media.addEventListener('change', apply)
    return () => media.removeEventListener('change', apply)
  }, [skin, themeMode])
}
