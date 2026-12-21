import { useState } from 'react'
import { Bookmark, RotateCcw, Save } from 'lucide-react'
import { Toggle } from './controls'
import { sameDSP } from './model'
import type { AudioState } from './useAudio'

export function SparkPreset({ a, curveName }: { a: AudioState; curveName: string }) {
  const saved = a.spark?.preset
  const [editing, setEditing] = useState(false)
  const [name, setName] = useState('')
  const [auto, setAuto] = useState(true)
  if (!a.system) return null
  const busy = a.saving || a.linking || a.presetBusy
  const matched = saved && sameDSP(a.settings, saved.settings)
  const error = a.spark?.presetError
  const saveCurrent = async () => {
    if (await a.sparkPreset({ action: 'save', name: name.trim(), auto })) setEditing(false)
  }
  return (
    <section className="panel spark-preset">
      <div className="preset-symbol">
        <Bookmark />
      </div>
      <div className="preset-info">
        <h2>
          {saved?.name ?? 'Spark preset'}
          {saved && <span className={matched ? 'applied' : ''}>{matched ? 'Active' : 'Modified'}</span>}
        </h2>
        <p>
          {error ||
            (saved?.auto
              ? 'Unplugging the Spark or quitting Vela restores this preset.'
              : saved
                ? 'Use Restore to recall the saved sound. Changes stay active until you switch.'
                : 'Save spatial audio, EQ, gain, stereo and filter settings together.')}
        </p>
      </div>
      <div className="actions">
        {saved && (
          <>
            <div className="preset-switch">
              Use on reconnect
              <Toggle
                label="Use Spark preset on reconnect"
                on={saved.auto}
                disabled={busy}
                change={(enabled) => void a.sparkPreset({ action: 'setDefault', enabled })}
              />
            </div>
            {!matched && (
              <button
                className="basic"
                disabled={busy}
                onClick={() => void a.sparkPreset({ action: 'recall' })}
              >
                <RotateCcw /> Restore
              </button>
            )}
          </>
        )}
        <button
          className="basic"
          disabled={busy || !!error || !!a.syncError}
          onClick={() => {
            setName(
              saved?.name ??
                ((a.settings.spatial.enabled ? 'Custom space + ' : '') + curveName).slice(0, 48),
            )
            setAuto(saved?.auto ?? true)
            setEditing(true)
          }}
        >
          <Save /> {saved ? 'Update preset' : 'Save Spark preset'}
        </button>
      </div>
      {editing && (
        <div
          className="overlay"
          onClick={() => setEditing(false)}
          onKeyDown={(e) => {
            if (e.key === 'Escape') setEditing(false)
          }}
        >
          <form
            className="panel modal preset-modal"
            role="dialog"
            aria-label="Save Spark preset"
            onClick={(e) => e.stopPropagation()}
            onSubmit={(e) => {
              e.preventDefault()
              void saveCurrent()
            }}
          >
            <h2>
              <Bookmark /> {saved ? 'Update Spark preset' : 'Save Spark preset'}
            </h2>
            <p>
              {saved
                ? 'This replaces the saved Spark preset with your current sound.'
                : 'Save the full sound for the Audiocular Spark. Volume and mute stay independent.'}
            </p>
            <input
              autoFocus
              type="text"
              aria-label="Spark preset name"
              maxLength={48}
              value={name}
              onChange={(e) => setName(e.target.value)}
            />
            <div className="row">
              Use on reconnect
              <Toggle label="Use saved preset on reconnect" on={auto} change={setAuto} />
            </div>
            {auto && (
              <p>
                Later edits last until you unplug the Spark or quit Vela. You can update this preset at
                any time.
              </p>
            )}
            <div className="actions">
              <button type="button" className="basic" onClick={() => setEditing(false)}>
                Cancel
              </button>
              <button className="primary" disabled={busy || !name.trim() || !!a.syncError}>
                {saved ? 'Replace preset' : 'Save preset'}
              </button>
            </div>
          </form>
        </div>
      )}
    </section>
  )
}
