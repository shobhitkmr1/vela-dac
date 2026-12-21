import { useEffect, useState } from 'react'
import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import { createRoot } from 'react-dom/client'
import {
  AudioLines,
  AudioWaveform,
  ChartNoAxesCombined,
  ChevronDown,
  Cpu,
  FolderOpen,
  Headphones,
  LayoutGrid,
  Music2,
  Pause,
  Power,
  Play,
  Settings,
  SlidersHorizontal,
  Square,
  Orbit,
  X,
} from 'lucide-react'
import { desktop } from './audio'
import { useAudio, type AudioState } from './useAudio'
import { OutputVolume, Select, Slider, Toggle } from './controls'
import { Output, Devices } from './Output'
import { Equalizer } from './Equalizer'
import { Filters } from './Filters'
import { SpatialPage } from './Spatial'
import { clamp, db, rateText, time, read, save } from './model'
import { StudioPage } from './Studio'
import './style.css'
import './studio.css'

const pages = [
  ['Dashboard', LayoutGrid],
  ['Equalizer', SlidersHorizontal],
  ['Spatial', Orbit],
  ['DSP & Filters', Cpu],
  ['Devices', Headphones],
  ['Studio', ChartNoAxesCombined],
] as const

function Transport({ a }: { a: AudioState }) {
  const { status: s, tone, track, duration } = a
  const [scrub, setScrub] = useState<number | null>(null)
  const pos = scrub ?? s.position
  const title = tone === 0 ? 'Beat demo' : tone ? 'Test tone' : track?.name
  function commit() {
    if (scrub !== null) {
      a.seek(scrub)
      setScrub(null)
    }
  }
  return (
    <footer>
      <div className="player wrap">
        <div className="now">
          <div className="art">{tone ? <AudioLines /> : <Music2 />}</div>
          <div className="source">
            <div>
              <b title={title}>{title}</b>
              <ChevronDown size={14} />
            </div>
            <span>
              {tone === 0
                ? 'Stereo  ·  120 BPM'
                : tone
                  ? tone + ' Hz  ·  Sine wave'
                  : track
                    ? rateText(track.rate) +
                      (track.channels && track.channels > 2
                        ? ' · ' + (track.channels - 1) + '.1 surround'
                        : track.bits
                          ? '  ·  ' + track.bits + '-bit'
                          : '')
                    : ''}
            </span>
            <select
              aria-label="Audio source"
              value={tone ?? 'file'}
              onChange={(e) => {
                const v = e.target.value
                if (v === 'open') void a.choose()
                else a.changeSource(v === 'file' ? null : Number(v))
              }}
            >
              {track && <option value="file">{track.name}</option>}
              <option value="0">Beat demo · Stereo</option>
              {[100, 440, 1000].map((n) => (
                <option key={n} value={n}>
                  {n} Hz sine · −30 dBFS
                </option>
              ))}
              <option value="open">Open audio file…</option>
            </select>
          </div>
          <button
            title="Open audio file"
            aria-label="Open audio file"
            className="icon-btn"
            onClick={() => a.choose()}
          >
            <FolderOpen />
          </button>
        </div>
        <div className="transport">
          <button
            className="play"
            title={s.playing ? 'Pause' : 'Play'}
            aria-label={s.playing ? 'Pause' : 'Play'}
            disabled={!a.format || a.pending}
            onClick={() => (s.playing ? a.stop(true) : a.play())}
          >
            {s.playing ? <Pause fill="currentColor" /> : <Play fill="currentColor" />}
          </button>
          <button title="Stop" aria-label="Stop" className="stop icon-btn" onClick={() => a.stop()}>
            <Square fill="currentColor" />
          </button>
          <code>{time(pos)}</code>
          <div
            className="seek"
            onPointerUp={commit}
            onKeyUp={commit}
            onBlur={commit}
            onPointerCancel={() => setScrub(null)}
          >
            <Slider
              label="Playback position"
              value={pos}
              min={0}
              max={duration || 1}
              step={0.01}
              disabled={!duration}
              change={setScrub}
            />
          </div>
          <code>{duration ? time(duration) : '--:--'}</code>
        </div>
        <div className="meters" title="Player peak levels · dBFS">
          {s.peaks.map((v, i) => (
            <div key={i}>
              <code>{i ? 'R' : 'L'}</code>
              <div className="rail">
                <div
                  style={{
                    width: clamp(100 + ((20 * Math.log10(v || 0.0001)) / 60) * 100, 0, 100) + '%',
                  }}
                />
              </div>
            </div>
          ))}
          <code className="peak">{db(Math.max(...s.peaks))}</code>
        </div>
      </div>
    </footer>
  )
}

const trayPages: Record<string, number> = { equalizer: 1, spatial: 2, filters: 3, devices: 4, studio: 5 }
const closeModes = ['taskbar', 'tray', 'quit'] as const
type CloseMode = (typeof closeModes)[number]

function App() {
  const a = useAudio()
  const [oled, setOled] = useState(() => read('oled', false))
  const [accent, setAccent] = useState(() => read('accent', 'mint'))
  const [page, setPage] = useState(0)
  const [selected, select] = useState(4)
  const [preferences, setPreferences] = useState(false)
  const [closeMode, setCloseMode] = useState<CloseMode>(() => {
    const stored = read<CloseMode>('close', 'taskbar')
    return closeModes.includes(stored) ? stored : 'taskbar'
  })
  const [trayAvailable, setTrayAvailable] = useState(true)
  useEffect(() => {
    if (!desktop) return
    let alive = true
    void invoke<boolean>('close_behavior', { mode: closeMode })
      .then((available) => {
        if (!alive) return
        setTrayAvailable(available)
        if (closeMode === 'tray' && !available) setCloseMode('taskbar')
        else save('close', closeMode)
      })
      .catch(a.report)
    return () => {
      alive = false
    }
  }, [closeMode])
  useEffect(() => {
    if (!desktop) return
    const navigation = listen<string>('vela-navigate', ({ payload }) => {
      setPreferences(payload === 'settings')
      if (Object.hasOwn(trayPages, payload)) setPage(trayPages[payload])
    })
    return () => {
      void navigation.then((remove) => remove())
    }
  }, [])
  const [compact, setCompact] = useState(read('compact', false))
  useEffect(() => {
    if (a.spark?.pulse) setPage(2)
  }, [a.spark?.pulse])
  useEffect(() => {
    document.querySelector('main')?.scrollTo(0, 0)
  }, [page])
  useEffect(() => {
    const key = (e: KeyboardEvent) => {
      if (e.key === 'Escape') setPreferences(false)
      if (e.code === 'Space' && e.target === document.body && !document.querySelector('.overlay')) {
        e.preventDefault()
        if (!e.repeat) {
          if (a.status.playing) void a.stop(true)
          else void a.play()
        }
      }
    }
    window.addEventListener('keydown', key)
    return () => window.removeEventListener('keydown', key)
  })
  return (
    <div data-accent={accent} className={'app' + (oled ? ' oled' : '') + (compact ? ' compact' : '')}>
      <header>
        <div className="wrap bar">
          <button className="brand" aria-label="Vela dashboard" onClick={() => setPage(0)}>
            <svg viewBox="0 0 42 36" aria-hidden>
              <path d="M3 11l6 13M11 4l12 27M21 4l5.5 12M39 4L27 31" />
            </svg>
            Vela
          </button>
          <nav>
            {[0, 1, 2, 5, 3, 4].map((i) => {
              const [title, Icon] = pages[i]
              return (
                <button
                  key={title}
                  aria-current={page === i ? 'page' : undefined}
                  onClick={() => setPage(i)}
                >
                  <Icon />
                  {title}
                </button>
              )
            })}
          </nav>
          <div className="actions top-actions">
            <button
              className={a.system ? 'system-label' : ''}
              title={a.system ? 'Audiocular Spark · Windows shared audio' : 'DSP & Filters'}
              onClick={() => setPage(3)}
            >
              {a.system ? (a.syncError ? 'Sync failed' : a.saving ? 'Syncing…' : 'System DSP') : 'DSP'}
            </button>
            <Toggle
              label={a.system ? 'System DSP processing' : 'DSP processing'}
              on={!a.settings.bypass}
              change={(on) => a.patch({ bypass: !on })}
            />
            <span className="divider" />
            <button
              title="Settings"
              aria-label="Settings"
              className="icon-btn"
              onClick={() => setPreferences(true)}
            >
              <Settings />
            </button>
          </div>
        </div>
      </header>
      <main>
        <div className={'wrap content ' + (page === 0 ? 'dashboard' : '')}>
          {page === 0 && (
            <div className="summary">
              <Output a={a} manage={() => setPage(4)} />
              <OutputVolume a={a} />
            </div>
          )}
          {page <= 1 && (
            <Equalizer
              a={a}
              expanded={page === 1}
              expand={() => setPage(page === 1 ? 0 : 1)}
              selected={selected}
              select={select}
              spatial={() => setPage(2)}
            />
          )}
          {page === 2 && <SpatialPage a={a} />}
          {page === 3 && <Filters a={a} />}
          {page === 4 && <Devices a={a} />}
          {page === 5 && <StudioPage a={a} />}
        </div>
      </main>
      <Transport a={a} />
      {a.notice && (
        <div className="notice" role="status">
          {a.notice}
          <button className="icon-btn" aria-label="Dismiss" onClick={() => a.report('')}>
            <X />
          </button>
        </div>
      )}
      {preferences && (
        <div className="overlay" onClick={() => setPreferences(false)}>
          <section
            className="panel modal stack"
            role="dialog"
            aria-label="Settings"
            onClick={(e) => e.stopPropagation()}
          >
            <div className="row">
              <h2>
                <Settings />
                Settings
              </h2>
              <button className="icon-btn" aria-label="Close" onClick={() => setPreferences(false)}>
                <X />
              </button>
            </div>
            {desktop && (
              <div className="taskbar-preference">
                <div className="row">
                  When I close Vela
                  <Select
                    label="When I close Vela"
                    value={closeMode}
                    onChange={(next) => setCloseMode(next as CloseMode)}
                  >
                    <option value="taskbar">Keep on taskbar</option>
                    {trayAvailable && <option value="tray">Hide to tray</option>}
                    <option value="quit">Quit Vela</option>
                  </Select>
                </div>
                <p>
                  {closeMode === 'quit'
                    ? 'Closing Vela stops playback and restores your reconnect preset if enabled.'
                    : trayAvailable
                      ? 'Playback continues in the background. Right-click Vela beside the clock for shortcuts or to quit.'
                      : 'The tray is unavailable. Reopen Vela from the taskbar.'}
                </p>
              </div>
            )}
            <div className="row">
              OLED black
              <Toggle
                label="OLED black"
                on={oled}
                change={(n) => {
                  setOled(n)
                  save('oled', n)
                }}
              />
            </div>
            <div className="row">
              Accent color
              <div className="swatches">
                {['mint', 'ice', 'lilac', 'amber'].map((name) => (
                  <button
                    key={name}
                    title={name}
                    aria-label={name + ' accent'}
                    data-accent={name}
                    aria-pressed={accent === name}
                    onClick={() => {
                      setAccent(name)
                      save('accent', name)
                    }}
                  />
                ))}
              </div>
            </div>
            <div className="row">
              Compact layout
              <Toggle
                label="Compact layout"
                on={compact}
                change={(n) => {
                  setCompact(n)
                  save('compact', n)
                }}
              />
            </div>
            <div className="row">
              {a.system ? 'Bypass Spark system DSP' : 'Bypass all player DSP'}
              <Toggle
                label={a.system ? 'Bypass Spark system DSP' : 'Bypass all player DSP'}
                on={a.settings.bypass}
                change={(bypass) => a.patch({ bypass })}
              />
            </div>
            <hr />
            <div className="row">
              <h2>
                <AudioWaveform />
                Vela 0.5.1
              </h2>
              {desktop && (
                <button
                  className="basic"
                  disabled={a.saving || a.presetBusy || a.linking}
                  onClick={() => void invoke('quit_vela').catch(a.report)}
                >
                  <Power />
                  Quit Vela
                </button>
              )}
            </div>
            <p>
              {desktop
                ? 'Windows audio engine · WASAPI / ASIO'
                : 'Web Audio · Use the desktop app for DAC control.'}
            </p>
            <p>
              Space plays or pauses. Drag the volume dial vertically. Open an audio file with the folder
              button. Settings and EQ presets stay on this device.
            </p>
            <p>
              Test tones play for 15 seconds at −30 dBFS before processing. Check your listening level
              first.
            </p>
          </section>
        </div>
      )}
    </div>
  )
}
createRoot(document.getElementById('root')!).render(<App />)
