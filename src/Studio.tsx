import { useEffect, useMemo, useRef, useState } from 'react'
import { listen } from '@tauri-apps/api/event'
import { invoke } from '@tauri-apps/api/core'
import {
  Activity,
  AudioLines,
  Headphones,
  Orbit,
  Radio,
  RotateCcw,
  ShieldCheck,
  Upload,
  X,
} from 'lucide-react'
import { desktop } from './audio'
import { Slider, Toggle } from './controls'
import {
  clamp,
  db,
  neutralStudio,
  response,
  signed,
  type Analysis,
  type Band,
  type Correction,
  type Settings,
  type Studio,
} from './model'
import { parseCorrection } from './correction'
import { SparkPreset } from './SparkPreset'
import { Stage } from './Stage'
import type { AudioState } from './useAudio'

function useMonitor(a: AudioState) {
  const [id, setId] = useState('')
  const [mix, setMix] = useState<Analysis>()
  const active = !!id && id === a.id && a.mode === 'shared'
  useEffect(() => {
    if (!active) {
      setId('')
      setMix(undefined)
      return
    }
    let alive = true,
      timer = 0
    const end = () => {
      if (document.hidden) setId('')
    }
    async function poll() {
      try {
        const result = await invoke<Analysis>('observe', { id })
        if (alive) {
          setMix(result)
          timer = window.setTimeout(poll, 58)
        }
      } catch (e) {
        if (alive) {
          a.report(e)
          setId('')
        }
      }
    }
    const background = listen('vela-background', () => setId(''))
    void poll()
    document.addEventListener('visibilitychange', end)
    return () => {
      alive = false
      clearTimeout(timer)
      void background.then((remove) => remove())
      document.removeEventListener('visibilitychange', end)
      void invoke('observe', { id: null }).catch(() => {})
    }
  }, [active, id])
  return {
    active,
    reading: active ? mix : a.status.analysis,
    select: (on: boolean) => setId(on ? a.id : ''),
  }
}

function Response({ s, rate, reading }: { s: Settings; rate: number; reading?: Analysis }) {
  const paths = useMemo(() => {
    const v = s.studio ?? neutralStudio
    const phones = v.phones?.enabled ? v.phones.bands : []
    const eq = [...(s.eq ? s.bands : []), ...phones]
    const band = (hz: number, gain: number, q: number, shape: Band['shape'] = 'bell'): Band => ({
      hz,
      gain,
      q,
      enabled: true,
      shape,
    })
    return [
      [band(310, -1.8 * v.focus, 0.9), band(2480, 2.4 * v.focus, 0.88)],
      [band(135, -18 * v.anchor, 0.707, 'low'), band(3800, 2.6 * v.detail, 0.65)],
    ].map((extra) => {
      const gain = response(s.bypass ? [] : [...eq, ...extra], rate)
      return Array.from({ length: 421 }, (_, i) => {
        const hz = 20 * 1000 ** (i / 420)
        return (
          (i ? 'L' : 'M') +
          ((i * 1000) / 420).toFixed(2) +
          ' ' +
          (100 - 100 * clamp(gain(hz) / 12, -1, 1)).toFixed(2)
        )
      }).join(' ')
    })
  }, [s, rate])
  return (
    <div className="response-frame">
      <div className="row chart-labels">
        <span className="legend">
          <i />
          Mid EQ
          <i />
          Side EQ
        </span>
        <small>±12 dB</small>
      </div>
      <div className="studio-plot">
        <svg
          viewBox="0 0 1000 200"
          preserveAspectRatio="none"
          aria-label="Live spectrum with mid and side EQ response before trims"
        >
          <defs>
            <linearGradient id="levels" x2="0" y2="1">
              <stop stopColor="var(--accent)" />
              <stop offset="1" stopColor="#6b8aff" stopOpacity=".2" />
            </linearGradient>
          </defs>
          <path
            d="M0 0H1000M0 50H1000M0 100H1000M0 150H1000M0 200H1000"
            stroke="#dcefff"
            strokeOpacity=".16"
          />
          {[0, 1, 2, 3, 4, 5, 6].map((i) => (
            <path key={i} d={'M' + (i * 1000) / 6 + ' 0v200'} stroke="#badbed" strokeOpacity=".1" />
          ))}
          {reading?.bins.map((b, i) => {
            const y = clamp((-b / 90) * 200, 0, 200)
            return (
              <rect
                key={i}
                rx="2"
                x={(i * 1000) / 96}
                y={y}
                height={200 - y}
                width="7.9"
                fill="url(#levels)"
                opacity=".74"
              />
            )
          })}
          {paths.map((line, i) => (
            <path
              key={i}
              d={line}
              fill="none"
              stroke={i ? '#a9a4ff' : 'var(--accent)'}
              strokeWidth="2"
              strokeDasharray={i ? '4 5' : undefined}
              vectorEffect="non-scaling-stroke"
            />
          ))}
        </svg>
        <span className="axis">
          <code>0</code>
          <code>−45</code>
          <code>−90</code>
        </span>
      </div>
      <div className="row freq-labels">
        {['20', '63', '200', '630', '2k', '6.3k', '20k Hz'].map((h) => (
          <code key={h}>{h}</code>
        ))}
      </div>
    </div>
  )
}
function Monitor({ a }: { a: AudioState }) {
  const { active, reading, select } = useMonitor(a)
  const { settings: s, status } = a
  const rate = a.format?.rate ?? 48000
  const spatial = useMemo(
    () => ({ ...s.spatial, enabled: !s.bypass && s.spatial.enabled }),
    [s.spatial, s.bypass],
  )
  const cor = reading?.correlation
  const peak = Math.max(...(reading?.peaks ?? [0]))
  const source = active
    ? 'Windows mix'
    : a.system && a.mode === 'shared'
      ? 'Player · before APO'
      : 'Player output'
  const processing = !s.bypass && s.pass !== 'off' && s.method === 'fir'
  return (
    <section className="panel studio-monitor">
      <div className="row monitor-header">
        <h2>
          <Activity />
          Signal monitor
        </h2>
        <span className={'signal-state' + (peak > 0 ? ' live' : '')}>
          {source} · {peak > 0 ? db(peak) + 'FS' : 'Idle'}
        </span>
        <div className="switcher" role="group" aria-label="Monitor source">
          <button aria-pressed={!active} onClick={() => select(false)}>
            Player
          </button>
          <button
            disabled={!desktop || a.mode !== 'shared' || !a.device}
            aria-pressed={active}
            onClick={() => select(true)}
            title="Monitor this Windows playback mix while Studio is visible. No recording is saved. Requires shared mode."
          >
            <Radio size={14} />
            Windows mix
          </button>
        </div>
      </div>
      <div className="signal-grid">
        <div className="orbit-card">
          <Stage space={spatial} reading={reading} />
          <div className="phase">
            <span>L/R correlation</span>
            <div>
              <i
                style={{ left: (cor == null ? 50 : 50 + 50 * cor) + '%', opacity: cor == null ? 0 : 1 }}
              />
            </div>
            <code>{cor == null ? '—' : (cor > 0 ? '+' : '') + cor.toFixed(2)}</code>
          </div>
        </div>
        <Response s={s} rate={rate} reading={reading} />
      </div>
      <div className="monitor-metrics">
        <div title="Vela render time as a fraction of the audio block duration, including DSP and format conversion">
          Player render{' '}
          <code>{status.playing && status.load != null ? status.load.toFixed(2) + '%' : '—'}</code>
        </div>
        <div title="Duration of the reported player buffer. Other driver and hardware delays are excluded.">
          Buffer{' '}
          <code>
            {status.playing && status.buffer ? ((1000 * status.buffer) / rate).toFixed(2) + ' ms' : '—'}
          </code>
        </div>
        <div title="Linear-phase filter group delay at your selected format">
          FIR delay <code>{processing ? (128000 / rate).toFixed(2) : '0'} ms</code>
        </div>
        <div>
          Underruns <code>{status.playing ? status.underruns : '—'}</code>
        </div>
      </div>
    </section>
  )
}
const imaging = [
  ['binaural', 'Binaural 3D', 'Virtual speakers at ±38° with modeled head shadow and ear delay'],
  ['anchor', 'Bass center', 'Narrow the low end below 135 Hz while keeping centered bass intact'],
  ['focus', 'Vocal clarity', 'Reduce low-mid masking and lift the center around 2.5 kHz'],
  ['detail', 'Instrument detail', 'Bring out stereo differences around 3.8 kHz'],
] as const
const dynamics = [
  ['bass', 'Dynamic bass', 'Lift softer bass notes and ease back on dense passages'],
  ['loudness', 'Adaptive loudness', 'Add low and high detail when the signal is quiet'],
] as const

function HeadphoneProfile({
  profile,
  apply,
  rate,
}: {
  profile: Correction | null
  apply: (p: Correction | null) => void
  rate: number
}) {
  const file = useRef<HTMLInputElement>(null)
  const [preview, setPreview] = useState<Correction | null>(null)
  const [error, setError] = useState('')
  const shown = preview ?? profile
  return (
    <section className="panel correction">
      <Headphones />
      <div>
        <h2>{shown?.name ?? 'Headphone correction'}</h2>
        <p>
          {error ||
            (shown
              ? (preview ? 'Preview · ' : '') +
                shown.bands.length +
                ' filters · ' +
                signed(shown.preamp) +
                ' dB trim · Applied alongside your EQ'
              : 'Import a measured AutoEq parametric profile for your headphones or IEMs.')}
        </p>
      </div>
      <input
        ref={file}
        type="file"
        hidden
        accept=".txt"
        onChange={async (e) => {
          const f = e.target.files?.[0]
          e.target.value = ''
          if (!f) return
          try {
            setError('')
            if (f.size > 32768) throw Error('Choose a parametric EQ text file under 32 KB.')
            setPreview(parseCorrection(await f.text(), f.name, rate))
          } catch (err) {
            setError(String(err))
          }
        }}
      />
      <div className="actions">
        {preview ? (
          <>
            <button className="basic" onClick={() => setPreview(null)}>
              Cancel
            </button>
            <button
              className="primary"
              onClick={() => {
                apply(preview)
                setPreview(null)
              }}
            >
              Apply profile
            </button>
          </>
        ) : (
          <>
            {profile && (
              <Toggle
                label="Headphone correction"
                on={profile.enabled}
                change={(enabled) => apply({ ...profile, enabled })}
              />
            )}
            <button className="basic" onClick={() => file.current?.click()}>
              <Upload />
              Import .txt
            </button>
            {profile && (
              <button
                className="icon-btn"
                aria-label="Remove correction"
                onClick={() => {
                  apply(null)
                  setError('')
                }}
              >
                <X />
              </button>
            )}
          </>
        )}
      </div>
    </section>
  )
}

export function StudioPage({ a }: { a: AudioState }) {
  const s = a.settings
  const v = s.studio ?? neutralStudio
  const set = (changes: Partial<Studio>) => a.patch({ studio: { ...v, ...changes } })
  const control = ([key, label, tip]: (typeof imaging)[number] | (typeof dynamics)[number]) => (
    <div className="parameter" key={key} title={tip}>
      <div className="row">
        <span>{label}</span>
        <code>{Math.round(100 * v[key])}%</code>
      </div>
      <Slider
        label={label}
        min={0}
        max={100}
        step={1}
        value={Math.round(100 * v[key])}
        change={(n) => set({ [key]: n / 100 })}
      />
    </div>
  )
  return (
    <div className="page studio">
      <div className="row page-title">
        <h1>Sound studio</h1>
        <div className="actions">
          {s.bypass ? (
            <button className="basic" onClick={() => a.patch({ bypass: false })}>
              DSP bypassed · Enable
            </button>
          ) : (
            <span className="scope">{a.system ? 'Spark · System DSP' : 'Vela player'}</span>
          )}
          <button
            className="basic"
            title="Reset imaging and dynamics. Keep headphone correction, spatial scene and EQ."
            onClick={() => set({ ...neutralStudio, phones: v.phones })}
          >
            <RotateCcw />
            Reset studio
          </button>
        </div>
      </div>
      <Monitor a={a} />
      {desktop ? (
        <div className="rack">
          <section className="panel module">
            <div className="row">
              <h2>
                <Orbit />
                Stereo imaging
              </h2>
              <small>{a.system ? 'Spark + player' : 'Player'}</small>
            </div>
            <div className="knobs">{imaging.map(control)}</div>
            <p>
              5.1 and 7.1 files render to headphones automatically. Keep binaural 3D at zero for
              pre-spatialized mixes.
            </p>
          </section>
          <section className="panel module">
            <div className="row">
              <h2>
                <AudioLines />
                Dynamics
              </h2>
              {a.system ? (
                <div className="switcher">
                  <button
                    aria-pressed={!v.systemDynamics}
                    onClick={() => set({ systemDynamics: false })}
                  >
                    Player
                  </button>
                  <button
                    disabled={!a.spark?.plugin}
                    aria-pressed={v.systemDynamics}
                    onClick={() => set({ systemDynamics: true })}
                  >
                    Spark system
                  </button>
                </div>
              ) : (
                <small>Player</small>
              )}
            </div>
            <div className="knobs">{dynamics.map(control)}</div>
            <div className="row limit">
              <ShieldCheck size={17} />
              Smart limiter <code>−1 dBFS</code>
              <Toggle
                label="Stereo sample peak limiter"
                on={v.limit}
                change={(limit) => set({ limit })}
              />
            </div>
            <p>
              {a.system && !a.spark?.plugin ? (
                <>
                  Copy{' '}
                  <button
                    className="dll-link"
                    onClick={() => void invoke('show_plugin').catch(a.report)}
                  >
                    VelaDynamics050.dll
                  </button>{' '}
                  to Equalizer APO’s VSTPlugins folder to use Spark system dynamics.
                </>
              ) : a.system && !v.systemDynamics && a.mode === 'shared' ? (
                'Player dynamics run before Spark EQ. Choose Spark system to limit the processed mix.'
              ) : (
                'Stereo-linked sample peaks with instant attack and no lookahead.'
              )}
            </p>
          </section>
        </div>
      ) : (
        <p>Open the Windows app for Studio processing and output metering.</p>
      )}
      <HeadphoneProfile
        key={a.id}
        rate={a.format?.rate ?? 48000}
        profile={v.phones}
        apply={(phones) => set({ phones })}
      />
      <SparkPreset key={a.id} a={a} curveName="Studio" />
    </div>
  )
}
