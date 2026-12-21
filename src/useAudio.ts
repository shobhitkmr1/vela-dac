import { useEffect, useRef, useState } from 'react'
import { audio, desktop } from './audio'
import {
  defaults,
  scenes,
  sceneSettings,
  idle,
  keyOf,
  playerSettings,
  systemProfile,
  recallDSP,
  type SparkCommand,
  read,
  save,
  type Inventory,
  type Mode,
  type Format,
  type Settings,
  type Track,
  type Volume,
} from './model'

const stored = read<Settings>('settings', defaults)
const initial: Settings = { ...defaults, ...stored, volume: Math.min(0.65, stored.volume) }
export function useAudio() {
  const [inventory, setInventory] = useState<Inventory>({ devices: [], asio: [], ports: [] })
  const [id, setId] = useState(read('device', ''))
  const [mode, setMode] = useState<Mode>('shared')
  const [driver, setDriver] = useState('')
  const [formats, setFormats] = useState<Format[]>([])
  const [formatKey, setFormatKey] = useState('')
  const [probing, setProbing] = useState(false)
  const [scanning, setScanning] = useState(false)
  const [settings, setSettings] = useState(initial)
  const [track, setTrack] = useState<Track | null>(null)
  const [tone, setTone] = useState<number | null>(440)
  const [status, setStatus] = useState(idle)
  const [notice, setNotice] = useState('')
  const [level, setLevel] = useState<Volume | null>(null)
  const [revision, setRevision] = useState(0)
  const [pending, setPending] = useState(false)
  const [playback, setPlayback] = useState(0)
  const [linking, setLinking] = useState(false)
  const [saving, setSaving] = useState(false)
  const [presetBusy, setPresetBusy] = useState(false)
  const [syncError, setSyncError] = useState('')
  const requested = useRef(false)
  const previousLink = useRef('')
  const previousProfile = useRef('')
  const restoreSelection = useRef('')
  const previousOutputs = useRef<Set<string> | null>(null)
  const manualOutput = useRef(false)
  const writes = useRef(0)
  const queue = useRef(Promise.resolve())
  const revisionSent = useRef(0)
  const exclusiveFormats = useRef(new Map<string, Format[]>())
  const activeOutput = useRef(id)
  activeOutput.current = id
  const operation = useRef(0)
  const reading = useRef(false)
  const mutating = useRef(0)
  const device = inventory.devices.find((d) => d.id === id)
  const spark = mode === 'asio' ? null : device?.spark
  const system = !!(spark?.linked && spark.attached && spark.profile)
  const systemId = system ? id : ''
  const session = systemId ? systemId + '/' + spark?.epoch : ''
  const local = playerSettings(settings, mode, system)
  const profileKey = JSON.stringify(systemProfile(settings))
  const route = mode === 'asio' ? driver : id
  const format = mode === 'shared' ? device?.mix : formats.find((f) => keyOf(f) === formatKey)
  const duration = tone !== null ? 15 : (track?.duration ?? 0)
  const report = (e: unknown) => setNotice(e instanceof Error ? e.message : String(e))
  const patch = (changes: Partial<Settings>) => setSettings((prev) => ({ ...prev, ...changes }))

  async function refresh(manual = false) {
    if (reading.current) return
    reading.current = true
    if (manual) setScanning(true)
    try {
      const before = writes.current
      const next = await audio.scan()
      if (before !== writes.current) return
      // A Spark can be unplugged at launch. Return an idle player to the
      // linked endpoint on arrival unless the listener picked another output.
      const arrived = next.devices.find(
        (d) =>
          d.spark?.linked &&
          d.spark.attached &&
          d.spark.preset?.auto &&
          previousOutputs.current &&
          !previousOutputs.current.has(d.id),
      )
      previousOutputs.current = new Set(next.devices.map((d) => d.id))
      if (arrived && !manualOutput.current) restoreSelection.current = arrived.id
      if (
        systemId &&
        activeOutput.current === systemId &&
        spark?.preset?.auto &&
        !next.devices.some((d) => d.id === systemId)
      )
        restoreSelection.current = systemId
      if (
        restoreSelection.current &&
        !status.playing &&
        !pending &&
        mode === 'shared' &&
        next.devices.some(
          (d) => d.id === restoreSelection.current && d.spark?.linked && d.spark.preset?.auto,
        )
      ) {
        setId(restoreSelection.current)
        restoreSelection.current = ''
      }
      if (!requested.current) {
        const target = next.devices.find((d) => d.spark?.requested || d.spark?.pulse)
        if (target) setId(target.id)
      }
      for (const key of exclusiveFormats.current.keys()) {
        if (manual || !next.devices.some((d) => d.id === key)) exclusiveFormats.current.delete(key)
      }
      setInventory(next)
      if (manual && !status.playing) setRevision((r) => r + 1)
    } catch (e) {
      report(e)
    } finally {
      reading.current = false
      setScanning(false)
    }
  }
  const latestRefresh = useRef(refresh)
  latestRefresh.current = refresh
  useEffect(() => {
    void latestRefresh.current()
    if (!desktop) return
    const timer = setInterval(() => {
      if (!document.hidden) void latestRefresh.current()
    }, 5000)
    const scan = () => void latestRefresh.current()
    window.addEventListener('focus', scan)
    return () => {
      clearInterval(timer)
      window.removeEventListener('focus', scan)
    }
  }, [])
  useEffect(() => {
    if (mode !== 'asio' && !device && (inventory.devices.length || status.playing)) {
      if (status.playing) {
        void stop()
        report('Output disconnected. Playback stopped.')
      }
      setId(inventory.devices[0]?.id ?? '')
      setMode('shared')
    }
    if (mode === 'asio' && driver && !inventory.asio.includes(driver)) {
      void stop()
      setMode('shared')
      setDriver('')
      report('ASIO driver disconnected.')
    }
    if (!mutating.current) setLevel(device?.volume ?? null)
  }, [inventory, id, mode, driver])

  // Read the endpoint's last profile once on entry. Polling must never undo
  // a drag that is waiting for a disk write.
  useEffect(() => {
    const pulse = spark?.pulse && !requested.current
    if ((spark?.requested || pulse) && !requested.current) {
      requested.current = true
      if (spark && !spark.linked && spark.attached) void linkSpark(true)
    }
    if (previousLink.current === session) return
    previousLink.current = session
    setSyncError('')
    if (!systemId || !spark?.profile) return
    previousProfile.current = JSON.stringify(systemProfile(spark.profile))
    setSettings((prev) => ({
      ...recallDSP(spark.profile!, prev),
      ...(pulse ? { spatial: sceneSettings(scenes[0]) } : {}),
    }))
  }, [session, spark?.requested, spark?.pulse, spark?.attached])

  function pushProfile() {
    if (!systemId || !spark) return
    const ticket = ++revisionSent.current
    previousProfile.current = profileKey
    setSaving(true)
    queue.current = queue.current
      .then(async () => {
        if (ticket !== revisionSent.current) return
        // Batch slider events. This only paces config reloads, never audio.
        await new Promise((resolve) =>
          setTimeout(resolve, settings.method === 'fir' && settings.pass !== 'off' ? 125 : 55),
        )
        if (previousLink.current !== session || ticket !== revisionSent.current) return
        const info = await audio.spark(systemId, 'update', settings, spark.epoch)
        writes.current++
        setInventory((prev) => ({
          ...prev,
          devices: prev.devices.map((d) => (d.id === systemId ? { ...d, spark: info } : d)),
        }))
        if (ticket === revisionSent.current) setSyncError('')
      })
      .catch((e) => {
        if (ticket === revisionSent.current) {
          setSyncError(String(e))
          report(e)
        }
      })
      .finally(() => {
        if (ticket === revisionSent.current) setSaving(false)
      })
  }
  useEffect(() => {
    if (
      systemId &&
      previousLink.current === session &&
      previousProfile.current !== profileKey &&
      !linking
    )
      pushProfile()
  }, [profileKey])

  async function sparkPreset(command: SparkCommand) {
    if (!systemId || !spark || presetBusy || linking || saving) return false
    setPresetBusy(true)
    try {
      await queue.current
      if (previousLink.current !== session) return false
      const info = await audio.preset(systemId, command, spark.epoch)
      writes.current++
      setInventory((prev) => ({
        ...prev,
        devices: prev.devices.map((d) => (d.id === systemId ? { ...d, spark: info } : d)),
      }))
      if (info.profile && previousLink.current === session && activeOutput.current === systemId) {
        previousProfile.current = JSON.stringify(systemProfile(info.profile))
        setSettings((prev) => recallDSP(info.profile!, prev))
        setSyncError('')
      }
      return true
    } catch (e) {
      report(e)
      return false
    } finally {
      setPresetBusy(false)
    }
  }

  async function linkSpark(on: boolean) {
    if (!spark || linking) return
    setLinking(true)
    try {
      if (status.playing || pending) await stop(true)
      await queue.current
      const info = await audio.spark(id, on ? 'link' : 'unlink', settings, spark.epoch)
      writes.current++
      setInventory((prev) => ({
        ...prev,
        devices: prev.devices.map((d) => (d.id === id ? { ...d, spark: info } : d)),
      }))
      setSyncError('')
      report(
        on
          ? 'System-wide DSP linked to Audiocular Spark.'
          : 'Spark unlinked. Vela processing is now local.',
      )
    } catch (e) {
      report(e)
      setSyncError(String(e))
    } finally {
      setLinking(false)
    }
  }
  useEffect(() => {
    if (id && !restoreSelection.current) save('device', id)
    if (!desktop || !id || !device?.volume) return
    let valid = true
    const timer = setInterval(() => {
      if (!mutating.current && !document.hidden)
        audio
          .endpoint(id)
          .then((l) => {
            if (valid && !mutating.current) setLevel(l)
          })
          .catch(() => {})
    }, 1500)
    return () => {
      clearInterval(timer)
      valid = false
    }
  }, [id, !!device?.volume])
  const volumeChain = useRef(Promise.resolve())
  function endpoint(scalar?: number, muted?: boolean) {
    if (!level) return
    setLevel({ ...level, scalar: scalar ?? level.scalar, muted: muted ?? level.muted })
    const ticket = ++mutating.current
    volumeChain.current = volumeChain.current.then(async () => {
      if (ticket !== mutating.current && scalar !== undefined) return
      try {
        const result = await audio.endpoint(id, scalar, muted)
        if (ticket === mutating.current && activeOutput.current === id) setLevel(result)
      } catch (e) {
        report(e)
        void refresh()
      } finally {
        if (ticket === mutating.current) mutating.current = 0
      }
    })
  }
  useEffect(() => {
    setFormats([])
    if (mode === 'shared' || !route) {
      setProbing(false)
      return
    }
    let valid = true
    setProbing(true)
    const cached = mode === 'exclusive' && exclusiveFormats.current.get(route)
    const result = cached ? Promise.resolve(cached) : audio.formats(route, mode)
    result
      .then((list) => {
        if (!valid) return
        setFormats(list)
        if (!list.length) throw new Error('The driver reported no compatible stereo formats.')
        if (mode === 'exclusive') exclusiveFormats.current.set(route, list)
        const preferred =
          list.find((f) => keyOf(f) === read('format.' + route, '')) ??
          (mode === 'exclusive' ? list.find((f) => f.rate === 48000 && f.bits === 24) : null) ??
          list[0]
        setFormatKey(keyOf(preferred))
      })
      .catch((e) => {
        if (valid) report(e)
      })
      .finally(() => {
        if (valid) setProbing(false)
      })
    return () => {
      valid = false
    }
  }, [mode, route, revision])

  useEffect(() => {
    save('settings', settings)
  }, [settings])
  const changes = useRef(Promise.resolve())
  const generation = useRef(0)
  useEffect(() => {
    const current = ++generation.current
    if (!status.playing) return
    // Coalesce pointer events when IPC is busy and preserve the last edit.
    changes.current = changes.current
      .then(async () => {
        if (current === generation.current) await audio.update(local)
      })
      .catch(report)
  }, [settings, status.playing, system])
  useEffect(() => {
    if (!format) return
    if (settings.cutoff >= format.rate / 2) patch({ cutoff: Math.min(20000, format.rate * 0.45) })
  }, [format?.rate])

  async function stop(pause = false) {
    operation.current++
    setPending(false)
    setStatus(pause ? { ...idle, position: status.position } : idle)
    try {
      await audio.stop()
    } catch (e) {
      report(e)
    }
  }
  async function play(position = status.position, source = tone) {
    if (!format || !route || pending || linking) return
    const ticket = ++operation.current
    const offset = duration && position >= duration ? 0 : position
    setPending(true)
    setNotice('')
    try {
      await audio.play({
        mode,
        id: route,
        rate: format.rate,
        bits: format.bits,
        settings: local,
        tone: source,
        offset,
      })
      if (ticket === operation.current) {
        setPlayback(ticket)
        setStatus({ ...idle, playing: true, position: offset })
      }
    } catch (e) {
      report(e)
      setStatus(idle)
    } finally {
      if (ticket === operation.current) setPending(false)
    }
  }
  useEffect(() => {
    if (!status.playing) return
    const ticket = operation.current
    let waiting = false
    const timer = setInterval(async () => {
      if (waiting) return
      waiting = true
      try {
        const s = await audio.status()
        if (operation.current !== ticket) return
        if (s.error) report(s.error)
        setStatus(s.playing ? s : idle)
      } catch (e) {
        report(e)
        void stop()
      } finally {
        waiting = false
      }
    }, 65)
    return () => clearInterval(timer)
  }, [status.playing, playback])
  function changeMode(next: Mode, deviceId?: string) {
    restoreSelection.current = ''
    manualOutput.current = true
    if (next === mode && (!deviceId || deviceId === route)) return
    void stop()
    setFormats([])
    if (next === 'asio') setDriver(deviceId || driver || inventory.asio[0])
    else if (deviceId) setId(deviceId)
    setMode(next)
    setNotice('')
  }
  function changeFormat(f: Format) {
    void stop()
    save('format.' + route, keyOf(f))
    setFormatKey(keyOf(f))
  }
  function changeSource(hz: number | null) {
    void stop()
    setTone(hz)
  }
  async function demo() {
    const end = tone === 0 && status.playing
    await stop()
    if (end) return
    setTone(0)
    await play(0, 0)
  }
  async function choose() {
    try {
      const file = await audio.choose()
      if (file) {
        changeSource(null)
        setTrack(file)
      }
    } catch (e) {
      report(e)
    }
  }
  function seek(t: number) {
    if (status.playing) void play(t)
    else setStatus({ ...idle, position: t })
  }
  return {
    spark,
    sparkPreset,
    presetBusy,
    system,
    linkSpark,
    linking,
    saving,
    syncError,
    pushProfile,
    inventory,
    id,
    device,
    mode,
    driver,
    format,
    formats,
    level,
    endpoint,
    probing,
    scanning,
    settings,
    patch,
    track,
    tone,
    status,
    notice,
    report,
    duration,
    pending,
    refresh,
    play,
    demo,
    stop,
    changeMode,
    changeFormat,
    changeSource,
    choose,
    seek,
  }
}
export type AudioState = ReturnType<typeof useAudio>
