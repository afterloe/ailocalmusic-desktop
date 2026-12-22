import { useEffect, useRef } from 'react'

interface SoundWaveProps {
  /** Per-song seed so every track has its own "声纹" base profile. */
  seed: number
  playing: boolean
  height?: number
}

const BAR_COUNT = 64
const TICK_MS = 90

/**
 * 稳定的伪随机数（0~1）：基于歌曲种子、音柱下标与盐值生成。
 * 同一首歌内每次重绘结果一致，避免柱长/扇形角度逐帧闪烁。
 */
function waveHash(seed: number, index: number, salt: number): number {
  const value = Math.sin(seed * 12.9898 + index * 78.233 + salt * 37.719) * 43758.5453
  return value - Math.floor(value)
}

/**
 * 环形音柱声浪：64 根环形扇形音柱，奇偶柱向外/向心交错，
 * 双正弦叠加 + 按歌曲种子固定的底纹，对齐鸿蒙版 PlayerPage 的音浪可视化。
 */
export function SoundWave({ seed, playing, height = 200 }: SoundWaveProps) {
  const canvasRef = useRef<HTMLCanvasElement | null>(null)
  const phaseRef = useRef(0.6)

  useEffect(() => {
    const canvas = canvasRef.current
    if (!canvas) {
      return
    }
    const waveSeed = seed < 0 ? 7 : seed
    const halfMax = height / 2 - 16

    const computeHeights = (): number[] => {
      const heights: number[] = []
      for (let i = 0; i < BAR_COUNT; i += 1) {
        const baseProfile = (Math.sin(waveSeed * 0.37 + i * 1.9) + 1) / 2
        const w1 = Math.sin(phaseRef.current + i * 0.35)
        const w2 = Math.sin(phaseRef.current * 1.7 + i * 0.9 + waveSeed * 0.13)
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

      ctx.setTransform(dpr, 0, 0, dpr, 0, 0)
      ctx.clearRect(0, 0, width, canvasHeight)

      const centerX = width / 2
      const centerY = canvasHeight / 2
      const shortSide = Math.min(width, canvasHeight)
      // 一整圈音柱：内圈半径 + 向外/向内的扇形片
      const innerRadius = shortSide * 0.27
      const maxBar = shortSide * 0.15
      const count = heights.length
      const barHalfMax = canvasHeight / 2 - 16
      // 向内/向外两组音柱的起点环分开一段距离，避免内外起点连成"隐形的圆"
      const ringGap = shortSide * 0.05
      // 45° 斜向分界线：线一侧的音柱整体变淡，形成镜面反射般的明暗分割
      const lineAngle = Math.PI / 4
      const maxRadius = shortSide / 2 - 3
      const slot = (Math.PI * 2) / count

      for (let i = 0; i < count; i += 1) {
        const norm = Math.max(0, Math.min(1, heights[i] / barHalfMax))
        // 随机化柱长/扇形角度/起点，同一首歌内保持稳定（不逐帧闪烁）
        const lengthSeed = waveHash(waveSeed, i, 1)
        const widthSeed = waveHash(waveSeed, i, 2)
        const baseSeed = waveHash(waveSeed, i, 3)
        const barLength = 5 + norm * maxBar * (0.8 + lengthSeed * 0.5)
        const angle = -Math.PI / 2 + i * slot
        // 每根音柱是一块扇形片，张角随机（占相邻槽位的 62%~96%）
        const wedgeAngle = slot * (0.62 + widthSeed * 0.34)
        const start = angle - wedgeAngle / 2
        const end = angle + wedgeAngle / 2
        // 奇偶柱朝向交错：向外扩散的柱从更靠内的环出发，向心收进的柱从更靠外的环出发
        const inward = i % 2 === 1
        const jitter = (baseSeed - 0.5) * maxBar * 0.5
        const baseRadius = (inward ? innerRadius + ringGap : innerRadius - ringGap) + jitter
        const outwardTip = Math.min(maxRadius, baseRadius + barLength)
        const inwardTip = Math.max(8, baseRadius - barLength)
        const tipRadius = inward ? inwardTip : outwardTip
        // 高柱用亮色、其余用主色，透明度随高度递增；分界线另一侧整体减淡
        ctx.fillStyle = norm > 0.62 ? bright : accent
        let alpha = 0.35 + norm * 0.6
        if (Math.sin(angle - lineAngle) > 0) {
          alpha *= 0.45
        }
        ctx.globalAlpha = alpha
        // 环形扇形片：外弧 + 内弧反向闭合后填充
        ctx.beginPath()
        ctx.arc(centerX, centerY, tipRadius, start, end)
        ctx.arc(centerX, centerY, baseRadius, end, start, true)
        ctx.closePath()
        ctx.fill()
      }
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
