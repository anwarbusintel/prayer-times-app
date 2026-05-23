import { useEffect, useMemo, useRef, useState } from 'react'
import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'

type Times = {
  fajr: string
  sunrise: string
  dhuhr: string
  asr: string
  maghrib: string
  isha: string
}

type NextInfo = {
  currentName: string | null
  currentStart?: Date
  nextName: string
  nextStart: Date
}

function parseHM(hm: string, base: Date) {
  const [h, m] = hm.split(':').map((x) => parseInt(x, 10))
  const d = new Date(base)
  d.setHours(h, m, 0, 0)
  return d
}

function computeNext(now: Date, today: Times, tomorrowFajr?: string): NextInfo {
  const fajr = parseHM(today.fajr, now)
  const dhuhr = parseHM(today.dhuhr, now)
  const asr = parseHM(today.asr, now)
  const maghrib = parseHM(today.maghrib, now)
  const isha = parseHM(today.isha, now)

  const order: Array<{ name: 'Fajr' | 'Dhuhr' | 'Asr' | 'Maghrib' | 'Isha'; time: Date }> = [
    { name: 'Fajr', time: fajr },
    { name: 'Dhuhr', time: dhuhr },
    { name: 'Asr', time: asr },
    { name: 'Maghrib', time: maghrib },
    { name: 'Isha', time: isha },
  ]

  // Find next among today
  const nextToday = order.find((p) => p.time > now)
  if (nextToday) {
    const idx = order.findIndex((p) => p.name === nextToday.name)
    const prev = idx > 0 ? order[idx - 1] : null
    return {
      currentName: prev ? prev.name : null,
      currentStart: prev ? prev.time : undefined,
      nextName: nextToday.name,
      nextStart: nextToday.time,
    }
  }
  // After Isha: next is Fajr tomorrow
  let nextStart: Date
  if (tomorrowFajr) {
    nextStart = parseHM(tomorrowFajr, new Date(now.getTime() + 24 * 3600 * 1000))
  } else {
    // Fallback: assume same fajr time next day
    nextStart = new Date(fajr.getTime() + 24 * 3600 * 1000)
  }
  return {
    currentName: 'Isha',
    currentStart: isha,
    nextName: 'Fajr',
    nextStart,
  }
}

export default function Popup() {
  const [today, setToday] = useState<Times | null>(null)
  const [tomFajr, setTomFajr] = useState<string | undefined>()
  const [now, setNow] = useState<Date>(new Date())
  const tickRef = useRef<number | null>(null)

  useEffect(() => {
    // Ensure popup-specific body class is present
    document.body.classList.add('is-popup')
    // Apply theme from config on mount
    const applyThemeFromConfig = async () => {
      try {
        const cfg = await invoke<{ theme_mode?: 'system' | 'light' | 'dark' }>('get_config')
        const mode = cfg?.theme_mode ?? 'system'
        if (mode === 'system') {
          document.body.removeAttribute('data-theme')
        } else {
          document.body.setAttribute('data-theme', mode)
        }
      } catch {
        document.body.removeAttribute('data-theme')
      }
    }
    applyThemeFromConfig()
    const fetchAll = async () => {
      try {
        const t = await invoke<Times>('get_today_schedule')
        setToday(t)
        const t2 = await invoke<Times>('get_schedule', { offsetDays: 1 })
        setTomFajr(t2.fajr)
      } catch (e) {
        console.error('Failed to load schedule', e)
        setToday(null)
        setTomFajr(undefined)
      }
    }
    fetchAll()
    const unlistenPromise = listen('refresh_schedule', async () => {
      await fetchAll()
      await applyThemeFromConfig()
    })
    tickRef.current = window.setInterval(() => setNow(new Date()), 1000)
    return () => {
      unlistenPromise.then((un) => un())
      if (tickRef.current) window.clearInterval(tickRef.current)
      document.body.classList.remove('is-popup')
      document.body.removeAttribute('data-theme')
    }
  }, [])

  const info = useMemo(() => {
    if (!today) return null
    return computeNext(now, today, tomFajr)
  }, [today, tomFajr, now])

  if (!today || !info) return null

  // Compute elapsed for current and remaining for next
  const elapsed =
    info.currentStart && info.currentName
      ? (() => {
          const diff = Math.max(0, now.getTime() - info.currentStart!.getTime())
          const h = Math.floor(diff / 3600000)
          const m = Math.floor((diff % 3600000) / 60000)
          return `${String(h).padStart(2, '0')}:${String(m).padStart(2, '0')}`
        })()
      : '—'
  const remainingDetailed = (() => {
    const diff = Math.max(0, info.nextStart.getTime() - now.getTime())
    const h = Math.floor(diff / 3600000)
    const m = Math.floor((diff % 3600000) / 60000)
    const s = Math.floor((diff % 60000) / 1000)
    return `${String(h).padStart(2, '0')}:${String(m).padStart(2, '0')}:${String(s).padStart(2, '0')}`
  })()

  const nowTime = now.toLocaleTimeString([], { hour: '2-digit', minute: '2-digit', second: '2-digit', hour12: false })
  let hijri = ''
  try {
    hijri = new Intl.DateTimeFormat('en-US-u-ca-islamic', { month: 'long', day: 'numeric', year: 'numeric', era: 'short' }).format(now)
  } catch {
    hijri = ''
  }
  // (unused) concise remaining: kept for possible future display

  return (
    <div className="serene" data-tauri-drag-region>
      <div className="bismillah">بِسْمِ ٱللَّٰهِ</div>
      <div className="greg-date">{now.toLocaleDateString(undefined, { weekday: 'long', year: 'numeric', month: 'long', day: 'numeric' })}</div>
      {hijri && <div className="hijri-date">{hijri}</div>}
      <div className="clock">{nowTime}</div>
      {/* Current Prayer pill */}
      <div className="pill">
        <div>
          <div className="label">Current Prayer</div>
          <div className="title">{info.currentName ?? '—'}</div>
        </div>
        <div style={{ textAlign: 'right' }}>
          <div style={{ fontSize: 13, color: 'var(--text-muted)' }}>
            Started: {info.currentStart ? info.currentStart.toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' }) : '—'}
          </div>
          <div style={{ fontSize: 13, color: 'var(--text-muted)', marginTop: 2 }}>
            Elapsed: {elapsed}
          </div>
        </div>
      </div>
      {/* Next Prayer pill */}
      <div className="pill">
        <div>
          <div className="label">Next Prayer</div>
          <div className="title">{info.nextName}</div>
        </div>
        <div>
          <div className="remain">{remainingDetailed}</div>
          <div className="sub">Remaining</div>
          <div style={{ fontSize: 12, color: 'var(--text-muted)', textAlign: 'right', marginTop: 2 }}>
            Starts: {info.nextStart.toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' })}
          </div>
        </div>
      </div>
    </div>
  )
}
