import { describe, expect, it } from 'vitest'
import {
  defaults,
  extendEQ,
  neutralStudio,
  sameDSP,
  playerSettings,
  response,
  makeBands,
  recallDSP,
} from './model'
import { parseCorrection } from './correction'

const profile =
  'Preamp: -3.0 dB\nFilter 1: ON PK Fc 850 Hz Gain -3.4 dB Q 1.41\nFilter 2: ON HSC Fc 9000 Hz Gain 2.1 dB Q 0.7'
describe('Studio routing and presets', () => {
  it('opens old presets without changing their sound', () => {
    expect(sameDSP(defaults, { ...defaults, studio: neutralStudio })).toBe(true)
    const original = makeBands('Beat detail')
    const bands = extendEQ(original)
    expect(bands.length).toBe(20)
    expect(original.length).toBe(10)
    expect(extendEQ(bands)).toBe(bands)
    expect(response(bands, 48000)(440)).toBe(response(original, 48000)(440))
    bands[19].gain = 3
    expect(response(bands, 48000)(18500) - response(original, 48000)(18500)).toBeCloseTo(3)
  })
  it('keeps exactly one active copy of each stage on linked outputs', () => {
    const settings = { ...defaults, studio: { ...neutralStudio, focus: 0.42, limit: true, bass: 0.5 } }
    const linked = playerSettings(settings, 'shared', true)
    expect(linked.studio?.focus).toBe(0)
    expect(linked.bypass).toBe(false)
    expect(linked.eq).toBe(false)
    expect(linked.preamp).toBe(0)
    expect(linked.studio?.bass).toBe(0.5)
    const system = { ...settings, studio: { ...settings.studio, systemDynamics: true } }
    expect(playerSettings(system, 'shared', true).bypass).toBe(true)
    expect(playerSettings(system, 'exclusive', true)).toBe(system)
    expect(playerSettings(system, 'asio', false)).toBe(system)
    expect(playerSettings({ ...settings, bypass: true }, 'shared', true).bypass).toBe(true)
  })
  it('recalls a complete expanded profile and keeps player volume', () => {
    const saved = {
      ...defaults,
      bands: extendEQ(defaults.bands),
      studio: { ...neutralStudio, phones: parseCorrection(profile, 'IEM ParametricEQ.txt', 48000) },
    }
    const local = { ...defaults, volume: 0.15, muted: true }
    const restored = recallDSP(saved, local)
    expect(sameDSP(saved, restored)).toBe(true)
    expect(sameDSP(saved, { ...saved, studio: neutralStudio })).toBe(false)
    expect(restored.volume).toBe(0.15)
    expect(restored.muted).toBe(true)
    expect(restored.studio?.phones?.name).toBe('IEM')
    expect(restored.studio?.phones?.preamp).toBeLessThanOrEqual(-3)
  })
  it('rejects instructions, invalid ranges and excess filters', () => {
    for (const text of [
      profile + '\nInclude: unsafe.txt',
      profile + '\nVSTPlugin: Library "anything.dll"',
      profile.replace('1.41', '0.01'),
      profile.replace('-3.0', '+4.5'),
      'Filter: ON PK Fc 200 Hz Gain 1 dB Q 1\n'.repeat(21),
    ]) {
      expect(() => parseCorrection(text, 'bad', 48000)).toThrow()
    }
  })
})
