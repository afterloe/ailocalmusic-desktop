import { describe, expect, it } from 'vitest'
import { formatClock, formatCount, formatDuration } from './format'

describe('format helpers', () => {
  it('formats durations with a stable mm:ss shape', () => {
    expect(formatDuration(0)).toBe('00:00')
    expect(formatDuration(4_900)).toBe('00:04')
    expect(formatDuration(65_000)).toBe('01:05')
  })

  it('formats the compact player clock', () => {
    expect(formatClock(0)).toBe('0:00')
    expect(formatClock(3_600_000)).toBe('60:00')
  })

  it('formats large counts for the sidebar', () => {
    expect(formatCount(0)).toBe('0')
    expect(formatCount(9_999)).toBe('9999')
    expect(formatCount(12_345)).toBe('1.2 万')
  })
})
