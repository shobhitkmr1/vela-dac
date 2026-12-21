import { useState } from 'react'
import { AudioWaveform, Cable, Cpu, MonitorSpeaker, Radio, RotateCcw } from 'lucide-react'
import { audio } from './audio'
import { Select, Slider, Toggle } from './controls'
import { defaults, signed, type Settings } from './model'
import type { AudioState } from './useAudio'

function SparkRouting({ a }: { a: AudioState }) {
  const { spark, settings: s } = a
  if (!spark) return null
  const rate = a.device?.mix?.rate
  const phase =
    s.method === 'fir' && s.pass !== 'off' && !s.bypass && rate
      ? (128000 / rate).toFixed(2) + ' ms FIR group delay'
      : 'No added block delay'
  const status = a.linking
    ? 'Updating…'
    : a.syncError
      ? 'Sync failed'
      : a.saving
        ? 'Syncing…'
        : !spark.installed
          ? 'Setup needed'
          : !spark.attached
            ? 'Check device'
            : a.system
              ? s.bypass
                ? 'Bypassed'
                : 'Linked'
              : spark.linked
                ? 'Check profile'
                : 'Player only'
  const message = !spark.installed
    ? 'Install Equalizer APO and select the Spark in Device Selector.'
    : !spark.attached
      ? 'Check the Spark in Equalizer APO Device Selector and enable Audio enhancements in Windows.'
      : a.system
        ? 'Applies to shared Windows audio, even when Vela is closed. Player volume and mute stay local.'
        : spark.linked
          ? 'The linked profile is missing or invalid. Unlink and re-enable system processing.'
          : 'Apply spatial audio, EQ, filters, gain, balance and width to shared audio on the Spark.'
  return (
    <section className="panel spark-routing">
      <div className="spark-symbol">
        <MonitorSpeaker />
      </div>
      <div className="spark-copy">
        <h2>
          System-wide DSP<span> Audiocular Spark</span>
        </h2>
        <p>{message}</p>
        {a.system && <p>{phase} · WASAPI Exclusive and ASIO bypass Windows effects.</p>}
        {a.syncError && <p role="alert">{a.syncError}</p>}
      </div>
      <div className="actions">
        {a.syncError && a.system && (
          <button className="basic" onClick={a.pushProfile}>
            Retry
          </button>
        )}
        <code>{status}</code>
        <Toggle
          label="Link system-wide DSP to Audiocular Spark"
          on={spark.linked}
          disabled={a.linking || (!spark.linked && !spark.attached)}
          change={(on) => void a.linkSpark(on)}
        />
      </div>
    </section>
  )
}

function Hardware({ a }: { a: AudioState }) {
  const ports = a.inventory.ports
  const [model, setModel] = useState('ADI-2 DAC')
  const [port, setPort] = useState('')
  const [index, setIndex] = useState(0)
  const selected = ports.includes(port) ? port : ports[0]
  return (
    <section className="panel stack">
      <h2>
        <Cable />
        Hardware filter
      </h2>
      {!ports.length ? (
        <>
          <p>
            No compatible hardware filter port detected. Vela supports line-output filter commands on RME
            ADI-2 devices with MIDI control enabled.
          </p>
          <button className="basic" onClick={() => a.refresh(true)} disabled={a.scanning}>
            {a.scanning ? 'Scanning…' : 'Rescan MIDI ports'}
          </button>
        </>
      ) : (
        <>
          <label>
            RME MIDI output
            <Select label="RME MIDI output" value={selected} onChange={setPort}>
              {ports.map((p) => (
                <option key={p}>{p}</option>
              ))}
            </Select>
          </label>
          <label>
            Hardware model
            <Select label="Hardware model" value={model} onChange={setModel}>
              {['ADI-2 DAC', 'ADI-2 Pro', 'ADI-2/4 Pro'].map((m) => (
                <option key={m}>{m}</option>
              ))}
            </Select>
          </label>
          <label>
            Line output filter
            <Select label="Line output filter" value={index} onChange={(v) => setIndex(Number(v))}>
              {['SD Sharp', 'SD Slow', 'Sharp', 'Slow'].map((m, i) => (
                <option key={m} value={i}>
                  {m}
                </option>
              ))}
            </Select>
          </label>
          <p>
            Confirm the MIDI port and model on your DAC. This sends a hardware command independently of
            Vela playback.
          </p>
          <button
            className="primary"
            onClick={() =>
              audio
                .filter(selected, model, index)
                .then(() => a.report('Filter command sent. Check the DAC display to confirm.'))
                .catch(a.report)
            }
          >
            Send filter
          </button>
        </>
      )}
    </section>
  )
}

export function Filters({ a }: { a: AudioState }) {
  const { settings: s, patch } = a
  const rate = a.format?.rate ?? 48000
  const max = Math.min(20000, rate / 2 - 1)
  return (
    <div className="page">
      <div className="row page-title">
        <h1>DSP & filters</h1>
        <button
          className="basic"
          onClick={() =>
            patch({
              preamp: 0,
              balance: 0,
              width: 1,
              spatial: defaults.spatial,
              pass: 'off',
              method: 'iir',
              cutoff: Math.min(10000, max),
            })
          }
        >
          <RotateCcw />
          Reset DSP
        </button>
      </div>
      <SparkRouting a={a} />
      {s.bypass && (
        <button className="basic" onClick={() => patch({ bypass: false })}>
          DSP is bypassed · Enable processing
        </button>
      )}
      <div className="two">
        <div className="stack plain">
          <section className="panel stack">
            <h2>
              <AudioWaveform />
              Stereo processing
            </h2>
            {(
              [
                ['preamp', 'Preamp gain', -30, 12, 0.5, signed(s.preamp) + ' dB'],
                [
                  'balance',
                  'Balance',
                  -1,
                  1,
                  0.01,
                  s.balance === 0
                    ? 'Center'
                    : (s.balance < 0 ? 'L ' : 'R ') + Math.round(100 * Math.abs(s.balance)) + '%',
                ],
                ['width', 'Stereo width', 0, 2, 0.01, Math.round(100 * s.width) + '%'],
              ] as const
            ).map(([key, label, min, max, step, text]) => (
              <div className="parameter" key={key}>
                <div className="row">
                  {label}
                  <code>{text}</code>
                </div>
                <Slider
                  label={label}
                  value={s[key]}
                  min={min}
                  max={max}
                  step={step}
                  change={(v) => patch({ [key]: v })}
                />
              </div>
            ))}
          </section>
          <section className="panel stack">
            <h2>
              <Radio />
              Signal path
            </h2>
            <div className="route">
              {[
                a.system ? 'Windows mix' : 'Source',
                ...(s.bypass
                  ? []
                  : [
                      ...(s.spatial.enabled && (s.spatial.separation || s.spatial.depth) ? ['3D'] : []),
                      'Stereo',
                      ...(s.eq ? ['EQ'] : []),
                      ...(s.pass === 'off' ? [] : [s.method.toUpperCase()]),
                      'Gain',
                    ]),
                ...(a.system ? ['Spark'] : ['Volume', 'Out']),
              ].map((step) => (
                <span key={step}>{step}</span>
              ))}
            </div>
            <p>
              {a.system
                ? 'Use the top DSP switch to bypass the Spark profile for every shared app. Exclusive playback uses Vela’s own processing.'
                : 'Vela processes its own files and test tones. Windows endpoint volume is under Devices.'}
            </p>
          </section>
        </div>
        <div className="stack plain">
          <section className="panel stack">
            <h2>
              <Cpu />
              Digital filter
            </h2>
            <div className="two-fields">
              <label>
                Filter response
                <Select
                  label="Filter response"
                  value={s.pass}
                  onChange={(pass) => patch({ pass: pass as Settings['pass'] })}
                >
                  <option value="off">Off</option>
                  <option value="low">Low-pass</option>
                  <option value="high">High-pass</option>
                </Select>
              </label>
              <label>
                Filter design
                <Select
                  label="Filter design"
                  value={s.method}
                  onChange={(method) => patch({ method: method as Settings['method'] })}
                >
                  <option value="iir">IIR · Butterworth</option>
                  <option value="fir">FIR · Linear phase</option>
                </Select>
              </label>
            </div>
            <div className="parameter">
              <div className="row">
                Cutoff frequency<code>{s.cutoff} Hz</code>
              </div>
              <Slider
                label="Cutoff frequency"
                min={20}
                max={max}
                step={1}
                value={s.cutoff}
                change={(cutoff) => patch({ cutoff })}
              />
            </div>
            <p>
              {s.method === 'iir'
                ? 'Second-order Butterworth filter with a 12 dB per octave roll-off.'
                : '257 taps · ' +
                  (128000 / rate).toFixed(2) +
                  ' ms group delay. Low cutoffs have a broader transition at high sample rates.'}
            </p>
          </section>
          <Hardware a={a} />
        </div>
      </div>
    </div>
  )
}
