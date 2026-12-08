import type { CSSProperties } from 'react'

export type IconName =
  | 'ai'
  | 'chevron_down'
  | 'chevron_right'
  | 'chevron_left'
  | 'clock'
  | 'close'
  | 'equalizer'
  | 'folder'
  | 'gear'
  | 'heart'
  | 'import'
  | 'list'
  | 'loop'
  | 'mic'
  | 'more'
  | 'next'
  | 'note'
  | 'pause'
  | 'person'
  | 'play'
  | 'plus'
  | 'prev'
  | 'queue'
  | 'search'
  | 'seq'
  | 'shuffle'
  | 'sort'
  | 'sparkle'
  | 'star'
  | 'trash'
  | 'volume'

interface IconProps {
  name: IconName
  size?: number
  className?: string
  title?: string
}

export function Icon({ name, size = 18, className = '', title }: IconProps) {
  const style = {
    width: size,
    height: size,
    '--icon-url': `url("/icons/ic_${name}.svg")`,
  } as CSSProperties

  return (
    <span
      className={`icon ${className}`.trim()}
      style={style}
      role={title ? 'img' : undefined}
      aria-label={title}
      aria-hidden={title ? undefined : true}
    />
  )
}
