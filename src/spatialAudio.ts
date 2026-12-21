import design from './spatial.json'
import { spatialTrim, type Spatial } from './model'

// Browser preview of the same parallel paths as dsp/spatial.rs.
export function headphoneStage(ctx: AudioContext, input: AudioNode, s: Spatial) {
  if (!s.enabled || !(s.separation || s.depth)) return input
  const split = ctx.createChannelSplitter(2)
  const join = ctx.createChannelMerger(2)
  input.connect(split)
  function gain(node: AudioNode, value: number, channel = 0) {
    const n = ctx.createGain()
    n.gain.value = value
    node.connect(n, channel)
    return n
  }
  function filter(node: AudioNode, type: 'highpass' | 'lowpass', hz: number) {
    const n = ctx.createBiquadFilter()
    n.type = type
    n.frequency.value = hz
    n.Q.value = -3.0103
    node.connect(n)
    return n
  }
  const mid = ctx.createGain(),
    side = ctx.createGain()
  gain(split, 0.5, 0).connect(mid)
  gain(split, 0.5, 1).connect(mid)
  gain(split, 0.5, 0).connect(side)
  gain(split, -0.5, 1).connect(side)
  const hp = filter(side, 'highpass', design.sideHz)
  const shadow = filter(hp, 'lowpass', design.shadowHz)
  const wall = filter(hp, 'lowpass', design.roomHz)
  const center = filter(filter(mid, 'highpass', design.centerHz), 'lowpass', design.roomHz)
  const wet = ctx.createGain()
  gain(hp, design.mix[0] * s.separation).connect(wet)
  ;[shadow, wall, wall, center, center].forEach((node, i) => {
    const d = ctx.createDelay(0.02)
    d.delayTime.value = Math.round((design.ms[i] * ctx.sampleRate) / 1000) / ctx.sampleRate
    node.connect(d)
    gain(d, design.mix[i + 1] * (i === 0 ? s.separation : s.depth)).connect(wet)
  })
  for (let i = 0; i < 2; i++) {
    split.connect(join, i, i)
    gain(wet, i === 0 ? 1 : -1).connect(join, 0, i)
  }
  return gain(join, spatialTrim(s))
}

export function beatDemo(ctx: AudioContext) {
  const rate = ctx.sampleRate
  const buffer = ctx.createBuffer(2, rate * 15, rate)
  const left = buffer.getChannelData(0),
    right = buffer.getChannelData(1)
  const sin = (cycles: number) => Math.sin(2 * Math.PI * cycles)
  for (let i = 0; i < rate * 2; i++) {
    const time = i / rate,
      tap = Math.floor(time * 8),
      t = time - tap / 8
    const beat = time % 0.5
    const kick = 0.015 * Math.exp(-10 * beat) * sin(54 * beat + 2.2 * (1 - Math.exp(-45 * beat)))
    const snare = tap % 8 === 4 ? 0.006 * Math.exp(-38 * t) * sin(182 * t + 0.5 * sin(2301 * t)) : 0
    const hat = tap % 2 ? 0.004 * Math.exp(-95 * t) * sin(3650 * t + 1.5 * sin(2013 * t)) : 0
    const note = [330, 494, 392, 587][Math.floor(tap / 4)]
    const pluck =
      tap % 4 === 2 ? 0.009 * Math.exp(-32 * t) * sin(note * t + 0.45 * sin(2 * note * t)) : 0
    const pan = tap % 8 < 4 ? 0.12 : 0.88
    const finish = Math.min(1, (0.125 - t) * 400)
    left[i] = (kick + (snare + pan * hat + (1 - pan) * pluck) * finish) * Math.min(1, (0.5 - beat) * 400)
    right[i] =
      (kick + (snare + (1 - pan) * hat + pan * pluck) * finish) * Math.min(1, (0.5 - beat) * 400)
  }
  for (const ch of [left, right]) {
    for (let i = rate * 2; i < ch.length; i++) ch[i] = ch[i - rate * 2]
  }
  return buffer
}
