import type { SkinId } from '../api/types'

export interface SkinDefinition {
  id: SkinId
  label: string
  accent: string
  bright: string
}

export const SKINS: SkinDefinition[] = [
  { id: 'teal', label: '青碧', accent: '#0E8C7D', bright: '#4FC3B0' },
  { id: 'ink', label: '墨蓝', accent: '#2C4A72', bright: '#5C82B4' },
  { id: 'sienna', label: '赭棕', accent: '#8A5A2B', bright: '#B9895A' },
  { id: 'crimson', label: '绯红', accent: '#B03A46', bright: '#D7747D' },
]

export function isSkinId(value: string | null): value is SkinId {
  return value === 'teal' || value === 'ink' || value === 'sienna' || value === 'crimson'
}
