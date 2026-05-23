import { useEffect, useState } from 'react'
import { invoke } from '@tauri-apps/api/core'
import { open } from '@tauri-apps/plugin-dialog'
import { fetch as httpFetch } from '@tauri-apps/plugin-http'
 

type AppConfig = {
  latitude: number
  longitude: number
  method: string
  madhab: string
  hotkey?: string | null
  source: string
  timetable_path?: string | null
  timezone: string
  adjustments: {
    fajr: number
    sunrise: number
    dhuhr: number
    asr: number
    maghrib: number
    isha: number
  }
  rounding: 'nearest' | 'up' | 'none'
  theme_mode?: 'system' | 'light' | 'dark'
}

const methods = [
  'MuslimWorldLeague',
  'UmmAlQura',
  'NorthAmerica',
  'MoonsightingCommittee',
  'Karachi',
  'Egyptian',
  'Dubai',
  'Qatar',
  'Kuwait',
  'Singapore',
  'Turkey',
  'Tehran',
]

const madhabs = ['Shafi', 'Hanafi']

type SearchResult = {
  display_name: string
  lat: string
  lon: string
}

export default function Settings() {
  const [cfg, setCfg] = useState<AppConfig | null>(null)
  const [saving, setSaving] = useState(false)
  const [saved, setSaved] = useState<string | null>(null)
  const [validation, setValidation] = useState<string | null>(null)
  const [query, setQuery] = useState('')
  const [results, setResults] = useState<SearchResult[]>([])
  const [searchError, setSearchError] = useState<string | null>(null)
  const [tzMsg, setTzMsg] = useState<string | null>(null)
  const [capturingHK, setCapturingHK] = useState(false)
  const [capturedHK, setCapturedHK] = useState<string | null>(null)
  const applyThemeMode = (mode: 'system' | 'light' | 'dark') => {
    if (mode === 'system') document.body.removeAttribute('data-theme')
    else document.body.setAttribute('data-theme', mode)
  }
  useEffect(() => {
    invoke<AppConfig>('get_config').then(setCfg)
  }, [])
  useEffect(() => {
    const applyTheme = async () => {
      try {
        const conf = await invoke<{ theme_mode?: 'system' | 'light' | 'dark' }>('get_config')
        const mode = conf?.theme_mode ?? 'system'
        applyThemeMode(mode)
      } catch {
        document.body.removeAttribute('data-theme')
      }
    }
    document.body.classList.add('prefs-page')
    applyTheme()
    return () => {
      document.body.classList.remove('prefs-page')
      document.body.removeAttribute('data-theme')
    }
  }, [])
  useEffect(() => {
    if (!capturingHK) return
    const onKeyDown = (e: KeyboardEvent) => {
      e.preventDefault()
      e.stopPropagation()
      const mods: string[] = []
      if (e.ctrlKey) mods.push('Ctrl')
      if (e.altKey) mods.push('Alt')
      if (e.shiftKey) mods.push('Shift')
      if (e.metaKey) mods.push('Win')
      let key: string | null = null
      const code = e.code
      if (code === 'Space') key = 'Space'
      else if (/^Key[A-Z]$/.test(code)) key = code.slice(3)
      else if (/^Digit[0-9]$/.test(code)) key = code.slice(5)
      else if (/^F([1-9]|1[0-2])$/.test(code)) key = code
      else return
      const combo = [...mods, key].join('+')
      setCapturedHK(combo)
    }
    window.addEventListener('keydown', onKeyDown, { capture: true })
    return () => window.removeEventListener('keydown', onKeyDown, { capture: true } as any)
  }, [capturingHK])
  const onSave = async () => {
    if (!cfg) return
    setSaving(true)
    setSaved(null)
    try {
      await invoke('set_config', { cfg })
      setSaved('Saved')
    } catch (e) {
      setSaved(e instanceof Error ? e.message : String(e))
    } finally {
      setSaving(false)
    }
  }
  async function searchLocation() {
    setSearchError(null)
    setResults([])
    if (!query || query.trim().length < 3) return
    try {
      const url = new URL('https://nominatim.openstreetmap.org/search')
      url.searchParams.set('q', query.trim())
      url.searchParams.set('format', 'jsonv2')
      url.searchParams.set('limit', '5')
      const res = await httpFetch(url.toString(), {
        method: 'GET',
        headers: {
          'User-Agent': 'PrayerTimesApp/0.1 (development)'
        }
      })
      if (!res.ok) throw new Error(`HTTP ${res.status}`)
      const data = await res.json() as SearchResult[]
      setResults(data)
    } catch (e) {
      setSearchError(e instanceof Error ? e.message : String(e))
    }
  }
  if (!cfg) return <div className="prefs"><div className="prefs-shell"><div className="prefs-card"><h2>Preferences</h2><div>Loading…</div></div></div></div>
  return (
    <div className="prefs">
      <div className="prefs-shell">
      <div className="prefs-card">
      <h2>Preferences</h2>
      <details className="card" open>
        <summary>Location</summary>
        <div className="section-body">
        <label className="with-icon icon-location">
          City Search
          <div className="city-row">
            <input
              type="text"
              value={query}
              onChange={(e) => setQuery(e.target.value)}
              placeholder="Start typing a city name"
              onKeyDown={(e) => {
                if (e.key === 'Enter') searchLocation()
              }}
            />
            <button className="btn-secondary" onClick={searchLocation}>Search</button>
          </div>
        </label>
        {searchError && <div style={{ color: 'crimson' }}>{searchError}</div>}
        {results.length > 0 && (
          <div style={{ border: '1px solid var(--panel-border)', padding: 8, borderRadius: 10, maxHeight: 180, overflowY: 'auto', marginTop: 8, background: 'var(--card-bg)' }}>
            {results.map((r, idx) => (
              <div
                key={idx}
                style={{ padding: 6, cursor: 'pointer' }}
                onClick={() => {
                  const lat = parseFloat(r.lat)
                  const lon = parseFloat(r.lon)
                  setCfg({ ...cfg, latitude: lat, longitude: lon })
                }}
                title="Click to use these coordinates"
              >
                {r.display_name} — ({r.lat}, {r.lon})
              </div>
            ))}
          </div>
        )}
        </div>
      </details>
      <details className="card" open>
        <summary>Settings</summary>
        <div className="section-body">
      <div className="form-rows">
        <div className="row-label with-icon icon-globe">Timezone</div>
        <div className="row-field">
          <input
            type="text"
            value={cfg.timezone}
            onChange={(e) => setCfg({ ...cfg, timezone: e.target.value })}
            placeholder="e.g., Europe/London"
          />
          <button
            className="btn-dark"
            onClick={async () => {
              setTzMsg(null)
              try {
                await invoke('validate_timezone', { tz: cfg.timezone })
                setTzMsg('Timezone looks valid')
              } catch (e) {
                setTzMsg(e instanceof Error ? e.message : String(e))
              }
            }}
          >
            Validate
          </button>
          {tzMsg && <span style={{ marginLeft: 8 }}>{tzMsg}</span>}
        </div>
        <div className="row-label with-icon icon-moon">Theme Mode</div>
        <div className="row-field">
        Theme Mode
        <select
          value={cfg.theme_mode ?? 'system'}
          onChange={(e) => {
            const mode = e.target.value as NonNullable<AppConfig['theme_mode']>
            setCfg({ ...cfg, theme_mode: mode })
            applyThemeMode(mode)
          }}
        >
            <option value="system">System</option>
            <option value="light">Light</option>
            <option value="dark">Dark</option>
          </select>
        </div>
        <div className="row-label">Source</div>
        <div className="row-field">
          <select
            value={cfg.source}
            onChange={(e) => setCfg({ ...cfg, source: e.target.value })}
          >
            <option value="calculator">Calculator (astronomical)</option>
            <option value="local_json">Local JSON Timetable</option>
            <option value="local_csv">Local CSV Timetable</option>
          </select>
        </div>
        <div className="row-label">Latitude</div>
        <div className="row-field">
          <input
            type="number"
            value={cfg.latitude}
            onChange={(e) => setCfg({ ...cfg, latitude: parseFloat(e.target.value) })}
            step="0.0001"
          />
        </div>
        <div className="row-label">Longitude</div>
        <div className="row-field">
          <input
            type="number"
            value={cfg.longitude}
            onChange={(e) => setCfg({ ...cfg, longitude: parseFloat(e.target.value) })}
            step="0.0001"
          />
        </div>
        <div className="row-label">Method</div>
        <div className="row-field">
          <select value={cfg.method} onChange={(e) => setCfg({ ...cfg, method: e.target.value })}>
            {methods.map((m) => (
              <option key={m} value={m}>
                {m}
              </option>
            ))}
          </select>
        </div>
        <div className="row-label">Madhab</div>
        <div className="row-field">
          <select value={cfg.madhab} onChange={(e) => setCfg({ ...cfg, madhab: e.target.value })}>
            {madhabs.map((m) => (
              <option key={m} value={m}>
                {m}
              </option>
            ))}
          </select>
        </div>
      </div>
      {cfg.source === 'local_json' && (
        <>
          <label>
            Timetable JSON Path
            <input
              type="text"
              value={cfg.timetable_path ?? ''}
              onChange={(e) => setCfg({ ...cfg, timetable_path: e.target.value })}
              placeholder="C:\\path\\to\\timetable.json"
            />
          </label>
          <div style={{ display: 'flex', gap: 8 }}>
            <button
              onClick={async () => {
                const file = await open({
                  multiple: false,
                  filters: [{ name: 'JSON', extensions: ['json'] }],
                })
                if (typeof file === 'string') {
                  const next = { ...cfg, timetable_path: file }
                  setCfg(next)
                  try {
                    await invoke('validate_timetable', { path: file })
                    setValidation('Timetable validated')
                  } catch (e) {
                    setValidation(e instanceof Error ? e.message : String(e))
                  }
                }
              }}
            >
              Browse…
            </button>
            <button
              onClick={async () => {
                if (!cfg.timetable_path) return
                try {
                  await invoke('validate_timetable', { path: cfg.timetable_path })
                  setValidation('Timetable validated')
                } catch (e) {
                  setValidation(e instanceof Error ? e.message : String(e))
                }
              }}
            >
              Validate
            </button>
          </div>
          {validation && <div>{validation}</div>}
        </>
      )}
      {cfg.source === 'local_csv' && (
        <>
          <label>
            Timetable CSV Path
            <input
              type="text"
              value={cfg.timetable_path ?? ''}
              onChange={(e) => setCfg({ ...cfg, timetable_path: e.target.value })}
              placeholder="C:\\path\\to\\timetable.csv"
            />
          </label>
          <div style={{ display: 'flex', gap: 8 }}>
            <button
              onClick={async () => {
                const file = await open({
                  multiple: false,
                  filters: [{ name: 'CSV', extensions: ['csv'] }],
                })
                if (typeof file === 'string') {
                  const next = { ...cfg, timetable_path: file }
                  setCfg(next)
                  try {
                    await invoke('validate_timetable', { path: file })
                    setValidation('Timetable validated')
                  } catch (e) {
                    setValidation(e instanceof Error ? e.message : String(e))
                  }
                }
              }}
            >
              Browse…
            </button>
            <button
              onClick={async () => {
                if (!cfg.timetable_path) return
                try {
                  await invoke('validate_timetable', { path: cfg.timetable_path })
                  setValidation('Timetable validated')
                } catch (e) {
                  setValidation(e instanceof Error ? e.message : String(e))
                }
              }}
            >
              Validate
            </button>
          </div>
          {validation && <div>{validation}</div>}
        </>
      )}
      
        </div>
      </details>
      <details className="card" open>
        <summary>Shortcuts</summary>
        <div className="section-body">
        <div className="shortcut-box">
        <div style={{ fontWeight: 600, marginBottom: 6 }}>Hotkey</div>
        <div style={{ display: 'flex', flexDirection: 'column', gap: 8 }}>
          <div>Current: <strong>{cfg.hotkey ?? 'Ctrl+Alt+Space'}</strong></div>
          {!capturingHK ? (
            <button onClick={() => { setCapturedHK(null); setCapturingHK(true) }}>
              Set Hotkey
            </button>
          ) : (
            <div style={{ display: 'flex', gap: 8, alignItems: 'center' }}>
              <div style={{ flex: 1 }}>
                Press the desired combination…
                {capturedHK && <span style={{ marginLeft: 8, fontWeight: 700 }}>{capturedHK}</span>}
              </div>
              <button onClick={() => setCapturingHK(false)}>Cancel</button>
              <button
                disabled={!capturedHK}
                onClick={async () => {
                  if (!cfg || !capturedHK) return
                  const next = { ...cfg, hotkey: capturedHK }
                  setCfg(next)
                  try {
                    await invoke('set_config', { cfg: next })
                    setCapturingHK(false)
                    setSaved('Hotkey saved and applied')
                  } catch (e) {
                    setSaved(e instanceof Error ? e.message : String(e))
                  }
                }}
              >
                Save Hotkey
              </button>
            </div>
          )}
          <div style={{ fontSize: 12, opacity: 0.7 }}>
            Supported keys: letters, digits, F1–F12, Space with Ctrl/Alt/Shift/Win
          </div>
        </div>
        </div>
        </div>
      </details>
      <div className="save-row">
        <button className="btn-primary" onClick={onSave} disabled={saving}>
          {saving ? 'Saving…' : 'Save Settings'}
        </button>
      </div>
      {saved && <div>{saved}</div>}
    </div>
    </div>
    </div>
  )
}
