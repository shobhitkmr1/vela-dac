import { useRef, type CSSProperties, type ReactNode } from 'react'
import { ChevronDown, Minus, Plus, Volume2, VolumeX } from 'lucide-react'
import { clamp, db, signed } from './model'
import type { AudioState } from './useAudio'

export function Toggle({
  on,
  change,
  label,
  disabled = false,
}: {
  on: boolean
  change: (on: boolean) => void
  label: string
  disabled?: boolean
}) {
  return (
    <button
      className="toggle"
      type="button"
      role="switch"
      disabled={disabled}
      aria-label={label}
      title={label}
      aria-checked={on}
      onClick={() => change(!on)}
    >
      <span />
    </button>
  )
}
export function Select({
  value,
  onChange,
  label,
  children,
  disabled,
  icon,
}: {
  value: string | number
  onChange: (s: string) => void
  label: string
  children: ReactNode
  disabled?: boolean
  icon?: ReactNode
}) {
  return (
    <div className={'select' + (icon ? ' with-icon' : '')}>
      {icon}
      <select
        value={value}
        aria-label={label}
        disabled={disabled}
        onChange={(e) => onChange(e.currentTarget.value)}
      >
        {children}
      </select>
      <ChevronDown size={15} />
    </div>
  )
}
export function Slider({
  label,
  min,
  max,
  step,
  value,
  change,
  disabled = false,
}: {
  label: string
  min: number
  max: number
  step: number
  value: number
  change: (v: number) => void
  disabled?: boolean
}) {
  return (
    <input
      aria-label={label}
      type="range"
      min={min}
      max={max}
      step={step}
      value={value}
      disabled={disabled}
      style={{ '--fill': ((value - min) / (max - min)) * 100 + '%' } as CSSProperties}
      onChange={(e) => change(e.currentTarget.valueAsNumber)}
    />
  )
}
function point(angle: number, r: number) {
  const rad = ((angle - 90) * Math.PI) / 180
  return [110 + r * Math.cos(rad), 110 + r * Math.sin(rad)]
}
const arc = (angle: number, r: number) =>
  'M' +
  point(-135, r).join(' ') +
  ' A ' +
  r +
  ' ' +
  r +
  ' 0 ' +
  (angle > 45 ? 1 : 0) +
  ' 1 ' +
  point(angle, r).join(' ')
export function OutputVolume({ a }: { a: AudioState }) {
  const { settings: s, patch } = a
  const value = Math.round(s.volume * 100)
  const change = (n: number) => patch({ volume: clamp(Math.round(n), 0, 100) / 100 })
  const drag = useRef({ y: 0, vol: 0 })
  const angle = -135 + value * 2.7
  return (
    <section className="panel volume">
      <div className="row">
        <h2>
          <Volume2 />
          Player volume
        </h2>
        <button
          className={'mute' + (s.muted ? ' muted' : '')}
          aria-pressed={s.muted}
          onClick={() => patch({ muted: !s.muted })}
        >
          <VolumeX size={16} />
          {s.muted ? 'Unmute' : 'Mute'}
        </button>
      </div>
      <div className="dial-row">
        <button className="round" onClick={() => change(value - 1)} aria-label="Lower volume">
          <Minus />
        </button>
        <div
          className={'dial' + (s.muted ? ' silent' : '')}
          role="slider"
          aria-label="Player volume"
          tabIndex={0}
          aria-valuenow={value}
          aria-valuemin={0}
          aria-valuemax={100}
          title="Drag up or down, or use the arrow keys"
          onPointerDown={(e) => {
            e.currentTarget.setPointerCapture(e.pointerId)
            drag.current = { y: e.clientY, vol: value }
          }}
          onPointerMove={(e) => {
            if (e.currentTarget.hasPointerCapture(e.pointerId))
              change(drag.current.vol + (drag.current.y - e.clientY) * 0.6)
          }}
          onKeyDown={(e) => {
            if (e.key.startsWith('Arrow')) {
              e.preventDefault()
              change(value + (['ArrowUp', 'ArrowRight'].includes(e.key) ? 1 : -1))
            }
          }}
        >
          <svg viewBox="0 0 220 220" aria-hidden>
            {Array.from({ length: 61 }, (_, i) => {
              const t = i * 4.5 - 135,
                [x, y] = point(t, 105),
                [u, v] = point(t, i % 5 ? 100 : 96)
              return (
                <line
                  key={i}
                  x1={x}
                  y1={y}
                  x2={u}
                  y2={v}
                  stroke={t <= angle ? 'var(--accent)' : '#51565d'}
                  strokeWidth={i % 5 ? 1.2 : 1.9}
                />
              )
            })}
            <path d={arc(135, 87)} stroke="#353a40" strokeWidth="6" strokeLinecap="round" fill="none" />
            <path
              d={arc(angle, 87)}
              stroke="var(--accent)"
              strokeWidth="6"
              strokeLinecap="round"
              fill="none"
              className="light"
            />
            <circle cx={point(angle, 87)[0]} cy={point(angle, 87)[1]} r={4} fill="#d7fff7" />
          </svg>
          <div className="dial-inner">
            <strong>
              {value}
              <small>%</small>
            </strong>
            <code>{s.muted ? 'Muted' : db(s.volume ** 2)}</code>
          </div>
        </div>
        <button className="round" onClick={() => change(value + 1)} aria-label="Raise volume">
          <Plus />
        </button>
      </div>
      <div className="preamp">
        Preamp
        <Slider
          label="Preamp gain"
          min={-30}
          max={12}
          step={0.5}
          value={s.preamp}
          disabled={s.bypass}
          change={(preamp) => patch({ preamp })}
        />
        <code>{s.bypass ? 'Bypass' : signed(s.preamp) + ' dB'}</code>
      </div>
    </section>
  )
}
