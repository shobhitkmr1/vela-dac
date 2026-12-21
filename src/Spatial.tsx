import { useMemo } from 'react'
import {
  Activity,
  AudioLines,
  Check,
  Clapperboard,
  Gamepad2,
  Headphones,
  MicVocal,
  Play,
  Square,
} from 'lucide-react'
import { Stage } from './Stage'
import { Slider, Toggle } from './controls'
import { PresetSelect } from './Equalizer'
import { SparkPreset } from './SparkPreset'
import {
  applyCurve,
  db,
  makeBands,
  matchScene,
  presets,
  read,
  sceneSettings,
  scenes,
  spatialTrim,
  type Band,
  type Spatial,
} from './model'
import type { AudioState } from './useAudio'

const icons = [Activity, Headphones, MicVocal, Clapperboard, Gamepad2]
const notes = ['Beat separation', 'Close listening', 'Concert hall', 'Wide surround', 'Precise stereo']

export function SpatialPage({ a }: { a: AudioState }) {
  const { settings: s, patch } = a
  const p = s.spatial
  const selected = matchScene(p)
  const active = p.enabled && !s.bypass && !!(p.separation || p.depth)
  const demo = a.status.playing && a.tone === 0
  const custom = useMemo(() => read<Record<string, Band[]>>('presets', {}), [])
  const current = useMemo(
    () =>
      Object.keys({ ...presets, ...custom }).find(
        (k) => JSON.stringify(custom[k] ?? makeBands(k)) === JSON.stringify(s.bands),
      ) ?? 'Custom',
    [s.bands, custom],
  )
  const update = (change: Partial<Spatial>) => patch({ spatial: { ...p, ...change } })
  const eq = selected?.eq
  const rate = a.format?.rate ?? 48000
  return (
    <div className={'page spatial-page' + (a.system ? ' has-preset' : '')}>
      <div className="row page-title">
        <h1>Spatial audio</h1>
        <div className="actions">
          <span className="scope">{a.system ? 'Audiocular Spark · System DSP' : 'Vela player'}</span>
          <Toggle
            label="Headphone spatial audio"
            on={p.enabled}
            change={(enabled) => update({ enabled })}
          />
        </div>
      </div>
      {s.bypass && (
        <button className="basic" onClick={() => patch({ bypass: false })}>
          DSP is bypassed · Enable processing
        </button>
      )}
      <section className="panel stage">
        <div className="field-frame">
          <div className="field">
            <Stage space={{ ...p, enabled: active }} reading={a.status.analysis} />
          </div>
          <div className="field-label">
            <span>{active ? 'Spatial stereo' : 'Spatial off'}</span>
            <code>{active ? db(spatialTrim(p)) + ' trim' : 'No spatial trim'}</code>
          </div>
        </div>
        <div className="scene-settings">
          <div>
            <h2>{selected?.name ?? 'Custom space'}</h2>
            <p>{selected?.description ?? 'Adjust the space around the center of your mix.'}</p>
          </div>
          {(
            [
              ['separation', 'Separation'],
              ['depth', 'Room depth'],
            ] as const
          ).map(([key, label]) => (
            <div className="parameter" key={key}>
              <div className="row">
                {label}
                <code>{Math.round(p[key] * 100)}%</code>
              </div>
              <Slider
                value={Math.round(p[key] * 100)}
                min={0}
                max={100}
                step={1}
                label={label}
                change={(v) => update({ enabled: true, [key]: v / 100 })}
              />
            </div>
          ))}
          <div className="row pairing">
            <div>
              <span>EQ profile{s.eq ? '' : ' · Off'}</span>
              <PresetSelect a={a} custom={custom} current={current} />
            </div>
            {eq && (eq !== current || !s.eq) ? (
              <button className="basic" onClick={() => patch(applyCurve(makeBands(eq), s.preamp, rate))}>
                <AudioLines />
                Try {eq}
              </button>
            ) : (
              <span className="paired">
                {eq ? (
                  <>
                    <Check />
                    Paired
                  </>
                ) : (
                  'Custom mix'
                )}
              </span>
            )}
          </div>
        </div>
      </section>
      <SparkPreset key={a.id} a={a} curveName={current} />
      <section className="scene-list" aria-label="Listening modes">
        {scenes.map((scene, i) => {
          const Icon = icons[i]
          const chosen = scene.name === selected?.name && p.enabled
          return (
            <button
              key={scene.name}
              className="panel mode"
              aria-pressed={chosen}
              onClick={() => patch({ spatial: sceneSettings(scene) })}
            >
              <span>
                <Icon />
                {scene.name}
                {chosen && <Check />}
              </span>
              <small>{notes[i]}</small>
            </button>
          )
        })}
      </section>
      <section className="panel demo row">
        <div>
          <h2>
            <Headphones />
            Headphone check
          </h2>
          <p>
            {s.width === 0
              ? 'Stereo width is zero. Raise it in DSP & Filters to hear the spatial effect.'
              : 'Listen for a centered kick and alternating plucks. Use the spatial switch to compare.'}
          </p>
        </div>
        <button
          className="basic"
          disabled={!a.format || a.pending || a.linking}
          onClick={() => void a.demo()}
        >
          {demo ? (
            <>
              <Square />
              Stop demo
            </>
          ) : (
            <>
              <Play />
              Play beat demo · 15 s
            </>
          )}
        </button>
      </section>
    </div>
  )
}
