import { useEffect, useRef } from 'react'

interface SoundWaveProps {
  /** Per-song seed so every track has its own "声纹" base profile. */
  seed: number
  playing: boolean
  height?: number
}

const BAR_COUNT = 44
const BAR_WIDTH = 4
const BAR_GAP = 3
const CELL_HEIGHT = 5
const CELL_GAP = 2
const CELL_STEP = CELL_HEIGHT + CELL_GAP
const TICK_MS = 90

/**
 * LED 频谱声浪：44 根镜像格状柱，双正弦叠加 + 按歌曲种子固定的底纹，
 * 对齐鸿蒙版 PlayerPage 的 SoundWave 视觉。
 */
export function SoundWave({ seed, playing, height = 200 }: SoundWaveProps) {
  const canvasRef = useRef<HTMLCanvasElement | null>(null)
  const phaseRef = useRef(0.6)

  useEffect(() => {
    const canvas = canvasRef.current
    if (!canvas) {
      return
    }
    const halfMax = height / 2 - 16

    const computeHeights = (): number[] => {
      const heights: number[] = []
      for (let i = 0; i < BAR_COUNT; i += 1) {
        const baseProfile = (Math.sin(seed * 0.37 + i * 1.9) + 1) / 2
        const w1 = Math.sin(phaseRef.current + i * 0.35)
        const w2 = Math.sin(phaseRef.current * 1.7 + i * 0.9 + seed * 0.13)
        const w3 = Math.sin(phaseRef.current * 0.5 + i * 1.6)
        const live = (w1 + w2 + w3) / 3
        const next = 10 + (Math.abs(live) * 0.8 + 0.2 * baseProfile) * (halfMax - 10)
        heights.push(Math.max(8, Math.min(halfMax, Math.round(next))))
      }
      return heights
    }

    let heights = computeHeights()

    const draw = (): void => {
      const ctx = canvas.getContext('2d')
      const rect = canvas.getBoundingClientRect()
      if (!ctx || rect.width <= 0 || rect.height <= 0) {
        return
      }
      const dpr = window.devicePixelRatio || 1
      const width = rect.width
      const canvasHeight = rect.height
      if (canvas.width !== Math.round(width * dpr) || canvas.height !== Math.round(canvasHeight * dpr)) {
        canvas.width = Math.round(width * dpr)
        canvas.height = Math.round(canvasHeight * dpr)
      }
      const styles = getComputedStyle(canvas)
      const accent = styles.getPropertyValue('--accent').trim() || '#2cb7a8'
      const bright = styles.getPropertyValue('--accent-bright').trim() || accent
      const centerY = canvasHeight / 2

      ctx.setTransform(dpr, 0, 0, dpr, 0, 0)
      ctx.clearRect(0, 0, width, canvasHeight)

      const totalWidth = BAR_COUNT * BAR_WIDTH + (BAR_COUNT - 1) * BAR_GAP
      const startX = Math.max(8, (width - totalWidth) / 2)

      // 中央基准线：短格虚线
      ctx.fillStyle = accent
      ctx.globalAlpha = 0.35
      for (let x = startX; x < startX + totalWidth; x += 8) {
        const drawWidth = Math.min(4, startX + totalWidth - x)
        if (drawWidth > 0) {
          ctx.fillRect(x, centerY - 0.5, drawWidth, 1)
        }
      }

      heights.forEach((halfHeight, index) => {
        const x = startX + index * (BAR_WIDTH + BAR_GAP)
        const cells = Math.max(1, Math.floor(halfHeight / CELL_STEP))
        const actualHeight = cells * CELL_HEIGHT + (cells - 1) * CELL_GAP

        // 上半部实心格，顶部两格提亮
        for (let c = 0; c < cells; c += 1) {
          const y = centerY - 3 - actualHeight + c * CELL_STEP
          ctx.fillStyle = c >= cells - 2 ? bright : accent
          ctx.globalAlpha = 0.95
          ctx.fillRect(x, y, BAR_WIDTH, CELL_HEIGHT)
        }

        // 下半部镜像虚影，越远越淡
        for (let c = 0; c < cells; c += 1) {
          const y = centerY + 3 + c * CELL_STEP
          ctx.fillStyle = accent
          ctx.globalAlpha = Math.max(0.04, 0.22 * (1 - c / cells))
          ctx.fillRect(x, y, BAR_WIDTH, CELL_HEIGHT)
        }
      })
      ctx.globalAlpha = 1
    }

    draw()
    const observer = new ResizeObserver(() => draw())
    observer.observe(canvas)

    let timer: number | undefined
    if (playing) {
      timer = window.setInterval(() => {
        phaseRef.current += 0.5
        heights = computeHeights()
        draw()
      }, TICK_MS)
    }

    return () => {
      observer.disconnect()
      if (timer !== undefined) {
        window.clearInterval(timer)
      }
    }
  }, [seed, playing, height])

  return (
    <canvas
      ref={canvasRef}
      className="sound-wave"
      style={{ height }}
      aria-hidden="true"
    />
  )
}
