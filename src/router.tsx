import { createHashRouter, Navigate } from 'react-router-dom'
import { AppShell } from './components/layout/AppShell'
import { FavoritesPage } from './pages/FavoritesPage'
import { HistoryPage } from './pages/HistoryPage'
import { LibraryPage } from './pages/LibraryPage'
import { NotFoundPage } from './pages/NotFoundPage'
import { PlayerPage } from './pages/PlayerPage'
import { PlaylistDetailPage } from './pages/PlaylistDetailPage'
import { PlaylistsPage } from './pages/PlaylistsPage'
import { RecommendPage } from './pages/RecommendPage'
import { SettingsPage } from './pages/SettingsPage'

export const router = createHashRouter([
  {
    path: '/',
    element: <AppShell />,
    children: [
      { index: true, element: <Navigate to="/library" replace /> },
      { path: 'library', element: <LibraryPage /> },
      { path: 'favorites', element: <FavoritesPage /> },
      { path: 'playlists', element: <PlaylistsPage /> },
      { path: 'playlists/:playlistId', element: <PlaylistDetailPage /> },
      { path: 'history', element: <HistoryPage /> },
      { path: 'recommend', element: <RecommendPage /> },
      { path: 'settings', element: <SettingsPage /> },
      { path: 'player', element: <PlayerPage /> },
      { path: '*', element: <NotFoundPage /> },
    ],
  },
])
