import { invoke, isTauri } from '@tauri-apps/api/core'
import { beatDemo, headphoneStage } from './spatialAudio'
import {
  coeff,
  fir,
  idle,
  type PlayRequest,
  type Settings,
  type Status,
  type Track,
  type Inventory,
  type Format,
  type Mode,
  type Volume,
  type SparkStatus,
  type SparkCommand,
} from './model'

export const desktop = isTauri()

// Keep ordinary Vite development useful with actual browser playback. Only the
// native build advertises hardware control or opens a low-level audio driver.
class WebPlayer {
  context = new AudioContext()
  file?: AudioBuffer
  node?: AudioBufferSourceNode
  meters: AnalyserNode[] = []
  startTime = 0
  samples = new Float32Array(1024)

  scan(): Inventory {
    const mix = { rate: this.context.sampleRate, bits: 32, container: 32, channels: 2, float: true }
    return {
      devices: [
        {
          name: 'System output',
          id: 'default',
          default: true,
          usb: false,
          hardware: null,
          volume: null,
          mix,
        },
      ],
      asio: [],
      ports: [],
    }
  }
  async choose(): Promise<Track | null> {
    const input = document.createElement('input')
    input.type = 'file'
    input.accept = 'audio/*,.flac,.wav,.mp3,.ogg,.m4a,.aac'
    const file = await new Promise<File | undefined>((resolve) => {
      input.onchange = () => resolve(input.files?.[0])
      input.oncancel = () => resolve(undefined)
      input.click()
    })
    if (!file) return null
    this.file = await this.context.decodeAudioData(await file.arrayBuffer())
    return { name: file.name, duration: this.file.duration, rate: this.file.sampleRate, bits: null }
  }
  configure(s: Settings) {
    if (!this.node) return
    const ctx = this.context
    this.node.disconnect()
    for (const meter of this.meters) meter.disconnect()
    let last: AudioNode = this.node
    const append = (node: AudioNode) => {
      last.connect(node)
      last = node
    }
    if (!s.bypass) {
      const correction = s.studio?.phones
      for (const b of [...(s.eq ? s.bands : []), ...(correction?.enabled ? correction.bands : [])])
        if (b.enabled && b.gain && b.hz < ctx.sampleRate / 2) {
          const [num, den] = coeff(b, ctx.sampleRate)
          append(ctx.createIIRFilter(num, den))
        }
      if (s.pass !== 'off') {
        if (s.method === 'iir') {
          const f = ctx.createBiquadFilter()
          f.type = s.pass === 'high' ? 'highpass' : 'lowpass'
          f.frequency.value = s.cutoff
          f.Q.value = -3.0103
          append(f)
        } else {
          const conv = ctx.createConvolver()
          const ir = ctx.createBuffer(1, 257, ctx.sampleRate)
          ir.copyToChannel(fir(s.pass, s.cutoff, ctx.sampleRate), 0)
          conv.normalize = false
          conv.buffer = ir
          append(conv)
        }
      }
    }
    const master = ctx.createGain()
    master.channelCountMode = 'explicit'
    master.channelCount = 2
    master.gain.value = s.muted
      ? 0
      : s.volume ** 2 *
        (s.bypass
          ? 1
          : 10 ** ((s.preamp + (s.studio?.phones?.enabled ? s.studio.phones.preamp : 0)) / 20))
    append(master)
    if (!s.bypass) last = headphoneStage(ctx, last, s.spatial)
    const split = ctx.createChannelSplitter(2),
      join = ctx.createChannelMerger(2)
    last.connect(split)
    const width = s.bypass ? 1 : s.width,
      balance = s.bypass ? 0 : s.balance
    this.meters = [0, 1].map((ch) => {
      const meter = ctx.createAnalyser()
      meter.fftSize = this.samples.length
      for (let i = 0; i < 2; i++) {
        const gain = ctx.createGain()
        gain.gain.value =
          (1 + (i === ch ? width : -width)) * 0.5 * (1 - Math.max(0, ch ? -balance : balance))
        split.connect(gain, i)
        gain.connect(meter)
      }
      meter.connect(join, 0, ch)
      return meter
    })
    join.connect(ctx.destination)
  }
  async play(r: PlayRequest) {
    this.stop()
    await this.context.resume()
    let buffer = this.file
    if (r.tone === 0) buffer = beatDemo(this.context)
    else if (r.tone) {
      const rate = this.context.sampleRate
      buffer = this.context.createBuffer(1, rate * 15, rate)
      const data = buffer.getChannelData(0)
      for (let i = 0; i < data.length; i++) {
        const t = i / rate
        data[i] =
          Math.min(t * 100, (15 - t) * 100, 1) * 0.0316227766 * Math.sin(2 * Math.PI * r.tone * t)
      }
    }
    if (!buffer) throw new Error('Choose a file before playing')
    const node = this.context.createBufferSource()
    node.buffer = buffer
    this.node = node
    this.configure(r.settings)
    node.onended = () => {
      if (this.node === node) this.node = undefined
    }
    this.startTime = this.context.currentTime - r.offset
    node.start(0, r.offset)
  }
  stop() {
    this.node?.stop()
    this.node = undefined
  }
  status(): Status {
    if (!this.node) return idle
    const peaks = this.meters.map((meter) => {
      meter.getFloatTimeDomainData(this.samples)
      let peak = 0
      for (const x of this.samples) peak = Math.max(peak, Math.abs(x))
      return peak
    })
    return {
      ...idle,
      playing: true,
      position: this.context.currentTime - this.startTime,
      peaks,
      buffer: 128,
    }
  }
}
const web = desktop ? null : new WebPlayer()
export const audio = {
  spark: (id: string, action: 'link' | 'unlink' | 'update', settings: Settings, epoch: number) =>
    invoke<SparkStatus>('spark_profile', { id, action, settings, epoch }),
  preset: (id: string, command: SparkCommand, epoch: number) =>
    invoke<SparkStatus>('spark_preset', { id, command, epoch }),
  scan: async () => (web ? web.scan() : invoke<Inventory>('inventory')),
  choose: async () => (web ? web.choose() : invoke<Track | null>('choose_file')),
  play: async (request: PlayRequest) => (web ? web.play(request) : invoke<void>('play', { request })),
  status: async () => (web ? web.status() : invoke<Status>('status')),
  stop: async () => (web ? web.stop() : invoke<void>('stop')),
  update: async (settings: Settings) =>
    web ? web.configure(settings) : invoke<void>('configure', { settings }),
  endpoint: (id: string, scalar?: number, muted?: boolean) =>
    invoke<Volume>('endpoint', { id, scalar, muted }),
  formats: (id: string, mode: Mode) => invoke<Format[]>('formats', { id, mode }),
  panel: (name: string) => invoke<void>('asio_panel', { name }),
  filter: (port: string, model: string, index: number) =>
    invoke<void>('set_filter', { port, model, index }),
}
