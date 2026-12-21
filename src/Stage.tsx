import { useEffect, useRef } from 'react'
import { Headphones } from 'lucide-react'
import { clamp, type Analysis, type Spatial } from './model'

// A perspective wireframe. Each ring samples the stereo spectrum and leans
// with channel RMS. The extent reflects width and the depth of the room.
export function Stage({ space, reading }: { space: Spatial; reading?: Analysis }) {
  const canvas = useRef<HTMLCanvasElement>(null)
  const live = useRef({ space, reading })
  live.current = { space, reading }
  useEffect(() => {
    const el = canvas.current!
    const ctx = el.getContext('2d')!
    const reduced = matchMedia('(prefers-reduced-motion: reduce)')
    const levels = new Float32Array(96)
    let frame = 0,
      previous = 0,
      dirty = true,
      last: typeof live.current | undefined
    const observer = new ResizeObserver(() => {
      dirty = true
    })
    observer.observe(el)
    const draw = (now: number) => {
      frame = requestAnimationFrame(draw)
      if (document.hidden || now - previous < 32) return
      const { space: p, reading: s } = live.current
      if (!dirty && last?.space === p && last.reading === s) return
      previous = now
      last = live.current
      const width = el.clientWidth,
        height = el.clientHeight
      if (!width || !height) return
      if (dirty) {
        const scale = Math.min(devicePixelRatio, 2)
        el.width = width * scale
        el.height = height * scale
        ctx.setTransform(scale, 0, 0, scale, 0, 0)
      }
      dirty = false
      ctx.clearRect(0, 0, width, height)
      for (let i = 0; i < 96; i++) {
        const target = clamp(((s?.bins[i] ?? -100) + 84) / 72, 0, 1)
        const diff = target - levels[i]
        levels[i] += diff * (reduced.matches ? 1 : diff > 0 ? 0.62 : 0.23)
        if (Math.abs(diff) > 0.003) dirty = true
      }
      const energy = (side: number) => clamp(Math.sqrt(s?.rms[side] ?? 0) * 2.5, 0, 1)
      const a = energy(0),
        b = energy(1)
      const pan = 0.24 * (b - a)
      const spread = p.enabled ? p.separation : 0
      const depth = p.enabled ? p.depth : 0
      const rx = width * (0.322 + 0.08 * spread)
      const ry = height * (0.225 + 0.08 * depth)
      const grad = ctx.createLinearGradient(width * 0.08, 0, width * 0.92, 0)
      grad.addColorStop(0, getComputedStyle(el).getPropertyValue('--accent').trim())
      grad.addColorStop(0.48, '#a1e9ff')
      grad.addColorStop(1, '#868cff')
      ctx.strokeStyle = grad
      ctx.lineWidth = 0.85
      for (let j = 0; j < 31; j++) {
        const u = j / 30
        const h = 2 * u - 1
        const r = 0.72 + 0.28 * Math.cos(h * 1.52)
        ctx.beginPath()
        for (let i = 0; i <= 160; i++) {
          const t = (2 * Math.PI * i) / 160
          const x = Math.cos(t),
            z = Math.sin(t)
          const amp = levels[Math.min(95, Math.floor(Math.abs(z) * 95))] * (x < 0 ? a : b)
          const pitch =
            0.18 * h + 0.075 * Math.cos(3 * t + h * 2.7) + depth * 0.06 * Math.sin(5 * t - h * 3)
          const projection = 1 / (1 - z * r * 0.13)
          const px = width * 0.5 + rx * x * r * projection * (1 + amp * 0.12)
          const py =
            height * 0.47 +
            projection *
              (ry * r * z + height * (pitch + pan * x * 0.6 + amp * (h * 0.12 + 0.05 * Math.sin(7 * t))))
          if (!i) ctx.moveTo(px, py)
          else ctx.lineTo(px, py)
        }
        ctx.globalAlpha = 0.14 + u * 0.42
        ctx.stroke()
      }
      ctx.globalAlpha = 1
      for (const side of [-1, 1]) {
        const x = width * 0.5 + side * rx * 0.86,
          y = height * 0.45
        ctx.fillStyle = side === -1 ? '#88ffdc' : '#b9bdff'
        for (const [r, opacity] of [
          [16 + 17 * (side < 0 ? a : b), 0.14],
          [7, 0.4],
          [3.5, 1],
        ]) {
          ctx.globalAlpha = opacity
          ctx.beginPath()
          ctx.arc(x, y, r, 0, Math.PI * 2)
          ctx.fill()
        }
        ctx.textAlign = 'center'
        ctx.font = '12px Plex'
        ctx.fillText(side < 0 ? 'L' : 'R', x, y - 23)
      }
    }
    frame = requestAnimationFrame(draw)
    return () => {
      observer.disconnect()
      cancelAnimationFrame(frame)
    }
  }, [])
  return (
    <div className="orbit-view">
      <canvas
        ref={canvas}
        aria-label="Stereo soundstage driven by room settings, spectrum and left and right levels"
      />
      <span>
        <Headphones />
      </span>
    </div>
  )
}
