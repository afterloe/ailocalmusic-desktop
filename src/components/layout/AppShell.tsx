import { useEffect } from 'react'
import { Outlet, useLocation } from 'react-router-dom'
import { useBackendEvents } from '../../hooks/useBackendEvents'
import { useKeyboardShortcuts } from '../../hooks/useKeyboardShortcuts'
import { useTheme } from '../../hooks/useTheme'
import { useUpdateWatcher } from '../../hooks/useUpdateWatcher'
import { useLibraryStore } from '../../stores/libraryStore'
import { BottomPlayer } from './BottomPlayer'
import { QueueDrawer } from './QueueDrawer'
import { Sidebar } from './Sidebar'
import { TitleBar } from './TitleBar'
import { ToastViewport } from '../ui/ToastViewport'

export function AppShell() {
  useTheme()
  useBackendEvents()
  useKeyboardShortcuts()
  useUpdateWatcher()
  const location = useLocation()
  const isPlayerPage = location.pathname === '/player'
  const refresh = useLibraryStore((state) => state.refresh)

  useEffect(() => {
    void refresh()
  }, [refresh])

  return (
    <div className="app-frame">
      <TitleBar />
      <div className="app-shell">
        <Sidebar />
        <main className="app-main">
          <div className={isPlayerPage ? 'app-content player-route' : 'app-content'}>
            <Outlet />
          </div>
          {isPlayerPage ? null : <BottomPlayer />}
        </main>
        <QueueDrawer />
        <ToastViewport />
      </div>
    </div>
  )
}
