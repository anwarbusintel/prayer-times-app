# Prayer Times Desktop App — Full Plan (Windows v1, Tauri + React + Rust)

## 1. Goals & Summary
- Deliver a Windows desktop prayer companion that appears via a global hotkey and shows:
  - Current prayer: name + exact start time + elapsed HH:MM since start.
  - Next prayer: name + scheduled start time + countdown HH:MM:SS.
- Popup auto-hides after exactly 30 seconds; non-intrusive, elegant, themeable.
- Dual data sources:
  - Local timetables (JSON/CSV) supporting multiple methods.
  - Built-in calculator using astronomical algorithms (Adhan-derived via Rust).
- Configurable: calculation method, madhab (Asr), high-latitude rules, DST, manual location with autocomplete, per-prayer adjustments (±90m), notifications, theme, popup settings, global hotkey.
- Robust error handling and comprehensive tests (unit, integration, UI automation).
- Signed installer and auto-update; include user manual and verification report.

## 2. Scope & Non-Goals
- Scope: Windows v1 build with Tauri; cross-platform later.
- Includes: system tray, global hotkey, popup UI, calculator, timetable import, settings, updater.
- Excludes: Athan audio playback v1 (optional later), multilingual UI v1 (English UI; prayer names translatable later).

## 3. User Experience
- Global hotkey (default: Ctrl+Alt+Space) toggles popup; if visible, resets 30s timer.
- Popup:
  - Always-on-top transparent panel with rounded corners; placement and size configurable.
  - Minimal typography; clear contrast in light/dark; color schemes selectable.
  - Ticks countdown every second; smooth transitions; no window focus steal.
- System tray:
  - Show/Hide popup, Open Settings, Toggle Dark/Light, Pause Notifications, Quit.
- Notifications (optional): toast at prayer start; respects quiet hours (future).

## 4. Architecture Overview
- Shell: Tauri v2 (Windows). Features: global shortcuts, system tray, updater, window control.
- Frontend: React + TypeScript (Vite), Tailwind or CSS variables for theming.
- Core Engine: Rust
  - “salah” crate for Adhan-compatible calculations (methods, madhab, high-latitude).
  - chrono/chrono-tz for timezones and DST.
  - serde/csv for timetable parsing; robust validation with typed DTOs.
  - Tauri commands expose engine to UI.
- Config & Storage:
  - App config stored in AppData under vendor/app; JSON with versioned schema.
  - Timetables loaded from user-selected paths; cached indices for fast lookup.

## 5. Calculation Engine Design
- Methods supported: MuslimWorldLeague, NorthAmerica (ISNA), UmmAlQura, Egyptian, Karachi, MoonsightingCommittee, etc.
- Asr madhab: Shafi/Hanafi.
- High-latitude rules: middle of night, seventh of night, angle-based (per library support).
- DST:
  - Use system timezone database (chrono-tz) to compute local times correctly year-round.
  - Validate mismatch between OS TZ and stored TZ; warn user with quick-fix.
- Daily schedule:
  - Inputs: coordinates (lat, lon), date (local), timezone, method, madhab, high-latitude rule, adjustments.
  - Outputs: Fajr, Sunrise, Dhuhr, Asr, Maghrib, Isha times (local TZ).
- Adjustments:
  - ±90 minutes per prayer applied after core computation or after timetable load.
  - Rounding mode configurable (nearest, up, none).

## 6. Source Selection & Precedence
1) If a local timetable contains an entry for the date and matches the user’s selected location/masjid profile, use it.
2) Else, compute via engine with current settings.
3) Apply adjustments and rounding.
4) Keep metadata of origin (file vs computed) for verification report.

## 7. Timetable Import & Validation
- JSON format (preferred)
  - File-level metadata: method, timezone, location info, optional madhab, high-latitude rule.
  - Entries array: date (YYYY-MM-DD), times for prayers.
  - Example:
```json
{
  "version": 1,
  "metadata": {
    "name": "Local Mosque 2026",
    "method": "UmmAlQura",
    "timezone": "Asia/Riyadh",
    "location": { "lat": 21.3891, "lon": 39.8579 }
  },
  "entries": [
    {
      "date": "2026-03-01",
      "fajr": "05:15",
      "sunrise": "06:33",
      "dhuhr": "12:29",
      "asr": "15:49",
      "maghrib": "18:24",
      "isha": "19:54"
    }
  ]
}
```
- CSV format
  - Columns: Date, Fajr, Sunrise, Dhuhr, Asr, Maghrib, Isha, [Method?], [Timezone?]
  - Date: YYYY-MM-DD, Times: HH:MM (24h). Robust error reporting with row/column context.
- Validation:
  - Reject missing mandatory columns or invalid dates/times.
  - If timezone not provided, require user selection; no silent assumptions.

## 8. Location & Timezone
- Manual entry: City search + coordinates + TZ.
- Autocomplete:
  - Online via OpenStreetMap/Nominatim with debounced queries and usage-compliant User-Agent.
  - Cache last selections locally; provide offline fallback to manual lat/lon and timezone list.
- Timezone selection validated against tz database (e.g., Europe/London).

## 9. Configuration Model (v1)
- calculation.method: enum (MWL, NorthAmerica, UmmAlQura, Egyptian, Karachi, MoonsightingCommittee, …)
- calculation.madhab: enum (Shafi, Hanafi)
- calculation.highLatitudeRule: enum (AngleBased, MiddleOfNight, SeventhOfNight)
- location: { lat: number, lon: number, timezone: string, label?: string }
- adjustments: { fajr: number, sunrise: number, dhuhr: number, asr: number, maghrib: number, isha: number }
- rounding: enum (nearest, up, none)
- popup: { position: { x: number, y: number }, width: number, height: number, opacity: number, alwaysOnTop: boolean }
- theme: { mode: "light" | "dark" | "system", scheme: string }
- hotkey: string (e.g., "Ctrl+Alt+Space")
- notifications: { atPrayerStart: boolean, sound: boolean }
- files: { timetables: string[] }
- meta: { version: number }

## 10. Tauri Shell & OS Integration
- Global hotkey:
  - Register at startup; on failure, propose alternate chord and notify via tray.
  - Update registration on config change.
- System tray:
  - Menu: Show Popup, Settings, Theme toggle, Pause Notifications, Quit.
  - Badges/labels used sparingly.
- Windows bundling:
  - MSI/NSIS via Tauri bundler; set app identifier; icon resources.
- Auto-update:
  - Tauri updater configured with release feed; silent download; prompt to restart.
  - Channel: stable; telemetry-free.

## 11. Frontend (React + TypeScript)
- State:
  - Current schedule (today), current and next prayer, elapsed/remaining, source.
  - Settings slices for calculation, location, theme, popup, notifications, hotkey.
- UI:
  - Popup component:
    - Displays current + next, with countdown tick (setInterval).
    - Auto-hide after 30s (single timer reset on toggle).
    - Keyboard/mouse passthrough option; no focus steal.
  - Settings pages:
    - Calculation (method, madhab, high-latitude, rounding).
    - Location (search, manual lat/lon, timezone).
    - Adjustments (per-prayer sliders/inputs).
    - Appearance (theme, color scheme, opacity).
    - Popup (position/size with drag/resize, restore defaults).
    - Shortcuts (hotkey editor with conflict detection).
    - Files (add/remove timetables; validate and preview).
- Theming:
  - CSS variables for schemes; system preference detection; persisted mode.

## 12. Error Handling Strategy
- Input validation with precise user messages.
- Coordinates/timezone invalid → block calculation and highlight fields.
- Timetable parse errors → show file path, row/column; skip invalid lines; fallback to engine.
- Network errors (autocomplete) → degrade to manual entry silently; show banner in settings.
- Hotkey conflicts → tray warning with “Change hotkey” action.
- OS TZ vs stored TZ mismatch → non-blocking warning with quick “Use system TZ” button.

## 13. Testing Plan
- Rust unit tests:
  - Calculation across multiple methods (MWL, ISNA, UmmAlQura, Karachi, Egyptian, Moonsighting).
  - Asr madhab differences; high-latitude rules; DST transitions.
  - Adjustments and rounding correctness.
- Verification tests:
  - Compare computed times with reference APIs (e.g., AlAdhan) and local mosque schedules; assert deltas within acceptable tolerance (documented per method).
- Integration tests (Tauri):
  - Global hotkey registration and toggle behavior.
  - Source precedence (timetable vs engine).
  - Config persistence and migrations.
- UI automation (Playwright):
  - Popup shows exactly 30s (±100ms), countdown ticks, theme switch persists, opacity, positioning.
  - Settings flows and validation, hotkey editor interactions.
- File parsing tests:
  - JSON/CSV happy/edge cases; invalid dates/times; missing columns; wrong TZ.

## 14. Build, Signing & Updates
- Build:
  - Windows-only pipeline for v1; ensures Rust toolchain and Node LTS installed.
- Signing:
  - Use code-sign certificate in CI via secure secrets; never stored in repo.
  - Local dev builds unsigned with clear labeling.
- Updater:
  - Configure updater JSON feed (e.g., GitHub Releases); support delta updates if applicable.
  - Fail-safe rollback on update failure.

## 15. CI/CD
- GitHub Actions (or equivalent):
  - Jobs: lint (TS, Rust), tests (Rust + Playwright headless), build MSI, attach artifacts, publish release with updater manifest.
  - Cache Rust and Node dependencies; fail fast on test failures.

## 16. Privacy & Security
- No analytics; minimal external calls (autocomplete only when user types).
- Respect Nominatim usage policy (rate limits, user agent); allow disabling online lookup.
- Store config locally; never transmit sensitive data.
- Do not log secrets or personal data; redact file paths on crash reports if added later.

## 17. Performance Targets
- Cold start: < 200ms to show popup after hotkey (post-initialization).
- Binary: < 20–30 MB installed.
- Memory footprint: minimized via Rust core and lean React build.

## 18. Internationalization (Future)
- Prayer names localization; RTL support; locale-aware date/time formatting.

## 19. Roadmap
- v1 (Windows):
  - Core popup, hotkey, tray, engine, imports, settings, tests, signed installer, updater, verification report, user manual.
- v1.1:
  - Athan audio notifications; prayer-specific sounds.
  - Startup on login; “Do not disturb” windows.
  - Import profiles for popular mosque formats.
- v2:
  - Cross-platform (macOS/Linux), additional integrations, i18n, advanced scheduling.

## 20. Open Assumptions (Documented)
- Acceptable tolerance vs mosque times: configurable, default ±5 minutes for verification.
- Default hotkey may conflict on some systems; fallback logic included.
- Users provide code-signing cert for release builds; otherwise unsigned dev builds only.

## 21. Verification Report (Deliverable Outline)
- Cities and dates tested, method/madhab, computed times vs:
  - Local mosque timetable (attached/imported).
  - Reference API responses.
- Summaries of deltas with charts/tables and notes on method differences.

## 22. User Manual (Deliverable Outline)
- Installation, first run, setting location and method, adjusting times, hotkey setup.
- Importing timetables and resolving errors.
- Understanding countdown/elapsed displays.
- Troubleshooting (TZ mismatch, hotkey conflicts, network offline).

