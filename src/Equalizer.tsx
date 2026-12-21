import { useMemo, useRef, useState } from 'react'
import {
  AudioLines,
  Expand,
  Minimize2,
  Orbit,
  RotateCcw,
  Save,
  SlidersHorizontal,
  Trash2,
} from 'lucide-react'
import { Toggle, Slider, Select } from './controls'
import {
  applyCurve,
  clamp,
  makeBands,
  extendEQ,
  matchScene,
  presetGroups,
  presets,
  read,
  response,
  save,
  signed,
  hz,
  type Band,
} from './model'
import type { AudioState } from './useAudio'

const xTicks = [20, 50, 100, 200, 500, 1000, 2000, 5000, 10000, 20000]
const yTicks = [12, 6, 0, -6, -12]
const xPos = (n: number) => Math.log10(n / 20) / 3
const freq = (x: number) => 20 * 1000 ** x
const yPos = (n: number) => 0.5 - clamp(n, -12, 12) / 24

function Curve({
  bands,
  bins,
  rate,
  on,
  edit,
  selected,
  select,
}: {
  bands: Band[]
  bins?: number[]
  rate: number
  on: boolean
  edit: (index: number, values: Partial<Band>) => void
  selected: number
  select: (n: number) => void
}) {
  const plot = useRef<HTMLDivElement>(null)
  const [hover, setHover] = useState(-1)
  const active = useRef<{ index: number; x: number; y: number; hz: number; gain: number } | null>(null)
  const { line, gains } = useMemo(() => {
    const value = response(bands, rate)
    const line = Array.from(
      { length: 651 },
      (_, i) =>
        (i === 0 ? 'M' : 'L') +
        ((1000 * i) / 650).toFixed(2) +
        ' ' +
        (yPos(value(freq(i / 650))) * 200).toFixed(2),
    ).join(' ')
    return { line, gains: bands.map((b) => value(b.hz)) }
  }, [bands, rate])
  return (
    <div className={'curve' + (!on ? ' subdued' : '')}>
      <div className="plot" ref={plot}>
        {yTicks.map((n) => (
          <div
            className={'y-grid' + (n === 0 ? ' zero' : '')}
            style={{ top: yPos(n) * 100 + '%' }}
            key={n}
          >
            <span>
              {n > 0 ? '+' : ''}
              {n}
            </span>
          </div>
        ))}
        {xTicks.map((n) => (
          <div className="x-grid" style={{ left: xPos(n) * 100 + '%' }} key={n}>
            <span>{hz(n)}</span>
          </div>
        ))}
        <svg viewBox="0 0 1000 200" preserveAspectRatio="none" aria-hidden>
          {bins?.map((db, i) => {
            const h = clamp(200 + (db * 200) / 90, 0, 200)
            return (
              <rect
                key={i}
                x={(i * 1000) / bins.length}
                y={200 - h}
                width={760 / bins.length}
                height={h}
                fill="var(--accent)"
                opacity=".16"
                rx="2"
              />
            )
          })}
          <defs>
            <linearGradient id="spectrum" x1="0" x2="1">
              <stop stopColor="var(--accent)" />
              <stop offset=".5" stopColor="#54e8e0" />
              <stop offset="1" stopColor="#63b9ff" />
            </linearGradient>
            <linearGradient id="fade" x1="0" y1="0" x2="0" y2="1">
              <stop stopColor="white" stopOpacity=".28" />
              <stop offset="1" stopColor="white" stopOpacity="0" />
            </linearGradient>
            <mask id="wash">
              <path d={line + ' L1000 200H0Z'} fill="url(#fade)" />
            </mask>
          </defs>
          <rect width="1000" height="200" fill="url(#spectrum)" mask="url(#wash)" />
          <path
            d={line}
            fill="none"
            stroke="url(#spectrum)"
            strokeWidth="2.6"
            vectorEffect="non-scaling-stroke"
          />
        </svg>
        {bands.map((b, i) => {
          const shown = hover === i
          return (
            <button
              key={i}
              className={
                'node' +
                (selected === i ? ' selected' : '') +
                (!b.enabled || b.hz >= rate / 2 ? ' inactive' : '')
              }
              style={{
                left: xPos(b.hz) * 100 + '%',
                top: yPos(gains[i]) * 100 + '%',
                color: 'color-mix(in srgb,#47f1c6 ' + (100 - xPos(b.hz) * 100) + '%, #63bdff)',
              }}
              aria-label={'Band ' + (i + 1) + ', ' + b.hz + ' Hz, ' + signed(b.gain) + ' dB'}
              disabled={!on}
              onPointerDown={(e) => {
                select(i)
                setHover(i)
                active.current = { index: i, x: e.clientX, y: e.clientY, hz: b.hz, gain: b.gain }
                e.currentTarget.setPointerCapture(e.pointerId)
              }}
              onPointerMove={(e) => {
                const start = active.current
                if (
                  start?.index !== i ||
                  !plot.current ||
                  !e.currentTarget.hasPointerCapture(e.pointerId)
                )
                  return
                const { width, height } = plot.current.getBoundingClientRect()
                const gain = clamp(
                  Math.round((start.gain - ((e.clientY - start.y) / height) * 24) * 10) / 10,
                  -12,
                  12,
                )
                const h = clamp(
                  Math.round(freq(xPos(start.hz) + (e.clientX - start.x) / width)),
                  20,
                  Math.min(20000, rate / 2 - 1),
                )
                edit(i, { gain, hz: h, enabled: true })
              }}
              onPointerEnter={() => setHover(i)}
              onPointerLeave={() => {
                if (!active.current) setHover(-1)
              }}
              onLostPointerCapture={() => {
                active.current = null
                setHover(-1)
              }}
              onDoubleClick={() => edit(i, { gain: 0 })}
              onKeyDown={(e) => {
                if (e.key.startsWith('Arrow')) {
                  e.preventDefault()
                  if (e.key === 'ArrowLeft' || e.key === 'ArrowRight')
                    edit(i, {
                      hz: clamp(Math.round(b.hz * (e.key === 'ArrowLeft' ? 0.95 : 1.05)), 20, 20000),
                    })
                  else edit(i, { gain: clamp(b.gain + (e.key === 'ArrowUp' ? 0.5 : -0.5), -12, 12) })
                }
              }}
            >
              {shown && (
                <span
                  className={'tip ' + (xPos(b.hz) < 0.1 ? 'at-start' : xPos(b.hz) > 0.9 ? 'at-end' : '')}
                >
                  {b.hz} Hz · {signed(b.gain)} dB
                </span>
              )}
            </button>
          )
        })}
      </div>
    </div>
  )
}

function NumberField({
  value,
  min,
  max,
  step,
  onChange,
  label,
}: {
  value: number
  min: number
  max: number
  step: number
  onChange: (v: number) => void
  label: string
}) {
  return (
    <input
      type="number"
      key={value}
      aria-label={label}
      defaultValue={value}
      min={min}
      max={max}
      step={step}
      onBlur={(e) => {
        const n = e.currentTarget.valueAsNumber
        if (Number.isFinite(n)) onChange(clamp(Math.round(n / step) * step, min, max))
        e.currentTarget.value = String(value)
      }}
      onKeyDown={(e) => {
        if (e.key === 'Enter') e.currentTarget.blur()
      }}
    />
  )
}

export function PresetSelect({
  a,
  custom,
  current,
}: {
  a: AudioState
  custom: Record<string, Band[]>
  current: string
}) {
  const saved = a.system && a.spark?.preset
  const fullPreset = 'spark:restore-complete-sound-for-linked-device'
  return (
    <Select
      label="EQ preset"
      icon={<AudioLines size={17} />}
      value={current}
      onChange={(n) => {
        if (n === fullPreset && saved) {
          void a.sparkPreset({ action: 'recall' })
          return
        }
        const bands = custom[n] ?? makeBands(n)
        const curve = applyCurve(bands, a.settings.preamp, a.format?.rate ?? 48000)
        a.patch(curve)
      }}
    >
      {current === 'Custom' && <option disabled>Custom</option>}
      {saved && (
        <optgroup label="Spark · EQ and spatial audio">
          <option value={fullPreset} disabled={a.presetBusy || a.saving || a.linking}>
            {saved.name}
          </option>
        </optgroup>
      )}
      {Object.keys(custom).length > 0 && (
        <optgroup label="My profiles">
          {Object.keys(custom).map((n) => (
            <option key={n}>{n}</option>
          ))}
        </optgroup>
      )}
      {presetGroups.map(([group, ...names]) => (
        <optgroup key={group} label={group}>
          {names
            .filter((n) => !Object.hasOwn(custom, n))
            .map((n) => (
              <option key={n}>{n}</option>
            ))}
        </optgroup>
      ))}
    </Select>
  )
}

export function Equalizer({
  a,
  expanded,
  expand,
  selected,
  select,
  spatial,
}: {
  a: AudioState
  expanded: boolean
  expand: () => void
  selected: number
  select: (n: number) => void
  spatial: () => void
}) {
  const { settings: s, patch } = a
  const [custom, setCustom] = useState<Record<string, Band[]>>(() => read('presets', {}))
  const [saving, setSaving] = useState(false)
  const [name, setName] = useState('')
  const all = useMemo(
    () =>
      Object.fromEntries([
        ...Object.keys(presets).map((n) => [n, makeBands(n)]),
        ...Object.entries(custom),
      ]) as Record<string, Band[]>,
    [custom],
  )
  const current =
    Object.keys(all).find((k) => JSON.stringify(all[k]) === JSON.stringify(s.bands)) ?? 'Custom'
  const bank = selected >= 10 ? 10 : 0
  const visible = useMemo(() => (bank ? extendEQ(s.bands) : s.bands), [s.bands, bank])
  const b = visible[selected]
  function edit(index: number, values: Partial<Band>) {
    patch({ bands: visible.map((band, n) => (n === index ? { ...band, ...values } : band)) })
  }
  const rate = a.format?.rate ?? 48000
  const enabled = s.eq && !s.bypass
  function storePreset() {
    const key = name.trim()
    if (!key || key in all || key === 'Custom') return
    const next = { ...custom, [key]: s.bands }
    setCustom(next)
    save('presets', next)
    setSaving(false)
    setName('')
  }
  return (
    <>
      <section className={'panel eq' + (expanded ? ' expanded' : '')}>
        <div className="row eq-header">
          <h2>
            <SlidersHorizontal />
            {expanded ? '20-band EQ' : 'Parametric EQ'}
            <Toggle
              label="Enable equalizer"
              on={s.eq}
              change={(eq) => patch({ eq })}
              disabled={s.bypass}
            />
            {s.bypass && <small>Bypassed</small>}
          </h2>
          <div className="actions">
            <button
              className={'scene-link' + (s.spatial.enabled && !s.bypass ? ' active' : '')}
              onClick={spatial}
              title="Open headphone spatial audio"
            >
              <Orbit />{' '}
              {s.spatial.enabled && !s.bypass ? (matchScene(s.spatial)?.name ?? 'Custom 3D') : 'Spatial'}
            </button>
            <PresetSelect a={a} current={current} custom={custom} />
            <button
              className="icon-btn"
              onClick={() => setSaving(true)}
              title="Save EQ preset"
              aria-label="Save EQ preset"
            >
              <Save />
            </button>
            {custom[current] && (
              <button
                className="icon-btn"
                title="Delete saved preset"
                aria-label="Delete saved preset"
                onClick={() => {
                  const next = { ...custom }
                  delete next[current]
                  save('presets', next)
                  setCustom(next)
                }}
              >
                <Trash2 />
              </button>
            )}
            {!expanded && visible.length === 20 && (
              <button
                className="basic bank"
                title="Show other bands"
                onClick={() => select((selected + 10) % 20)}
              >
                {bank ? '11–20' : '1–10'}
              </button>
            )}
            <button
              className="icon-btn"
              title="Reset EQ to flat"
              aria-label="Reset EQ to flat"
              onClick={() => patch({ bands: makeBands('Flat') })}
            >
              <RotateCcw />
            </button>
            <span className="divider" />
            <button
              className="icon-btn"
              title={expanded ? 'Return to dashboard' : 'Open EQ editor'}
              aria-label={expanded ? 'Return to dashboard' : 'Open EQ editor'}
              onClick={expand}
            >
              {expanded ? <Minimize2 /> : <Expand />}
            </button>
          </div>
        </div>
        <Curve
          bands={visible}
          bins={a.status.analysis?.bins}
          rate={rate}
          on={enabled}
          edit={edit}
          selected={selected}
          select={select}
        />
        <div className="bands">
          {visible.map(
            (b, i) =>
              i >= bank &&
              i < bank + 10 && (
                <button
                  key={i}
                  className={(i === selected ? 'chosen ' : '') + (!b.enabled ? 'inactive' : '')}
                  onClick={() => {
                    select(i)
                    if (!expanded) expand()
                  }}
                  title={'Edit band ' + (i + 1)}
                >
                  <span>
                    {hz(b.hz)} <small>Hz</small>
                  </span>
                  <code>{b.enabled && b.hz < rate / 2 ? signed(b.gain) : 'Off'}</code>
                </button>
              ),
          )}
        </div>
      </section>
      {expanded && (
        <section className="panel editor">
          <div className="row">
            <h2>
              Band {selected + 1}
              <Toggle
                label="Enable band"
                on={b.enabled}
                change={(enabled) => edit(selected, { enabled })}
              />
            </h2>
            <div className="switcher" role="group" aria-label="EQ bands">
              {[0, 10].map((offset) => (
                <button
                  key={offset}
                  aria-pressed={bank === offset}
                  onClick={() => select((selected % 10) + offset)}
                >
                  {offset ? '11–20' : '1–10'}
                </button>
              ))}
            </div>
            <span className="secondary">
              {b.hz >= rate / 2
                ? 'Band is above Nyquist for this output.'
                : 'Drag a point to adjust frequency and gain.'}
            </span>
            <button
              className="basic"
              onClick={() => edit(selected, extendEQ(makeBands('Flat'))[selected])}
            >
              <RotateCcw />
              Reset band
            </button>
          </div>
          <div className="edit-grid">
            <label>
              Filter type
              <Select
                label="Band filter type"
                value={b.shape}
                onChange={(shape) => edit(selected, { shape: shape as Band['shape'] })}
              >
                <option value="bell">Bell</option>
                <option value="low">Low shelf</option>
                <option value="high">High shelf</option>
              </Select>
            </label>
            {(
              [
                ['hz', 'Frequency (Hz)', 20, 20000, 1],
                ['gain', 'Gain (dB)', -12, 12, 0.1],
                ['q', 'Q factor', 0.2, 10, 0.01],
              ] as const
            ).map(([key, label, min, max, step]) => (
              <div key={key}>
                <div className="row">
                  {label}
                  <NumberField
                    label={label}
                    value={b[key]}
                    min={min}
                    max={max}
                    step={step}
                    onChange={(v) => edit(selected, { [key]: Number(v.toFixed(2)) })}
                  />
                </div>
                {key === 'hz' ? (
                  <Slider
                    label="Frequency"
                    value={xPos(b.hz)}
                    min={0}
                    max={1}
                    step={0.001}
                    change={(x) => edit(selected, { hz: Math.round(freq(x)) })}
                  />
                ) : (
                  <Slider
                    label={label}
                    value={b[key]}
                    min={min}
                    max={max}
                    step={step}
                    change={(v) => edit(selected, { [key]: v })}
                  />
                )}
              </div>
            ))}
          </div>
        </section>
      )}
      {saving && (
        <div
          className="overlay"
          onKeyDown={(e) => {
            if (e.key === 'Escape') setSaving(false)
          }}
          onClick={() => setSaving(false)}
        >
          <form
            role="dialog"
            aria-label="Save EQ preset"
            className="panel modal"
            onClick={(e) => e.stopPropagation()}
            onSubmit={(e) => {
              e.preventDefault()
              storePreset()
            }}
          >
            <h2>
              <Save />
              Save EQ preset
            </h2>
            <input
              autoFocus
              type="text"
              maxLength={32}
              placeholder="Preset name"
              value={name}
              onChange={(e) => setName(e.target.value)}
            />
            {(name.trim() in all || name.trim() === 'Custom') && <p>Choose a different name.</p>}
            <div className="actions">
              <button type="button" className="basic" onClick={() => setSaving(false)}>
                Cancel
              </button>
              <button
                className="primary"
                disabled={!name.trim() || name.trim() in all || name.trim() === 'Custom'}
              >
                Save preset
              </button>
            </div>
          </form>
        </div>
      )}
    </>
  )
}
