import {
  AudioLines,
  Cable,
  Check,
  ChevronDown,
  CircleHelp,
  Cpu,
  Headphones,
  MonitorSpeaker,
  RefreshCw,
  Settings2,
  Usb,
  Volume2,
  VolumeX,
} from 'lucide-react'
import { audio, desktop } from './audio'
import { Select, Slider } from './controls'
import { bitText, rateText, signed, type Mode } from './model'
import type { AudioState } from './useAudio'

export const deviceName = (name: string) =>
  name.replace(/^(Speakers|Headphones|Line Out|Digital Audio) \((.+)\)$/i, '$2')
function FormatPicker({ a }: { a: AudioState }) {
  const { mode, inventory, format: f, formats, probing } = a
  const rates = [...new Set(formats.map((x) => x.rate))]
  const depths = formats.filter((x) => x.rate === f?.rate)
  return (
    <div className="format-grid">
      <label>
        Audio driver
        <Select
          value={mode}
          label="Audio driver"
          onChange={(next) => a.changeMode(next as Mode)}
          disabled={!desktop}
        >
          <option value="shared">{desktop ? 'WASAPI Shared' : 'Web Audio'}</option>
          {desktop && (
            <>
              <option value="exclusive" disabled={!a.device}>
                WASAPI Exclusive
              </option>
              <option value="asio" disabled={!inventory.asio.length}>
                ASIO{!inventory.asio.length ? ' · unavailable' : ''}
              </option>
            </>
          )}
        </Select>
      </label>
      <label
        title={
          mode === 'shared'
            ? 'The shared mix follows the system format. Use WASAPI Exclusive to select a stream format.'
            : ''
        }
      >
        Sample rate
        <Select
          label="Sample rate"
          value={f?.rate || ''}
          disabled={mode === 'shared' || rates.length < 2}
          onChange={(n) => {
            const list = formats.filter((fmt) => fmt.rate === Number(n))
            a.changeFormat(list.find((x) => x.bits === f?.bits) ?? list[0])
          }}
        >
          {mode === 'shared' || !f ? (
            <option value={f?.rate || ''}>
              {probing ? 'Checking…' : f ? rateText(f.rate) : 'Unavailable'}
            </option>
          ) : (
            rates.map((n) => (
              <option key={n} value={n}>
                {rateText(n)}
              </option>
            ))
          )}
        </Select>
      </label>
      <label>
        Bit depth
        <Select
          label="Bit depth"
          value={f?.bits || ''}
          disabled={mode !== 'exclusive' || depths.length < 2}
          onChange={(n) => a.changeFormat(depths.find((x) => x.bits === Number(n))!)}
        >
          {mode !== 'exclusive' || !f ? (
            <option value={f?.bits || ''}>
              {probing ? 'Checking…' : f ? bitText(f) : 'Unavailable'}
            </option>
          ) : (
            depths.map((fmt) => (
              <option key={fmt.bits} value={fmt.bits}>
                {bitText(fmt)}
              </option>
            ))
          )}
        </Select>
      </label>
    </div>
  )
}
export function Output({ a, manage }: { a: AudioState; manage: () => void }) {
  const { inventory, mode, device: d, driver, format: f } = a
  const asio = mode === 'asio'
  const name = asio ? driver : d ? deviceName(d.name) : 'No output found'
  const connected = asio ? !!f : !!d
  return (
    <section className="panel output">
      <div className="device-art">
        <img src="/dac.png" alt="" draggable={false} />
      </div>
      <div className="output-head">
        <div className="kicker">
          <Headphones size={16} />
          Active output
        </div>
        <div className="device-title">
          <h1 title={name}>{name}</h1>
          <ChevronDown size={21} />
          <select
            value={asio ? 'a' + driver : 'w' + a.id}
            aria-label="Output device"
            onChange={(e) => {
              const value = e.currentTarget.value
              if (value === 'manage') manage()
              else a.changeMode(value[0] === 'a' ? 'asio' : asio ? 'shared' : mode, value.slice(1))
            }}
          >
            {!asio && !d && (
              <option value={'w' + a.id} disabled>
                No active output
              </option>
            )}
            {inventory.devices.map((item) => (
              <option key={item.id} value={'w' + item.id}>
                {item.name}
              </option>
            ))}
            {inventory.asio.map((n) => (
              <option key={n} value={'a' + n}>
                {n} · ASIO
              </option>
            ))}
            <option value="manage">Manage devices…</option>
          </select>
        </div>
        <div className="device-info">
          <span className={connected ? 'connected' : 'offline'}>
            <i />
            {!desktop ? 'Ready' : connected ? 'Connected' : a.probing ? 'Checking' : 'Offline'}
          </span>
          <span>
            {!asio && d?.usb ? <Usb /> : <AudioLines />}
            {asio ? 'ASIO' : d?.usb ? 'USB DAC' : desktop ? 'Windows' : 'Browser'}
          </span>
          {f && <span>{f.channels === 2 ? 'Stereo' : f.channels + ' ch'}</span>}
        </div>
      </div>
      <FormatPicker a={a} />
    </section>
  )
}

export function Devices({ a }: { a: AudioState }) {
  const { inventory, mode, level, device: d } = a
  return (
    <div className="page">
      <div className="page-title row">
        <h1>Devices</h1>
        <button className="basic" disabled={a.scanning} onClick={() => void a.refresh(true)}>
          <RefreshCw className={a.scanning ? 'spin' : ''} />
          Refresh
        </button>
      </div>
      <div className="two">
        <section className="panel stack">
          <h2>
            <MonitorSpeaker />
            Playback devices
          </h2>
          {!inventory.devices.length && <p>Connect a Windows audio endpoint, then refresh.</p>}
          {inventory.devices.map((x) => (
            <button
              className={'device-row' + (x.id === a.id && mode !== 'asio' ? ' active' : '')}
              key={x.id}
              onClick={() => a.changeMode('shared', x.id)}
            >
              {x.usb ? <Usb /> : <Headphones />}
              <div>
                <b>{x.name}</b>
                <span>
                  {[
                    x.usb ? 'USB' : desktop ? 'Windows' : 'Browser',
                    x.mix ? rateText(x.mix.rate) : 'Unknown format',
                    x.default ? 'Default' : null,
                  ]
                    .filter(Boolean)
                    .join(' · ')}
                </span>
              </div>
              {x.id === a.id && mode !== 'asio' && <Check />}
            </button>
          ))}
          <hr />
          <h2>
            <Cpu />
            ASIO drivers
          </h2>
          {inventory.asio.map((n) => (
            <button
              className={'device-row' + (n === a.driver && mode === 'asio' ? ' active' : '')}
              key={n}
              onClick={() => a.changeMode('asio', n)}
            >
              <Cable />
              <div>
                <b>{n}</b>
                <span>Outputs 1 + 2</span>
              </div>
              {a.driver === n && mode === 'asio' && <Check />}
            </button>
          ))}
          {!inventory.asio.length && (
            <p>
              {desktop
                ? 'No ASIO driver detected. Install the 64-bit ASIO driver from your DAC manufacturer to use this mode.'
                : 'ASIO is available in the Windows desktop app.'}
            </p>
          )}
        </section>
        <div className="stack plain">
          <section className="panel stack">
            <h2>
              <Settings2 />
              Stream format
            </h2>
            <FormatPicker a={a} />
            <p>
              {!desktop
                ? 'Launch the Windows app for hardware volume, device selection and native output formats.'
                : mode === 'shared'
                  ? 'Shared mode follows the Windows mix format. Choose WASAPI Exclusive to select a supported rate and bit depth for Vela playback.'
                  : mode === 'exclusive'
                    ? 'Exclusive playback reserves the output until you pause or stop. The selected format applies to Vela only.'
                    : 'ASIO uses the driver’s sample type and preferred buffer size. Stop playback before opening the driver panel.'}
            </p>
            {mode === 'asio' && (
              <button
                className="basic"
                disabled={a.status.playing || a.probing}
                onClick={() =>
                  audio
                    .panel(a.driver)
                    .then(() => a.refresh(true))
                    .catch(a.report)
                }
              >
                Driver control panel
              </button>
            )}
          </section>
          {mode !== 'asio' && (
            <section className="panel stack">
              <div className="row">
                <h2>
                  <Volume2 />
                  Windows volume
                </h2>
                {level && (
                  <button className="basic" onClick={() => a.endpoint(undefined, !level.muted)}>
                    {level.muted ? <Volume2 /> : <VolumeX />}
                    {level.muted ? 'Unmute' : 'Mute'}
                  </button>
                )}
              </div>
              {level ? (
                <>
                  <div className="row">
                    <p>
                      {level.hardware ? 'Hardware volume' : 'Endpoint volume'} · {signed(level.db)} dB
                    </p>
                    <code>{Math.round(level.scalar * 100)}%</code>
                  </div>
                  <Slider
                    label="Windows endpoint volume"
                    value={Math.round(level.scalar * 100)}
                    min={0}
                    max={100}
                    step={1}
                    change={(n) => a.endpoint(n / 100)}
                  />
                  <p>Changes the Windows volume for all apps using this output.</p>
                </>
              ) : (
                <p>This output does not expose Windows volume here.</p>
              )}
              {d?.hardware && <code className="hardware">{d.hardware}</code>}
            </section>
          )}
          {a.status.playing && (
            <section className="panel stack">
              <h2>
                <CircleHelp />
                Stream diagnostics
              </h2>
              <code>
                {a.status.buffer} frames · {a.status.underruns} underruns
              </code>
            </section>
          )}
        </div>
      </div>
    </div>
  )
}
