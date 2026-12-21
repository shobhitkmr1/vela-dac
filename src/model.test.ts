import { describe, it, expect } from 'vitest'
import {
  applyCurve,
  matchScene,
  presetGroups,
  scenes,
  sceneSettings,
  spatialTrim,
  defaults,
  fir,
  makeBands,
  presets,
  response,
  time,
  playerSettings,
  systemProfile,
  recallDSP,
  sameDSP,
} from './model'
import { beatDemo } from './spatialAudio'

describe('headphone listening', () => {
  it('lists every stock profile once and pairs each scene with a real curve', () => {
    expect(presetGroups.flatMap((group) => group.slice(1)).sort()).toEqual(Object.keys(presets).sort())
    expect(Object.keys(presets)).toHaveLength(24)
    for (const scene of scenes) {
      const p = sceneSettings(scene)
      expect(matchScene(p)).toBe(scene)
      expect(makeBands(scene.eq)).toHaveLength(10)
      expect(spatialTrim(p)).toBeGreaterThan(0)
      expect(spatialTrim(p)).toBeLessThan(1)
      const settings = { ...defaults, spatial: p }
      expect(systemProfile(settings).spatial).toEqual(p)
      expect(playerSettings(settings, 'shared', true).bypass).toBe(true)
    }
  })
  it('reserves EQ headroom and respects a lower manual preamp', () => {
    for (const name of Object.keys(presets)) {
      const bands = makeBands(name)
      for (const rate of [44100, 48000, 384000]) {
        const { preamp } = applyCurve(bands, 0, rate)
        const at = response(bands, rate)
        let peak = -100
        for (let hz = 20; hz < 20000; hz *= 1.01) peak = Math.max(peak, at(hz))
        expect(peak + preamp).toBeLessThanOrEqual(0)
      }
    }
    expect(applyCurve(makeBands('Beat detail'), -12, 48000).preamp).toBe(-12)
  })
  it('prepares a 15 second stereo demo with low peaks', () => {
    const channels = [new Float32Array(48000 * 15), new Float32Array(48000 * 15)]
    const ctx = {
      sampleRate: 48000,
      createBuffer: () => ({ getChannelData: (i: number) => channels[i] }),
    }
    const buffer = beatDemo(ctx as unknown as AudioContext)
    const left = buffer.getChannelData(0),
      right = buffer.getChannelData(1)
    expect(left.some((v, i) => v - right[i] > 0.005)).toBe(true)
    expect(right.some((v, i) => v - left[i] > 0.005)).toBe(true)
    expect(channels.every((c) => c.every((v) => Math.abs(v) < 0.03163))).toBe(true)
    expect(left[96020]).toBe(left[20])
  })
})

describe('system routing', () => {
  it('restores the entire Spark sound while leaving player controls alone', () => {
    const saved = {
      ...defaults,
      spatial: { enabled: true, separation: 0.88, depth: 0.5 },
      preamp: -3.5,
      volume: 1,
      muted: false,
    }
    const local = {
      ...defaults,
      bands: makeBands('Flat'),
      pass: 'high' as const,
      volume: 0.3,
      muted: true,
    }
    const restored = recallDSP(saved, local)
    expect(restored).toEqual({ ...saved, volume: 0.3, muted: true })
    expect(sameDSP(saved, restored)).toBe(true)
    for (const change of [
      { spatial: defaults.spatial },
      { bands: local.bands },
      { eq: false },
      { bypass: true },
      { preamp: -4 },
      { width: 1.1 },
      { balance: -0.4 },
      { pass: 'low' as const },
      { method: 'fir' as const },
      { cutoff: 9000 },
    ]) {
      expect(sameDSP(saved, { ...restored, ...change })).toBe(false)
    }
  })
  it('processes once in shared mode and keeps local volume and mute', () => {
    const settings = { ...defaults, volume: 0.15, muted: true }
    expect(playerSettings(settings, 'shared', true)).toEqual({ ...settings, bypass: true })
    expect(systemProfile(settings)).toEqual({ ...settings, volume: 1, muted: false })
    expect(playerSettings(settings, 'shared', false)).toBe(settings)
    expect(playerSettings(settings, 'exclusive', true)).toBe(settings)
    expect(playerSettings(settings, 'asio', true)).toBe(settings)
  })
})

describe('EQ response plot', () => {
  it('places the peak at the target gain', () => {
    const bands = makeBands('Flat')
    bands[5].gain = -7.2
    expect(response(bands, 48000)(1000)).toBeCloseTo(-7.2, 6)
    bands[5].enabled = false
    expect(response(bands, 48000)(1000)).toBe(0)
  })
  it('sums identical bands in dB and ignores bands above Nyquist', () => {
    const bands = makeBands('Flat')
    bands[0] = { ...bands[0], gain: 2, hz: 500 }
    bands[1] = { ...bands[0] }
    bands[9].gain = 12
    expect(response(bands, 32000)(500)).toBeCloseTo(4, 5)
  })
  it('plots both shelf types', () => {
    const bands = makeBands('Flat')
    bands[5] = { ...bands[5], gain: 5, shape: 'low', q: 0.7 }
    expect(response(bands, 96000)(20)).toBeCloseTo(5, 2)
    bands[5].shape = 'high'
    expect(response(bands, 96000)(20000)).toBeCloseTo(5, 2)
  })
  it('keeps stock profile levels finite at high sample rates', () => {
    for (const preset of Object.keys(presets)) {
      const at = response(makeBands(preset), 384000)
      for (let i = 20; i < 20000; i *= 1.15) expect(Number.isFinite(at(i))).toBe(true)
    }
  })
})
describe('browser filters and player', () => {
  it('makes complementary linear phase kernels', () => {
    const l = fir('low', 4600, 48000),
      h = fir('high', 4600, 48000)
    expect(l.reduce((a, b) => a + b)).toBeCloseTo(1, 6)
    for (let i = 0; i < 257; i++) {
      expect(l[i]).toBeCloseTo(l[256 - i], 6)
      expect(l[i] + h[i]).toBeCloseTo(i === 128 ? 1 : 0, 6)
    }
  })
  it('formats times without wrapping minutes at an hour', () => {
    expect(time(3607.8)).toBe('60:07')
  })
})
