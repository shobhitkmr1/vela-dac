import design from './spatial.json'
export type Mode = 'shared' | 'exclusive' | 'asio'
export type Format = { rate: number; bits: number; float: boolean; channels: number; container: number }
export type Volume = { scalar: number; db: number; muted: boolean; hardware: boolean }
export type Device = {
  spark?: SparkStatus | null
  name: string
  id: string
  mix: Format | null
  usb: boolean
  hardware: string | null
  default: boolean
  volume: Volume | null
}
export type SparkStatus = {
  installed: boolean
  plugin?: boolean
  attached: boolean
  linked: boolean
  profile: Settings | null
  requested: boolean
  pulse: boolean
  epoch: number
  preset: SparkPreset | null
  presetError: string | null
}
export type SparkPreset = { name: string; auto: boolean; settings: Settings }
export type SparkCommand =
  | { action: 'save'; name: string; auto: boolean }
  | { action: 'recall' }
  | { action: 'setDefault'; enabled: boolean }

export function recallDSP(profile: Settings, player: Settings): Settings {
  return { ...profile, volume: player.volume, muted: player.muted }
}

export function sameDSP(s: Settings, other: Settings) {
  const key = (p: Settings) => [
    p.bypass,
    p.eq,
    p.preamp,
    p.width,
    p.balance,
    p.pass,
    p.method,
    p.cutoff,
    p.spatial.enabled,
    p.spatial.separation,
    p.spatial.depth,
    p.bands.map((b) => [b.hz, b.q, b.enabled, b.shape, b.gain]),
    studioKey(p.studio),
  ]
  return JSON.stringify(key(s)) === JSON.stringify(key(other))
}

export function systemProfile(settings: Settings): Settings {
  return { ...settings, volume: 1, muted: false }
}

export function playerSettings(settings: Settings, mode: Mode, linked: boolean): Settings {
  if (!linked || mode !== 'shared') return settings
  const v = settings.studio
  if (!settings.bypass && v && !v.systemDynamics && (v.bass || v.loudness || v.limit)) {
    // The linked Spark owns every static effect. Only run the local adaptive stage.
    return {
      ...defaults,
      eq: false,
      preamp: 0,
      volume: settings.volume,
      muted: settings.muted,
      studio: { ...neutralStudio, bass: v.bass, loudness: v.loudness, limit: v.limit },
    }
  }
  return { ...settings, bypass: true }
}
export type Inventory = { devices: Device[]; asio: string[]; ports: string[] }
export type Track = {
  channels?: number
  name: string
  duration: number
  rate: number
  bits: number | null
}
export type Analysis = { bins: number[]; correlation: number | null; rms: number[]; peaks: number[] }
export type Status = {
  analysis?: Analysis
  load?: number | null
  playing: boolean
  position: number
  peaks: number[]
  error: string | null
  buffer: number
  underruns: number
}
export type Band = {
  hz: number
  gain: number
  q: number
  shape: 'bell' | 'low' | 'high'
  enabled: boolean
}
export type Correction = { enabled: boolean; name: string; preamp: number; bands: Band[] }
export type Studio = {
  focus: number
  detail: number
  anchor: number
  binaural: number
  bass: number
  loudness: number
  limit: boolean
  systemDynamics: boolean
  phones: Correction | null
}
export const neutralStudio: Studio = {
  focus: 0,
  detail: 0,
  anchor: 0,
  binaural: 0,
  bass: 0,
  loudness: 0,
  limit: false,
  systemDynamics: false,
  phones: null,
}
function studioKey(studio?: Studio) {
  const v = studio ?? neutralStudio,
    p = v.phones
  return [
    v.focus,
    v.detail,
    v.anchor,
    v.binaural,
    v.bass,
    v.loudness,
    v.limit,
    v.systemDynamics,
    p && [p.name, p.enabled, p.preamp, p.bands.map((b) => [b.hz, b.q, b.enabled, b.shape, b.gain])],
  ]
}
export function extraBands(): Band[] {
  return [44, 88, 177, 354, 707, 1414, 2828, 5657, 11314, 18500].map((hz) => ({
    hz,
    enabled: true,
    shape: 'bell',
    q: 1.6,
    gain: 0,
  }))
}
export function extendEQ(bands: Band[]) {
  return bands.length === 10 ? [...bands, ...extraBands()] : bands
}
export type Settings = {
  studio?: Studio
  volume: number
  muted: boolean
  bypass: boolean
  bands: Band[]
  eq: boolean
  preamp: number
  width: number
  spatial: Spatial
  balance: number
  method: 'iir' | 'fir'
  pass: 'low' | 'high' | 'off'
  cutoff: number
}
export type Spatial = { enabled: boolean; separation: number; depth: number }
export const scenes = [
  {
    name: 'Pulse',
    separation: 0.72,
    depth: 0.22,
    eq: 'Beat detail',
    description: 'Clear kick and snare with percussion spread across the sides.',
  },
  {
    name: 'Studio',
    separation: 0.35,
    depth: 0.1,
    eq: 'Acoustic',
    description: 'A close, precise sound with a small amount of room reflection.',
  },
  {
    name: 'Live',
    separation: 0.62,
    depth: 0.94,
    eq: 'Live stage',
    description: 'More room reflections for concerts and acoustic sets.',
  },
  {
    name: 'Cinema',
    separation: 0.88,
    depth: 0.72,
    eq: 'Cinema impact',
    description: 'Wide effects with dialogue anchored in the center.',
  },
  {
    name: 'Gaming',
    separation: 0.54,
    depth: 0,
    eq: 'Footsteps',
    description:
      'Stereo cues without room reflections. Turn off for games with built-in binaural audio.',
  },
] as const
export function sceneSettings(scene: (typeof scenes)[number], enabled = true): Spatial {
  return { enabled, separation: scene.separation, depth: scene.depth }
}
export const matchScene = (s: Spatial) =>
  scenes.find((p) => p.separation === s.separation && p.depth === s.depth)
export const spatialTrim = (s: Spatial) =>
  1 / (1 + design.trim[0] * s.separation + design.trim[1] * s.depth)
export type PlayRequest = {
  mode: Mode
  id: string
  rate: number
  bits: number
  settings: Settings
  offset: number
  tone: number | null
}
export const frequencies = [31, 63, 125, 250, 500, 1000, 2000, 4000, 8000, 16000]
export const presets: Record<string, number[]> = {
  'Warm detail': [2.5, 3.5, 1.5, -1.5, -2.5, 0, 2.5, 1.5, -1.5, 2],
  Flat: frequencies.map(() => 0),
  'Bass lift': [4.5, 3.5, 2, 0, -1, 0, 0, 0, 0, 0],
  'Vocal focus': [-2, -1.5, 0, 1, 2, 2.5, 3, 1.5, 0, -1],
  'Late night': [-2, -1, 0, 1.5, 2, 1, 0, -1, -1.5, -3],
  'Bright air': [0, 0, 0, -0.5, -1, 0, 1, 2, 3, 3.5],
  'Beat detail': [2, 3, 1, -2.5, -1.5, 0, 1.5, 2.5, 1, 1.5],
  'Deep sub': [5, 3, 0.5, -1, -1, 0, 0.5, 0, 0, 0],
  'Kick punch': [0.5, 3.5, 2.5, -2, -1, 0, 1.5, 2, 0, 0],
  EDM: [3.5, 4, 1, -1.5, -2, -1, 0.5, 1.5, 2.5, 1.5],
  'Hip-hop': [4, 3, 1.5, -0.5, -1, 0.5, 2, 1, 0, 0.5],
  'Drum & bass': [3, 4.5, 0, -2, -1, 0, 0.5, 1.5, 3, 1],
  Acoustic: [-1, 0, 0.5, -0.5, 0.5, 1, 1.5, 0.5, 1, 1.5],
  Bollywood: [2, 2.5, 1, -1, -0.5, 1, 2, 1, 1.5, 1],
  Rock: [0, 1.5, 2, -1.5, 0, 1, 2, 1.5, 0.5, 0],
  Jazz: [0, 1, 1.5, 0.5, 0, 0.5, 1, -0.5, 0.5, 1.5],
  Orchestral: [1, 0.5, 0, -0.5, 0, 0, 0.5, 0, 1, 2],
  'Live stage': [1, 2, 0, -1.5, -1, 0.5, 1.5, 0.5, 1.5, 2],
  'Cinema impact': [4, 3, 0.5, -1.5, -1, 0.5, 1.5, 2, 0.5, 1],
  Dialogue: [-3.5, -3, -1.5, -1, 0.5, 1, 2.5, 2, -0.5, -1.5],
  Footsteps: [-4, -3, -2, -1, 1, 2, 3, 2.5, 1, -1],
  'Open world': [2, 1, 0, -1, 0, 0.5, 1.5, 1, 1.5, 2.5],
  'Smooth highs': [0, 0.5, 0, 0, 0, 0, -0.5, -1.5, -3, -1.5],
  'Lo-fi': [0, 1.5, 2, 1, 0, 0, -0.5, -1, -2, -4],
}
export const presetGroups = [
  [
    'Essentials',
    'Warm detail',
    'Flat',
    'Bass lift',
    'Vocal focus',
    'Late night',
    'Bright air',
    'Smooth highs',
  ],
  ['Rhythm', 'Beat detail', 'Deep sub', 'Kick punch', 'EDM', 'Hip-hop', 'Drum & bass'],
  ['Music', 'Acoustic', 'Bollywood', 'Rock', 'Jazz', 'Orchestral', 'Live stage', 'Lo-fi'],
  ['Screen & play', 'Cinema impact', 'Dialogue', 'Footsteps', 'Open world'],
]
export function makeBands(name: string): Band[] {
  return frequencies.map((hz, i) => ({
    hz,
    gain: presets[name][i],
    q: 1.25,
    shape: 'bell',
    enabled: true,
  }))
}
export const defaults: Settings = {
  volume: 0.65,
  muted: false,
  eq: true,
  bypass: false,
  bands: makeBands('Warm detail'),
  preamp: -5,
  width: 1,
  spatial: sceneSettings(scenes[0], false),
  balance: 0,
  pass: 'off',
  method: 'iir',
  cutoff: 10000,
}
export const idle: Status = {
  playing: false,
  position: 0,
  peaks: [0, 0],
  buffer: 0,
  underruns: 0,
  error: null,
}
export const clamp = (n: number, min: number, max: number) => Math.max(min, Math.min(n, max))
export const signed = (n: number) => (n > 0 ? '+' : '') + n.toFixed(1)
export const hz = (n: number) => (n >= 1000 ? Number((n / 1000).toFixed(2)) + 'k' : String(n))
export const time = (sec: number) =>
  Math.floor(sec / 60) + ':' + String(Math.floor(sec % 60)).padStart(2, '0')
export const rateText = (n: number) => n / 1000 + ' kHz'
export const bitText = (f: Format) => f.bits + '-bit' + (f.float ? ' float' : '')
export const db = (v: number) => (v > 0 ? (20 * Math.log10(v)).toFixed(1) + ' dB' : '−∞ dB')
export const keyOf = (f: Format) => f.rate + '-' + f.bits

// Same normalized transfer functions as dsp.rs. Evaluate their complex
// magnitudes on a log axis to plot the cascade, including overlapping bands.
export function coeff(b: Band, rate: number) {
  const w = (2 * Math.PI * b.hz) / rate,
    a = 10 ** (b.gain / 40),
    alpha = Math.sin(w) / (2 * b.q)
  const c = Math.cos(w),
    r = 2 * Math.sqrt(a) * alpha,
    p = a + 1,
    m = a - 1
  switch (b.shape) {
    case 'low':
      return [
        [a * (p - m * c + r), 2 * a * (m - p * c), a * (p - m * c - r)],
        [p + m * c + r, -2 * (m + p * c), p + m * c - r],
      ]
    case 'high':
      return [
        [a * (p + m * c + r), -2 * a * (m + p * c), a * (p + m * c - r)],
        [p - m * c + r, 2 * (m - p * c), p - m * c - r],
      ]
    case 'bell':
      return [
        [1 + alpha * a, -2 * c, 1 - alpha * a],
        [1 + alpha / a, -2 * c, 1 - alpha / a],
      ]
  }
}
export function response(bands: Band[], rate: number) {
  const co = bands.filter((b) => b.enabled && b.gain !== 0 && b.hz < rate / 2).map((b) => coeff(b, rate))
  return (hz: number) => {
    if (hz >= rate / 2) return 0
    const w = (2 * Math.PI * hz) / rate,
      c = Math.cos(w),
      s = Math.sin(w),
      cc = Math.cos(2 * w),
      ss = Math.sin(2 * w)
    const power = ([a, b, d]: number[]) => (a + b * c + d * cc) ** 2 + (b * s + d * ss) ** 2
    return co.reduce((db, [num, den]) => db + 10 * Math.log10(power(num) / power(den)), 0)
  }
}

// Allow for overlapping bells. Preset selection may reduce gain to leave
// headroom but never turns up a user's quieter preamp setting.
export function applyCurve(bands: Band[], preamp: number, rate: number) {
  const at = response(bands, rate)
  let peak = 0
  for (let i = 0; i <= 600; i++) peak = Math.max(peak, at(20 * 1000 ** (i / 600)))
  for (const b of bands) peak = Math.max(peak, at(b.hz))
  const ceiling = peak > 0 ? -Math.ceil(peak * 2 + 1) / 2 : 0
  return { bands, eq: true, preamp: Math.max(-30, Math.min(preamp, ceiling)) }
}

export function fir(pass: 'high' | 'low', cutoff: number, rate: number) {
  const h = new Float32Array(257)
  const f = cutoff / rate
  let sum = 0
  for (let i = 0; i < h.length; i++) {
    const t = i - 128,
      u = (Math.PI * i) / 128
    h[i] =
      t === 0
        ? 2 * f
        : ((0.42 - 0.5 * Math.cos(u) + 0.08 * Math.cos(2 * u)) * Math.sin(2 * Math.PI * f * t)) /
          (Math.PI * t)
    sum += h[i]
  }
  for (let i = 0; i < h.length; i++) h[i] /= pass === 'high' ? -sum : sum
  if (pass === 'high') h[128]++
  return h
}

export function read<T>(key: string, fallback: T): T {
  try {
    return JSON.parse(localStorage.getItem('vela.1.' + key) ?? 'null') ?? fallback
  } catch {
    return fallback
  }
}
export function save(key: string, value: unknown) {
  localStorage.setItem('vela.1.' + key, JSON.stringify(value))
}
