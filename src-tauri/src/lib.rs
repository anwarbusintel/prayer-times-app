use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;
use chrono::{Datelike, Local as SysLocal, NaiveDate, Utc, Local, Days};
use serde::{Serialize, Deserialize};
use serde_json::Value;
use salah::prelude::*;
use tauri::{Manager, WebviewWindow, AppHandle};
use tauri::Emitter;
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, Modifiers, Code, ShortcutState};
use tauri::{image::Image, menu::{MenuBuilder, MenuItemBuilder}, tray::{TrayIconBuilder, TrayIconEvent}};

#[derive(Serialize)]
struct PrayerTimesDto {
  fajr: String,
  sunrise: String,
  dhuhr: String,
  asr: String,
  maghrib: String,
  isha: String,
}

#[derive(Serialize, Deserialize, Clone)]
#[serde(default)]
struct Adjustments {
  fajr: i32,
  sunrise: i32,
  dhuhr: i32,
  asr: i32,
  maghrib: i32,
  isha: i32,
}

impl Default for Adjustments {
  fn default() -> Self {
    Self { fajr: 0, sunrise: 0, dhuhr: 0, asr: 0, maghrib: 0, isha: 0 }
  }
}

#[derive(Serialize, Deserialize, Clone)]
#[serde(rename_all = "lowercase")]
enum RoundingMode {
  Nearest,
  Up,
  None,
}

impl Default for RoundingMode {
  fn default() -> Self { RoundingMode::Nearest }
}

#[derive(Serialize, Deserialize, Clone)]
#[serde(rename_all = "lowercase")]
enum ThemeMode {
  System,
  Light,
  Dark,
}

fn default_theme_mode() -> ThemeMode {
  ThemeMode::System
}

fn default_timezone() -> String {
  "Europe/London".to_string()
}

fn default_rounding() -> RoundingMode {
  RoundingMode::Nearest
}

#[derive(Serialize, Deserialize, Clone)]
struct AppConfig {
  latitude: f64,
  longitude: f64,
  method: String,
  madhab: String,
  hotkey: Option<String>,
  source: String,
  timetable_path: Option<String>,
  #[serde(default = "default_timezone")]
  timezone: String,
  #[serde(default)]
  adjustments: Adjustments,
  #[serde(default = "default_rounding")]
  rounding: RoundingMode,
  #[serde(default = "default_theme_mode")]
  theme_mode: ThemeMode,
}

impl Default for AppConfig {
  fn default() -> Self {
    Self {
      latitude: 51.5074,
      longitude: -0.1278,
      method: "MuslimWorldLeague".to_string(),
      madhab: "Shafi".to_string(),
      hotkey: Some("Ctrl+Alt+Space".to_string()),
      source: "calculator".to_string(),
      timetable_path: None,
      timezone: "Europe/London".to_string(),
      adjustments: Adjustments::default(),
      rounding: RoundingMode::Nearest,
      theme_mode: ThemeMode::System,
    }
  }
}

fn config_path(app: &AppHandle) -> std::path::PathBuf {
  let dir = app.path().app_config_dir().unwrap_or_else(|_| std::env::current_dir().unwrap());
  std::fs::create_dir_all(&dir).ok();
  dir.join("config.json")
}

fn load_config(app: &AppHandle) -> AppConfig {
  let path = config_path(app);
  if let Ok(bytes) = std::fs::read(path) {
    if let Ok(cfg) = serde_json::from_slice::<AppConfig>(&bytes) {
      return cfg;
    }
  }
  AppConfig::default()
}

fn save_config(app: &AppHandle, cfg: &AppConfig) -> Result<(), String> {
  let path = config_path(app);
  let data = serde_json::to_vec_pretty(cfg).map_err(|e| e.to_string())?;
  std::fs::write(path, data).map_err(|e| e.to_string())
}

fn parse_hotkey(s: &str) -> Option<Shortcut> {
  let parts: Vec<String> = s.split('+').map(|p| p.trim().to_uppercase()).collect();
  if parts.is_empty() {
    return None;
  }
  let mut mods = Modifiers::empty();
  let mut key: Option<Code> = None;
  for p in parts.iter() {
    match p.as_str() {
      "CTRL" | "CONTROL" => mods |= Modifiers::CONTROL,
      "ALT" => mods |= Modifiers::ALT,
      "SHIFT" => mods |= Modifiers::SHIFT,
      "SUPER" | "META" | "WIN" => mods |= Modifiers::SUPER,
      "SPACE" => key = Some(Code::Space),
      _ => {
        if p.len() == 1 {
          let c = p.chars().next().unwrap();
          if c.is_ascii_alphabetic() {
            key = Some(match c {
              'A' => Code::KeyA, 'B' => Code::KeyB, 'C' => Code::KeyC, 'D' => Code::KeyD, 'E' => Code::KeyE, 'F' => Code::KeyF,
              'G' => Code::KeyG, 'H' => Code::KeyH, 'I' => Code::KeyI, 'J' => Code::KeyJ, 'K' => Code::KeyK, 'L' => Code::KeyL,
              'M' => Code::KeyM, 'N' => Code::KeyN, 'O' => Code::KeyO, 'P' => Code::KeyP, 'Q' => Code::KeyQ, 'R' => Code::KeyR,
              'S' => Code::KeyS, 'T' => Code::KeyT, 'U' => Code::KeyU, 'V' => Code::KeyV, 'W' => Code::KeyW, 'X' => Code::KeyX,
              'Y' => Code::KeyY, 'Z' => Code::KeyZ, _ => Code::Space
            });
          } else if c.is_ascii_digit() {
            key = Some(match c {
              '0' => Code::Digit0, '1' => Code::Digit1, '2' => Code::Digit2, '3' => Code::Digit3, '4' => Code::Digit4,
              '5' => Code::Digit5, '6' => Code::Digit6, '7' => Code::Digit7, '8' => Code::Digit8, '9' => Code::Digit9, _ => Code::Space
            });
          }
        } else if p.starts_with('F') {
          key = Some(match p.as_str() {
            "F1" => Code::F1, "F2" => Code::F2, "F3" => Code::F3, "F4" => Code::F4, "F5" => Code::F5, "F6" => Code::F6,
            "F7" => Code::F7, "F8" => Code::F8, "F9" => Code::F9, "F10" => Code::F10, "F11" => Code::F11, "F12" => Code::F12,
            _ => Code::Space
          });
        }
      }
    }
  }
  key.map(|k| Shortcut::new(Some(mods), k))
}

#[tauri::command]
fn get_config(app: AppHandle) -> AppConfig {
  load_config(&app)
}

#[tauri::command]
fn set_config(app: AppHandle, cfg: AppConfig) -> Result<(), String> {
  save_config(&app, &cfg)?;
  let _ = app.global_shortcut().unregister_all();
  let hk = cfg.hotkey.as_deref().unwrap_or("Ctrl+Alt+Space");
  let parsed = parse_hotkey(hk).unwrap_or(Shortcut::new(Some(Modifiers::CONTROL | Modifiers::ALT), Code::Space));
  let _ = app.global_shortcut().register(parsed);
  let _ = app.emit_to("popup", "refresh_schedule", ());
  Ok(())
}

#[tauri::command]
fn get_today_schedule(app: AppHandle) -> PrayerTimesDto {
  let cfg = load_config(&app);
  // Local JSON timetable path
  if cfg.source == "local_json" {
    if let Some(ref p) = cfg.timetable_path {
      if let Ok(data) = std::fs::read_to_string(p) {
        if let Ok(json) = serde_json::from_str::<Value>(&data) {
          let now = SysLocal::now();
          let date_key = format!("{:04}-{:02}-{:02}", now.year(), now.month(), now.day());
          if let Some(mut dto) = extract_times_for_date(&json, &date_key) {
            dto = apply_adjustments_to_dto(dto, &cfg.adjustments);
            return dto;
          };
        }
      }
    }
  } else if cfg.source == "local_csv" {
    if let Some(ref p) = cfg.timetable_path {
      let now = SysLocal::now();
      let date_key = format!("{:04}-{:02}-{:02}", now.year(), now.month(), now.day());
      if let Some(mut dto) = extract_times_for_csv(p, &date_key) {
        dto = apply_adjustments_to_dto(dto, &cfg.adjustments);
        return dto;
      }
    }
  }
  let coords = Coordinates::new(cfg.latitude, cfg.longitude);
  let now = SysLocal::now();
  let date = NaiveDate::from_ymd_opt(now.year(), now.month(), now.day()).unwrap();
  let method = match cfg.method.as_str() {
    "UmmAlQura" => Method::UmmAlQura,
    "NorthAmerica" => Method::NorthAmerica,
    "MoonsightingCommittee" => Method::MoonsightingCommittee,
    "Karachi" => Method::Karachi,
    "Egyptian" => Method::Egyptian,
    "Dubai" => Method::Dubai,
    "Qatar" => Method::Qatar,
    "Kuwait" => Method::Kuwait,
    "Singapore" => Method::Singapore,
    "Turkey" => Method::Turkey,
    "Tehran" => Method::Tehran,
    _ => Method::MuslimWorldLeague,
  };
  let madhab = match cfg.madhab.as_str() {
    "Hanafi" => Madhab::Hanafi,
    _ => Madhab::Shafi,
  };
  let params = Configuration::with(method, madhab);
  let prayers = PrayerSchedule::new()
    .on(date)
    .for_location(coords)
    .with_configuration(params)
    .calculate()
    .expect("failed to calculate prayer times");
  let tz = cfg.timezone.parse::<chrono_tz::Tz>().ok();
  let mode = cfg.rounding.clone();
  let adj = cfg.adjustments.clone();
  let fmt_dt = |dt: chrono::DateTime<Utc>, minutes: i32| {
    if let Some(tzv) = tz {
      let d = dt.with_timezone(&tzv) + chrono::Duration::minutes(minutes as i64);
      format_rounded(d, &mode)
    } else {
      let d = dt.with_timezone(&Local) + chrono::Duration::minutes(minutes as i64);
      format_rounded(d, &mode)
    }
  };
  PrayerTimesDto {
    fajr: fmt_dt(prayers.time(Prayer::Fajr), adj.fajr),
    sunrise: fmt_dt(prayers.time(Prayer::Sunrise), adj.sunrise),
    dhuhr: fmt_dt(prayers.time(Prayer::Dhuhr), adj.dhuhr),
    asr: fmt_dt(prayers.time(Prayer::Asr), adj.asr),
    maghrib: fmt_dt(prayers.time(Prayer::Maghrib), adj.maghrib),
    isha: fmt_dt(prayers.time(Prayer::Isha), adj.isha),
  }
}

#[tauri::command]
fn get_schedule(app: AppHandle, offset_days: i32) -> PrayerTimesDto {
  let cfg = load_config(&app);
  if cfg.source == "local_json" {
    if let Some(ref p) = cfg.timetable_path {
      if let Ok(data) = std::fs::read_to_string(p) {
        if let Ok(json) = serde_json::from_str::<Value>(&data) {
          let now = SysLocal::now();
          let base = NaiveDate::from_ymd_opt(now.year(), now.month(), now.day()).unwrap();
          let target = if offset_days > 0 {
            base.checked_add_days(Days::new(offset_days as u64)).unwrap_or(base)
          } else if offset_days < 0 {
            base.checked_sub_days(Days::new((-offset_days) as u64)).unwrap_or(base)
          } else {
            base
          };
          let date_key = format!("{:04}-{:02}-{:02}", target.year(), target.month(), target.day());
          if let Some(mut dto) = extract_times_for_date(&json, &date_key) {
            dto = apply_adjustments_to_dto(dto, &cfg.adjustments);
            return dto;
          };
        }
      }
    }
  } else if cfg.source == "local_csv" {
    if let Some(ref p) = cfg.timetable_path {
      let now = SysLocal::now();
      let base = NaiveDate::from_ymd_opt(now.year(), now.month(), now.day()).unwrap();
      let target = if offset_days > 0 {
        base.checked_add_days(Days::new(offset_days as u64)).unwrap_or(base)
      } else if offset_days < 0 {
        base.checked_sub_days(Days::new((-offset_days) as u64)).unwrap_or(base)
      } else {
        base
      };
      let date_key = format!("{:04}-{:02}-{:02}", target.year(), target.month(), target.day());
      if let Some(mut dto) = extract_times_for_csv(p, &date_key) {
        dto = apply_adjustments_to_dto(dto, &cfg.adjustments);
        return dto;
      }
    }
  }
  let coords = Coordinates::new(cfg.latitude, cfg.longitude);
  let now = SysLocal::now();
  let base = NaiveDate::from_ymd_opt(now.year(), now.month(), now.day()).unwrap();
  let date = if offset_days > 0 {
    base.checked_add_days(Days::new(offset_days as u64)).unwrap_or(base)
  } else if offset_days < 0 {
    base.checked_sub_days(Days::new((-offset_days) as u64)).unwrap_or(base)
  } else {
    base
  };
  let method = match cfg.method.as_str() {
    "UmmAlQura" => Method::UmmAlQura,
    "NorthAmerica" => Method::NorthAmerica,
    "MoonsightingCommittee" => Method::MoonsightingCommittee,
    "Karachi" => Method::Karachi,
    "Egyptian" => Method::Egyptian,
    "Dubai" => Method::Dubai,
    "Qatar" => Method::Qatar,
    "Kuwait" => Method::Kuwait,
    "Singapore" => Method::Singapore,
    "Turkey" => Method::Turkey,
    "Tehran" => Method::Tehran,
    _ => Method::MuslimWorldLeague,
  };
  let madhab = match cfg.madhab.as_str() {
    "Hanafi" => Madhab::Hanafi,
    _ => Madhab::Shafi,
  };
  let params = Configuration::with(method, madhab);
  let prayers = PrayerSchedule::new()
    .on(date)
    .for_location(coords)
    .with_configuration(params)
    .calculate()
    .expect("failed to calculate prayer times");
  let tz = cfg.timezone.parse::<chrono_tz::Tz>().ok();
  let mode = cfg.rounding.clone();
  let adj = cfg.adjustments.clone();
  let fmt_dt = |dt: chrono::DateTime<Utc>, minutes: i32| {
    if let Some(tzv) = tz {
      let d = dt.with_timezone(&tzv) + chrono::Duration::minutes(minutes as i64);
      format_rounded(d, &mode)
    } else {
      let d = dt.with_timezone(&Local) + chrono::Duration::minutes(minutes as i64);
      format_rounded(d, &mode)
    }
  };
  PrayerTimesDto {
    fajr: fmt_dt(prayers.time(Prayer::Fajr), adj.fajr),
    sunrise: fmt_dt(prayers.time(Prayer::Sunrise), adj.sunrise),
    dhuhr: fmt_dt(prayers.time(Prayer::Dhuhr), adj.dhuhr),
    asr: fmt_dt(prayers.time(Prayer::Asr), adj.asr),
    maghrib: fmt_dt(prayers.time(Prayer::Maghrib), adj.maghrib),
    isha: fmt_dt(prayers.time(Prayer::Isha), adj.isha),
  }
}

fn validate_time_hhmm(s: &str) -> bool {
  if s.len() != 5 { return false; }
  let bytes = s.as_bytes();
  if bytes[2] != b':' { return false; }
  let h: i32 = match s[0..2].parse() { Ok(v) => v, Err(_) => return false };
  let m: i32 = match s[3..5].parse() { Ok(v) => v, Err(_) => return false };
  h >= 0 && h <= 23 && m >= 0 && m <= 59
}

fn extract_times_for_date(json: &Value, date_key: &str) -> Option<PrayerTimesDto> {
  if let Some(obj) = json.get(date_key).and_then(|v| v.as_object()) {
    let get = |k: &str| obj.get(k).and_then(|v| v.as_str()).unwrap_or("--:--").to_string();
    return Some(PrayerTimesDto {
      fajr: get("fajr"),
      sunrise: get("sunrise"),
      dhuhr: get("dhuhr"),
      asr: get("asr"),
      maghrib: get("maghrib"),
      isha: get("isha"),
    });
  }
  if let Some(entries) = json.get("entries").and_then(|v| v.as_array()) {
    for entry in entries {
      if let Some(d) = entry.get("date").and_then(|v| v.as_str()) {
        if d == date_key {
          let get = |k: &str| entry.get(k).and_then(|v| v.as_str()).unwrap_or("--:--").to_string();
          return Some(PrayerTimesDto {
            fajr: get("fajr"),
            sunrise: get("sunrise"),
            dhuhr: get("dhuhr"),
            asr: get("asr"),
            maghrib: get("maghrib"),
            isha: get("isha"),
          });
        }
      }
    }
  }
  None
}

#[tauri::command]
fn validate_timetable(path: String) -> Result<(), String> {
  if path.to_lowercase().ends_with(".csv") {
    validate_csv(&path)
  } else {
    let data = std::fs::read_to_string(&path).map_err(|e| e.to_string())?;
    let json: Value = serde_json::from_str(&data).map_err(|e| e.to_string())?;
    if json.is_object() && json.get("entries").is_some() {
      if let Some(entries) = json.get("entries").and_then(|v| v.as_array()) {
        for (i, entry) in entries.iter().enumerate() {
          let date = entry.get("date").and_then(|v| v.as_str()).ok_or_else(|| format!("entries[{i}].date missing"))?;
          if date.len() != 10 { return Err(format!("entries[{i}].date invalid")); }
          let fields = ["fajr","sunrise","dhuhr","asr","maghrib","isha"];
          for f in fields {
            let t = entry.get(f).and_then(|v| v.as_str()).ok_or_else(|| format!("entries[{i}].{f} missing"))?;
            if !validate_time_hhmm(t) { return Err(format!("entries[{i}].{f} invalid: {t}")); }
          }
        }
        return Ok(());
      }
      return Err("entries not an array".to_string());
    }
    if json.is_object() {
      if let Some(map) = json.as_object() {
        for (k, v) in map {
          if k.len() != 10 { return Err(format!("key invalid date: {k}")); }
          let obj = v.as_object().ok_or_else(|| format!("value for {k} not object"))?;
          let fields = ["fajr","sunrise","dhuhr","asr","maghrib","isha"];
          for f in fields {
            let t = obj.get(f).and_then(|x| x.as_str()).ok_or_else(|| format!("{k}.{f} missing"))?;
            if !validate_time_hhmm(t) { return Err(format!("{k}.{f} invalid: {t}")); }
          }
        }
        return Ok(());
      }
    }
    Err("unsupported JSON format".to_string())
  }
}

#[tauri::command]
fn validate_timezone(tz: String) -> Result<(), String> {
  tz.parse::<chrono_tz::Tz>()
    .map(|_| ())
    .map_err(|_| "Invalid timezone identifier".to_string())
}
fn show_popup(app: &AppHandle, gen: Arc<AtomicU64>) {
  let label = "popup";
  let existing = app.get_webview_window(label);
  let win: WebviewWindow = if let Some(w) = existing { w } else {
    tauri::WebviewWindowBuilder::new(app, label, tauri::WebviewUrl::default())
      .title("Prayer Times")
      .resizable(true)
      .inner_size(420.0, 300.0)
      .decorations(false)
      .transparent(false)
      .always_on_top(true)
      .build()
      .unwrap()
  };
  let _ = win.show();
  let _ = win.set_always_on_top(true);
  let _ = win.emit("refresh_schedule", ());
  let current = gen.fetch_add(1, Ordering::SeqCst) + 1;
  let gen_clone = gen.clone();
  let handle_win = win.clone();
  let _ = tauri::async_runtime::spawn(async move {
    let _ = tauri::async_runtime::spawn_blocking(move || {
      std::thread::sleep(Duration::from_secs(30));
    }).await;
    if gen_clone.load(Ordering::SeqCst) == current {
      let _ = handle_win.hide();
    }
  });
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
  let generation: Arc<AtomicU64> = Arc::new(AtomicU64::new(0));
  tauri::Builder::default()
    .plugin(
      tauri_plugin_global_shortcut::Builder::new()
        .with_handler({
          let gen = generation.clone();
          move |app, shortcut, event| {
            if matches!(event.state(), ShortcutState::Pressed) {
              if let Some(p) = app.get_webview_window("popup") {
                if p.is_visible().unwrap_or(false) {
                  let _ = p.hide();
                  let _ = gen.fetch_add(1, Ordering::SeqCst);
                  return;
                }
              }
              let g = gen.clone();
              show_popup(app, g);
            }
          }
        })
        .build()
    )
    .plugin(tauri_plugin_dialog::init())
    .plugin(tauri_plugin_http::init())
    .setup(move |app| {
      if cfg!(debug_assertions) {
        app.handle().plugin(
          tauri_plugin_log::Builder::default()
            .level(log::LevelFilter::Info)
            .build(),
        )?;
      }
      if let Some(main) = app.get_webview_window("main") {
        let _ = main.hide();
      }
      let cfg = load_config(&app.handle());
      let hk = cfg.hotkey.as_deref().unwrap_or("Ctrl+Alt+Space");
      let parsed = parse_hotkey(hk).unwrap_or(Shortcut::new(Some(Modifiers::CONTROL | Modifiers::ALT), Code::Space));
      let _ = app.handle().global_shortcut().unregister_all();
      let _ = app.handle().global_shortcut().register(parsed);
      let open_item = MenuItemBuilder::with_id("show_popup", "Show Popup").build(app)?;
      let prefs_item = MenuItemBuilder::with_id("preferences", "Preferences").build(app)?;
      let quit_item = MenuItemBuilder::with_id("quit", "Quit").build(app)?;
      let menu = MenuBuilder::new(app).items(&[&open_item, &prefs_item, &quit_item]).build()?;
      let icon_bytes: &[u8] = include_bytes!("../icons/32x32.png");
      let icon = Image::from_bytes(icon_bytes)?;
      let g2 = generation.clone();
      let _tray = TrayIconBuilder::new()
        .menu(&menu)
        .icon(icon)
        .on_menu_event(move |app, event| {
          match event.id.as_ref() {
            "show_popup" => {
              let gh = g2.clone();
              show_popup(app, gh);
            }
            "preferences" => {
              if let Some(main) = app.get_webview_window("main") {
                let _ = main.show();
                let _ = main.set_focus();
              } else {
                // recreate the main/preferences window if it was closed
                if let Ok(new_main) = tauri::WebviewWindowBuilder::new(app, "main", tauri::WebviewUrl::default())
                  .title("PrayerTimes")
                  .resizable(true)
                  .inner_size(820.0, 620.0)
                  .decorations(true)
                  .build() {
                    let _ = new_main.show();
                    let _ = new_main.set_focus();
                  }
              }
            }
            "quit" => {
              app.exit(0);
            }
            _ => {}
          }
        })
        .on_tray_icon_event({
          let g3 = generation.clone();
          move |tray, event| {
            match event {
              TrayIconEvent::Click { .. } | TrayIconEvent::DoubleClick { .. } => {
                let app = tray.app_handle();
                let gh = g3.clone();
                show_popup(&app, gh);
              }
              _ => {}
            }
          }
        })
        .build(app)?;
      Ok(())
    })
    .invoke_handler(tauri::generate_handler![get_today_schedule, get_schedule, get_config, set_config, validate_timetable, validate_timezone])
    .run(tauri::generate_context!())
    .expect("error while running tauri application");
}

fn extract_times_for_csv(path: &str, date_key: &str) -> Option<PrayerTimesDto> {
  let mut rdr = match csv::ReaderBuilder::new().has_headers(true).from_path(path) {
    Ok(r) => r,
    Err(_) => return None,
  };
  let headers = rdr.headers().ok()?.iter().map(|s| s.to_string().to_lowercase()).collect::<Vec<_>>();
  let idx = |name: &str| headers.iter().position(|h| h == name).map(|i| i as u32);
  let i_date = idx("date")?;
  let i_fajr = idx("fajr")?;
  let i_sunrise = idx("sunrise")?;
  let i_dhuhr = idx("dhuhr")?;
  let i_asr = idx("asr")?;
  let i_maghrib = idx("maghrib")?;
  let i_isha = idx("isha")?;
  for result in rdr.records() {
    if let Ok(rec) = result {
      let date = rec.get(i_date as usize)?;
      if date == date_key {
        return Some(PrayerTimesDto {
          fajr: rec.get(i_fajr as usize)?.to_string(),
          sunrise: rec.get(i_sunrise as usize)?.to_string(),
          dhuhr: rec.get(i_dhuhr as usize)?.to_string(),
          asr: rec.get(i_asr as usize)?.to_string(),
          maghrib: rec.get(i_maghrib as usize)?.to_string(),
          isha: rec.get(i_isha as usize)?.to_string(),
        });
      }
    }
  }
  None
}

fn validate_csv(path: &str) -> Result<(), String> {
  let mut rdr = csv::ReaderBuilder::new().has_headers(true).from_path(path).map_err(|e| e.to_string())?;
  let headers = rdr.headers().map_err(|e| e.to_string())?.iter().map(|s| s.to_string().to_lowercase()).collect::<Vec<_>>();
  let idx = |name: &str| headers.iter().position(|h| h == name).ok_or_else(|| format!("missing column: {name}"));
  let i_date = idx("date")?;
  let i_fajr = idx("fajr")?;
  let i_sunrise = idx("sunrise")?;
  let i_dhuhr = idx("dhuhr")?;
  let i_asr = idx("asr")?;
  let i_maghrib = idx("maghrib")?;
  let i_isha = idx("isha")?;
  for (row_idx, result) in rdr.records().enumerate() {
    let rec = result.map_err(|e| e.to_string())?;
    let date = rec.get(i_date).ok_or_else(|| format!("row {}: date missing", row_idx + 1))?;
    if date.len() != 10 { return Err(format!("row {}: invalid date {}", row_idx + 1, date)); }
    let mut check = |col_idx: usize, name: &str| {
      let v = rec.get(col_idx).ok_or_else(|| format!("row {}: {} missing", row_idx + 1, name))?.to_string();
      if !validate_time_hhmm(&v) { return Err(format!("row {}: {} invalid {}", row_idx + 1, name, v)); }
      Ok::<(), String>(())
    };
    check(i_fajr, "fajr")?;
    check(i_sunrise, "sunrise")?;
    check(i_dhuhr, "dhuhr")?;
    check(i_asr, "asr")?;
    check(i_maghrib, "maghrib")?;
    check(i_isha, "isha")?;
  }
  Ok(())
}

fn apply_adjustments_to_dto(mut dto: PrayerTimesDto, adj: &Adjustments) -> PrayerTimesDto {
  let map = |s: String, add: i32| -> String {
    let parts: Vec<&str> = s.split(':').collect();
    if parts.len() != 2 { return s; }
    let h: i32 = parts[0].parse().unwrap_or(0);
    let m: i32 = parts[1].parse().unwrap_or(0);
    let total = ((h * 60 + m + add).rem_euclid(24 * 60)) as i32;
    let nh = total / 60;
    let nm = total % 60;
    format!("{:02}:{:02}", nh, nm)
  };
  dto.fajr = map(dto.fajr, adj.fajr);
  dto.sunrise = map(dto.sunrise, adj.sunrise);
  dto.dhuhr = map(dto.dhuhr, adj.dhuhr);
  dto.asr = map(dto.asr, adj.asr);
  dto.maghrib = map(dto.maghrib, adj.maghrib);
  dto.isha = map(dto.isha, adj.isha);
  dto
}

fn format_rounded<Tz>(dt: chrono::DateTime<Tz>, mode: &RoundingMode) -> String
where
  Tz: chrono::TimeZone,
  Tz::Offset: std::fmt::Display,
{
  use chrono::Timelike;
  match mode {
    RoundingMode::None => dt.format("%H:%M").to_string(),
    RoundingMode::Nearest => {
      let sec = dt.time().second() as i64;
      let adj = if sec >= 30 { 60 - sec } else { -sec };
      let d2 = dt + chrono::Duration::seconds(adj);
      d2.format("%H:%M").to_string()
    }
    RoundingMode::Up => {
      let sec = dt.time().second() as i64;
      let adj = if sec > 0 { 60 - sec } else { 0 };
      let d2 = dt + chrono::Duration::seconds(adj);
      d2.format("%H:%M").to_string()
    }
  }
}
