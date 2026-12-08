import type { ReactNode } from 'react'
import { Icon, type IconName } from './Icon'

interface EmptyStateProps {
  icon: IconName
  title: string
  description: string
  children?: ReactNode
}

export function EmptyState({ icon, title, description, children }: EmptyStateProps) {
  return (
    <div className="empty-state">
      <div className="empty-orb">
        <Icon name={icon} size={28} />
      </div>
      <div className="empty-title">{title}</div>
      <div className="empty-copy">{description}</div>
      {children}
    </div>
  )
}
