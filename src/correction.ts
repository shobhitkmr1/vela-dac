import { applyCurve, type Band, type Correction } from './model'

// Parse numbers only. File paths, includes, channel routing and plug-in commands
// in imported APO files must never be reproduced in the Windows configuration.
export function parseCorrection(text: string, name: string, rate: number): Correction {
  if (text.length > 32768) throw Error('Choose a smaller parametric EQ profile.')
  let preamp: number | undefined
  const bands: Band[] = []
  for (const [i, raw] of text.split(/\r?\n/).entries()) {
    const line = raw.split('#')[0].trim()
    if (!line) continue
    const gain = line.match(/^Preamp:\s*([-+]?\d+(?:\.\d+)?)\s*dB$/i)
    if (gain) {
      if (preamp !== undefined || +gain[1] > 0 || +gain[1] < -30)
        throw Error('Use one preamp from −30 to 0 dB.')
      preamp = +gain[1]
      continue
    }
    const filter = line.match(
      /^Filter(?:\s+\d+)?:\s*ON\s+(PK|LSC|HSC|LS|HS)\s+Fc\s+(\d+(?:\.\d+)?)\s*Hz\s+Gain\s+([-+]?\d+(?:\.\d+)?)\s*dB\s+Q\s+(\d+(?:\.\d+)?)$/i,
    )
    if (!filter)
      throw Error(
        'Line ' + (i + 1) + ' is unsupported. Use AutoEq ParametricEQ.txt with PK, LSC or HSC filters.',
      )
    const [, type, hz, db, q] = filter
    if (+hz < 20 || +hz > 20000 || Math.abs(+db) > 12 || +q < 0.2 || +q > 10)
      throw Error('Line ' + (i + 1) + ' exceeds 20–20k Hz, ±12 dB or Q 0.2–10.')
    bands.push({
      shape: type.toUpperCase().startsWith('L')
        ? 'low'
        : type.toUpperCase().startsWith('H')
          ? 'high'
          : 'bell',
      hz: +hz,
      gain: +db,
      q: +q,
      enabled: true,
    })
  }
  if (!bands.length || bands.length > 20) throw Error('Import between 1 and 20 active filters.')
  const safe = applyCurve(bands, preamp ?? 0, rate).preamp
  const label =
    name
      .replace(/\s*(?:ParametricEQ)?\.txt$/i, '')
      .trim()
      .slice(0, 60) || 'My headphones'
  return { name: label, preamp: safe, bands, enabled: true }
}
