import { useEffect, useState } from 'react'
import { getCurrentWindow } from '@tauri-apps/api/window'

const appWindow = getCurrentWindow()

function MinimizeGlyph() {
  return (
    <svg width="12" height="12" viewBox="0 0 12 12" aria-hidden="true">
      <path d="M2 6h8" stroke="currentColor" strokeWidth="1.1" fill="none" />
    </svg>
  )
}

function MaximizeGlyph({ maximized }: { maximized: boolean }) {
  if (maximized) {
    return (
      <svg width="12" height="12" viewBox="0 0 12 12" aria-hidden="true">
        <path d="M4 2.5h5.5V8" stroke="currentColor" strokeWidth="1.1" fill="none" />
        <rect
          x="2.5"
          y="4"
          width="5.5"
          height="5.5"
          rx="1"
          stroke="currentColor"
          strokeWidth="1.1"
          fill="none"
        />
      </svg>
    )
  }
  return (
    <svg width="12" height="12" viewBox="0 0 12 12" aria-hidden="true">
      <rect
        x="2.5"
        y="2.5"
        width="7"
        height="7"
        rx="1"
        stroke="currentColor"
        strokeWidth="1.1"
        fill="none"
      />
    </svg>
  )
}

function CloseGlyph() {
  return (
    <svg width="12" height="12" viewBox="0 0 12 12" aria-hidden="true">
      <path
        d="M2.5 2.5l7 7M9.5 2.5l-7 7"
        stroke="currentColor"
        strokeWidth="1.1"
        fill="none"
      />
    </svg>
  )
}

/** 无边框窗口的自绘标题栏：拖拽、双击最大化、最小化/最大化/关闭。 */
export function TitleBar() {
  const [maximized, setMaximized] = useState(false)

  useEffect(() => {
    let alive = true
    const sync = async (): Promise<void> => {
      const next = await appWindow.isMaximized().catch(() => false)
      if (alive) {
        setMaximized(next)
      }
    }
    void sync()
    const unlisten = appWindow.onResized(() => void sync())
    return () => {
      alive = false
      void unlisten.then((off) => off()).catch(() => {})
    }
  }, [])

  return (
    <header
      className="titlebar"
      data-tauri-drag-region
      onDoubleClick={(event) => {
        if (event.target instanceof Element && event.target.closest('button')) {
          return
        }
        void appWindow.toggleMaximize()
      }}
    >
      <div className="titlebar-brand" data-tauri-drag-region>
        <span className="titlebar-dot" />
        <span>AI 本地音乐</span>
      </div>
      <div className="titlebar-controls">
        <button
          type="button"
          className="titlebar-btn"
          aria-label="最小化"
          onClick={() => void appWindow.minimize()}
        >
          <MinimizeGlyph />
        </button>
        <button
          type="button"
          className="titlebar-btn"
          aria-label={maximized ? '还原' : '最大化'}
          onClick={() => void appWindow.toggleMaximize()}
        >
          <MaximizeGlyph maximized={maximized} />
        </button>
        <button
          type="button"
          className="titlebar-btn titlebar-close"
          aria-label="关闭"
          onClick={() => void appWindow.close()}
        >
          <CloseGlyph />
        </button>
      </div>
    </header>
  )
}
