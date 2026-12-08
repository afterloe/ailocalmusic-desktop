import { useEffect, useState } from 'react'
import { getVersion } from '@tauri-apps/api/app'
import { NavLink } from 'react-router-dom'
import { Icon, type IconName } from '../ui/Icon'

interface NavItem {
  to: string
  icon: IconName
  label: string
}

const NAV_ITEMS: NavItem[] = [
  { to: '/library', icon: 'note', label: '曲库' },
  { to: '/playlists', icon: 'list', label: '歌单' },
  { to: '/favorites', icon: 'heart', label: '收藏' },
  { to: '/history', icon: 'clock', label: '最近播放' },
  { to: '/recommend', icon: 'ai', label: 'AI 推荐' },
  { to: '/settings', icon: 'gear', label: '设置' },
]

export function Sidebar() {
  const [version, setVersion] = useState('0.1.0')

  useEffect(() => {
    void getVersion()
      .then(setVersion)
      .catch(() => {})
  }, [])

  return (
    <aside className="sidebar">
      <div className="brand">
        <div className="brand-disc">
          <Icon name="note" size={16} />
        </div>
        <div className="brand-copy">
          <div className="brand-name">AI 本地音乐</div>
          <div className="brand-sub">AILOCALMUSIC · DESKTOP</div>
        </div>
      </div>

      <div className="sidebar-label">音乐库</div>
      <nav className="nav">
        {NAV_ITEMS.map((item) => (
          <NavLink
            key={item.to}
            to={item.to}
            className={({ isActive }) => (isActive ? 'nav-link active' : 'nav-link')}
          >
            <Icon name={item.icon} size={18} />
            <span>{item.label}</span>
          </NavLink>
        ))}
      </nav>

      <div className="sidebar-bottom">
        <div className="sidebar-version">v{version}</div>
      </div>
    </aside>
  )
}
