import { useEffect } from 'react'
import { appSettingsGet, isTauri, updateCheck } from '../api/ipc'
import { useUiStore } from '../stores/uiStore'

/**
 * Checks once per launch when the user enabled "启动时检查更新". It only
 * surfaces a toast; installing stays an explicit action in Settings.
 */
export function useUpdateWatcher(): void {
  const showToast = useUiStore((state) => state.showToast)

  useEffect(() => {
    if (!isTauri) {
      return
    }
    let cancelled = false
    void appSettingsGet()
      .then(async (settings) => {
        if (cancelled || !settings.autoCheckUpdate || !settings.updateEndpoint) {
          return
        }
        try {
          const info = await updateCheck()
          if (!cancelled && info.available) {
            showToast(
              `发现新版本 ${info.version}，可在“设置 → 关于与更新”中安装`,
            )
          }
        } catch {
          // Offline or a temporarily unavailable feed should stay silent; the
          // user can run a manual check from Settings.
        }
      })
      .catch(() => undefined)
    return () => {
      cancelled = true
    }
  }, [showToast])
}
