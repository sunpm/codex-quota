use crate::{
    monitor::{self, controller},
    state::{AntigravitySource, AppSnapshot, QuotaRetry, UpdateState},
};
use quota_core::{localized_format, CodexCredits, Language};
use std::{collections::HashMap, sync::Mutex, time::Duration};
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_opener::OpenerExt;

pub fn system_language() -> Language {
    #[cfg(target_os = "macos")]
    let chinese = objc2_foundation::NSLocale::preferredLanguages().firstObject()
        .is_some_and(|tag| tag.to_string().split('-').next().is_some_and(|base| base.eq_ignore_ascii_case("zh")));
    #[cfg(windows)]
    // A LANGID stores its primary language in the low ten bits (Chinese = 0x04).
    let chinese = unsafe { windows_sys::Win32::Globalization::GetUserDefaultUILanguage() } & 0x03ff == 0x04;
    #[cfg(not(any(target_os = "macos", windows)))]
    let chinese = false;
    if chinese { Language::Chinese } else { Language::English }
}

pub fn open_window(app: &AppHandle) {
    #[cfg(target_os = "macos")]
    let _ = app.set_activation_policy(tauri::ActivationPolicy::Regular);
    if let Some(window) = app.get_webview_window("main") {
        let opening = !window.is_visible().unwrap_or(false) || window.is_minimized().unwrap_or(false);
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
        if opening {
            let _ = app.emit_to("main", "window-visibility", true);
            controller(app).window_opened.notify_one();
        }
    }
}

#[cfg(target_os = "macos")]
mod macos_tray;

const CODEX_TRAY: &str = "codex";
const ANTIGRAVITY_TRAY: &str = "antigravity";
const CODEX_ICON: &[u8] = include_bytes!("../icons/tray-codex.png");
const ANTIGRAVITY_ICON: &[u8] = include_bytes!("../icons/tray-antigravity.png");
#[cfg(target_os = "macos")]
const MACOS_TRAY: &str = "quota";
#[cfg(target_os = "macos")]
const TRAY_ICONS: [(&str, &[u8]); 1] = [(MACOS_TRAY, CODEX_ICON)];
#[cfg(not(target_os = "macos"))]
const TRAY_ICONS: [(&str, &[u8]); 2] = [
    (ANTIGRAVITY_TRAY, ANTIGRAVITY_ICON),
    (CODEX_TRAY, CODEX_ICON),
];

/// 解码单色托盘图标；`white` 为真时保留透明度、把像素改为白色，供深色任务栏使用。
fn tray_icon(bytes: &[u8], white: bool) -> tauri::Result<tauri::image::Image<'static>> {
    let image = tauri::image::Image::from_bytes(bytes)?;
    if !white {
        return Ok(image.to_owned());
    }
    let mut rgba = image.rgba().to_vec();
    for pixel in rgba.chunks_exact_mut(4) {
        pixel[..3].fill(255);
    }
    Ok(tauri::image::Image::new_owned(rgba, image.width(), image.height()))
}

/// Windows 托盘图标不支持模板着色，按任务栏（系统）主题切换黑 / 白图标。
#[cfg(windows)]
pub mod taskbar_theme {
    use super::*;
    use std::sync::atomic::{AtomicU8, Ordering};

    /// 已应用的图标状态：0 未应用，1 黑色（浅色任务栏），2 白色（深色任务栏）。
    static APPLIED: AtomicU8 = AtomicU8::new(0);

    /// 任务栏颜色跟随 `SystemUsesLightTheme`，而非应用主题；读取失败或缺失时按深色处理（旧版 Windows 10 默认深色任务栏）。
    fn taskbar_is_dark() -> bool {
        use windows_sys::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_DWORD};
        let key: Vec<u16> = "Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize\0".encode_utf16().collect();
        let name: Vec<u16> = "SystemUsesLightTheme\0".encode_utf16().collect();
        let mut value: u32 = 0;
        let mut size = std::mem::size_of::<u32>() as u32;
        let status = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                key.as_ptr(),
                name.as_ptr(),
                RRF_RT_REG_DWORD,
                std::ptr::null_mut(),
                (&mut value as *mut u32).cast(),
                &mut size,
            )
        };
        status != 0 || value == 0
    }

    /// 读取任务栏主题，仅在变化时替换两个托盘图标。
    pub fn sync(app: &AppHandle) {
        let dark = taskbar_is_dark();
        let state = if dark { 2 } else { 1 };
        if APPLIED.swap(state, Ordering::Relaxed) == state {
            return;
        }
        for (id, bytes) in TRAY_ICONS {
            if let (Some(tray), Ok(icon)) = (app.tray_by_id(id), tray_icon(bytes, dark)) {
                let _ = tray.set_icon(Some(icon));
            }
        }
    }
}

pub(crate) fn visible_services(snapshot: &AppSnapshot) -> (bool, bool) {
    let settings = &snapshot.settings;
    (
        settings.show_tray && settings.monitoring_enabled,
        settings.antigravity_show_tray && settings.antigravity_enabled,
    )
}

#[cfg(target_os = "macos")]
pub fn closed_window_policy(snapshot: &AppSnapshot) -> tauri::ActivationPolicy {
    let (codex, antigravity) = visible_services(snapshot);
    if snapshot.settings.hide_dock_on_close && (codex || antigravity || !snapshot.settings.tray_today_metrics.is_empty()) {
        tauri::ActivationPolicy::Accessory
    } else {
        tauri::ActivationPolicy::Regular
    }
}

pub fn update_tray(app: &AppHandle, snapshot: &AppSnapshot) {
    let language = snapshot.language();
    let (codex_visible, antigravity_visible) = visible_services(snapshot);
    let time = crate::state::now();
    let codex = codex_visible.then(|| codex_tray_content(snapshot, language, time));
    let antigravity = antigravity_visible.then(|| antigravity_tray_content(snapshot, language, time));
    // 关窗或限流时也要在到期的那一刻重算菜单栏数字、进度图标和刷新入口。
    let next_change = codex.iter().chain(&antigravity).flat_map(|section| {
        section.items.iter().filter_map(|item| match item {
            TrayMenuItemSpec::Quota { resets_at, .. } => *resets_at,
            _ => None,
        }).chain(section.retry.map(|retry| retry.at))
    }).filter(|at| *at > time).min_by(f64::total_cmp);
    *app.state::<TrayCountdowns>().next_change.lock().unwrap() = next_change;
    // 系统主题切换不一定触发窗口主题事件，随每次托盘更新复查任务栏颜色。
    #[cfg(windows)]
    taskbar_theme::sync(app);
    #[cfg(not(target_os = "macos"))]
    for (id, content) in [(CODEX_TRAY, codex), (ANTIGRAVITY_TRAY, antigravity)] {
        apply_tray_content(app, id, content.into_iter().collect(), snapshot);
    }
    #[cfg(target_os = "macos")]
    {
        apply_tray_content(app, MACOS_TRAY, codex.into_iter().chain(antigravity).collect(), snapshot);
        let hidden = app
            .get_webview_window("main")
            .is_some_and(|w| !w.is_visible().unwrap_or(true));
        if hidden {
            let _ = app.set_activation_policy(closed_window_policy(snapshot));
        }
    }
}

/// 托盘下拉菜单中各个条目的规格说明
enum TrayMenuItemSpec {
    /// 带有彩色进度条的额度行，点击可唤起主面板
    Quota {
        label: String,
        remaining_percent: Option<f64>,
        resets_at: Option<f64>,
    },
    /// 可点击的辅助信息行（如重置卡数量），点击唤起面板
    ActionNote(String),
    Deadline { label: String, timestamp: Option<f64>, expires: bool },
    /// 静态只读信息行（如错误、提示或刷新状态）
    Info(String),
}

struct TrayContent {
    service: &'static str,
    retry: Option<QuotaRetry>,
    title: String,
    #[cfg(target_os = "macos")]
    row: TrayRow,
    tooltip: String,
    items: Vec<TrayMenuItemSpec>,
}

#[cfg(target_os = "macos")]
struct TrayRow {
    service: &'static str,
    values: TrayValues,
    stale: bool,
}

#[cfg(target_os = "macos")]
enum TrayValues {
    Columns([String; 2]),
    Single(String),
}

#[derive(Default)]
struct TrayCountdowns {
    items: Mutex<HashMap<&'static str, Vec<TrayCountdown>>>,
    next_change: Mutex<Option<f64>>,
}

struct TrayCountdown {
    language: Language,
    item: tauri::menu::IconMenuItem<tauri::Wry>,
    label: String,
    timestamp: Option<f64>,
    expires: bool,
    text: String,
}

fn deadline_text(language: Language, label: &str, timestamp: Option<f64>, expires: bool, now: f64) -> String {
    let action = if expires { language.text("到期", "Expires") } else { language.text("重置", "Resets") };
    let prefix = if label.is_empty() { String::new() } else { format!("{label} · ") };
    let Some(date) = timestamp.and_then(|time| chrono::DateTime::from_timestamp(time as i64, 0)) else {
        let unknown = if expires { language.text("到期时间未知", "Expiry time unknown") } else { language.text("重置时间未知", "Reset time unknown") };
        return format!("{prefix}{unknown}");
    };
    let remaining = (timestamp.unwrap() - now).ceil().max(0.0) as u64;
    let duration = if remaining == 0 {
        if expires { language.text("已到期", "Expired").into() } else { language.text("等待实际重置", "Awaiting reset").into() }
    } else {
        let value = if remaining > 86400 {
            localized_format!(language, "{} 天 {} 小时", "{}d {}h", remaining / 86400, remaining % 86400 / 3600)
        } else if remaining > 3600 {
            localized_format!(language, "{} 小时 {:02} 分", "{}h {:02}m", remaining / 3600, remaining % 3600 / 60)
        } else {
            localized_format!(language, "{} 分 {:02} 秒", "{}m {:02}s", remaining / 60, remaining % 60)
        };
        localized_format!(language, "{value}后{action}", "{action} in {value}")
    };
    if expires {
        format!("{prefix}{duration} · {}", date.with_timezone(&chrono::Local).format(language.text("%m-%d %H:%M", "%b %-d %H:%M")))
    } else {
        format!("{prefix}{duration}")
    }
}

/// 绘制菜单项中的彩色胶囊/环形进度条图标。
/// macOS 上生成 88×36 像素（Retina 对应 44×18 pt 菜单项）的圆角胶囊进度条；
/// 非 macOS（如 Windows）上生成 32×32 像素（对应 16×16 pt）的迷你环形进度圈。
fn create_progress_capsule_icon(remaining_percent: Option<f64>) -> tauri::image::Image<'static> {
    #[cfg(target_os = "macos")]
    {
        const WIDTH: usize = 88;
        const HEIGHT: usize = 36;
        let mut rgba = vec![0u8; WIDTH * HEIGHT * 4];

        // 胶囊几何参数：水平宽度 84px，高度 14px，圆角半径 7px，垂直居中
        let x_start = 2.0_f64;
        let x_end = 86.0_f64;
        let bar_width = x_end - x_start;
        let radius = 7.0_f64;
        let y_center = 18.0_f64;
        let seg_x0 = x_start + radius;
        let seg_x1 = x_end - radius;

        let (fill_w, fill_color) = match remaining_percent {
            Some(p) => {
                let clamped = p.clamp(0.0, 100.0);
                let fill = bar_width * (clamped / 100.0);
                // 状态色统一遵循设计系统：<=20% 警示红；<=50% 预警橙；>50% 优雅主蓝
                let color = if clamped <= 20.0 {
                    (220u8, 53u8, 69u8)
                } else if clamped <= 50.0 {
                    (217u8, 119u8, 6u8)
                } else {
                    (49u8, 120u8, 183u8)
                };
                (fill, Some(color))
            }
            None => (0.0, None),
        };

        let track_color = (135u8, 140u8, 150u8);
        let track_base_alpha = 0.28_f64;

        for py in 0..HEIGHT {
            for px in 0..WIDTH {
                let x = px as f64 + 0.5;
                let y = py as f64 + 0.5;

                let clamped_x = x.clamp(seg_x0, seg_x1);
                let dx = x - clamped_x;
                let dy = y - y_center;
                let dist = (dx * dx + dy * dy).sqrt();

                let sdf_track = dist - radius;
                let alpha_track = (0.5 - sdf_track).clamp(0.0, 1.0);
                if alpha_track <= 0.0 {
                    continue;
                }

                let fill_alpha = if fill_color.is_some() {
                    if fill_w >= bar_width {
                        alpha_track
                    } else if fill_w <= 0.0 {
                        0.0
                    } else {
                        let fill_x = x_start + fill_w;
                        let cutoff_alpha = (fill_x - x + 0.5).clamp(0.0, 1.0);
                        alpha_track * cutoff_alpha
                    }
                } else {
                    0.0
                };

                let track_a = track_base_alpha * alpha_track;
                let fill_a = 0.95_f64 * fill_alpha;

                let (out_r, out_g, out_b, out_a) = if fill_a > 0.0 {
                    let (fr, fg, fb) = fill_color.unwrap();
                    let combined_a = fill_a + track_a * (1.0 - fill_a);
                    let r = (fr as f64 * fill_a + track_color.0 as f64 * track_a * (1.0 - fill_a)) / combined_a;
                    let g = (fg as f64 * fill_a + track_color.1 as f64 * track_a * (1.0 - fill_a)) / combined_a;
                    let b = (fb as f64 * fill_a + track_color.2 as f64 * track_a * (1.0 - fill_a)) / combined_a;
                    (r, g, b, combined_a)
                } else {
                    (track_color.0 as f64, track_color.1 as f64, track_color.2 as f64, track_a)
                };

                let idx = (py * WIDTH + px) * 4;
                rgba[idx] = out_r.round() as u8;
                rgba[idx + 1] = out_g.round() as u8;
                rgba[idx + 2] = out_b.round() as u8;
                rgba[idx + 3] = (out_a * 255.0).round().clamp(0.0, 255.0) as u8;
            }
        }

        tauri::image::Image::new_owned(rgba, WIDTH as u32, HEIGHT as u32)
    }

    #[cfg(not(target_os = "macos"))]
    {
        const SIZE: usize = 32;
        let mut rgba = vec![0u8; SIZE * SIZE * 4];
        let center = 16.0_f64;
        let r_mid = 10.0_f64;
        let half_width = 2.5_f64;

        let (fill_frac, fill_color) = match remaining_percent {
            Some(p) => {
                let clamped = p.clamp(0.0, 100.0);
                let color = if clamped <= 20.0 {
                    (220u8, 53u8, 69u8)
                } else if clamped <= 50.0 {
                    (217u8, 119u8, 6u8)
                } else {
                    (49u8, 120u8, 183u8)
                };
                (clamped / 100.0, Some(color))
            }
            None => (0.0, None),
        };

        let track_color = (135u8, 140u8, 150u8);
        let track_base_alpha = 0.35_f64;

        for py in 0..SIZE {
            for px in 0..SIZE {
                let x = px as f64 + 0.5;
                let y = py as f64 + 0.5;

                let dx = x - center;
                let dy = y - center;
                let dist = (dx * dx + dy * dy).sqrt();

                let sdf_ring = (dist - r_mid).abs() - half_width;
                let alpha_ring = (0.5 - sdf_ring).clamp(0.0, 1.0);
                if alpha_ring <= 0.0 {
                    continue;
                }

                let angle = (-dy).atan2(-dx) + std::f64::consts::PI;
                let frac = ((angle + std::f64::consts::FRAC_PI_2) % (2.0 * std::f64::consts::PI)) / (2.0 * std::f64::consts::PI);

                let fill_alpha = if fill_color.is_some() && frac <= fill_frac {
                    alpha_ring
                } else {
                    0.0
                };

                let track_a = track_base_alpha * alpha_ring;
                let fill_a = 0.95_f64 * fill_alpha;

                let (out_r, out_g, out_b, out_a) = if fill_a > 0.0 {
                    let (fr, fg, fb) = fill_color.unwrap();
                    let combined_a = fill_a + track_a * (1.0 - fill_a);
                    let r = (fr as f64 * fill_a + track_color.0 as f64 * track_a * (1.0 - fill_a)) / combined_a;
                    let g = (fg as f64 * fill_a + track_color.1 as f64 * track_a * (1.0 - fill_a)) / combined_a;
                    let b = (fb as f64 * fill_a + track_color.2 as f64 * track_a * (1.0 - fill_a)) / combined_a;
                    (r, g, b, combined_a)
                } else {
                    (track_color.0 as f64, track_color.1 as f64, track_color.2 as f64, track_a)
                };

                let idx = (py * SIZE + px) * 4;
                rgba[idx] = out_r.round() as u8;
                rgba[idx + 1] = out_g.round() as u8;
                rgba[idx + 2] = out_b.round() as u8;
                rgba[idx + 3] = (out_a * 255.0).round().clamp(0.0, 255.0) as u8;
            }
        }

        tauri::image::Image::new_owned(rgba, SIZE as u32, SIZE as u32)
    }
}

fn quota_timestamp(language: Language, timestamp: Option<f64>, stale: bool, ide: bool) -> Option<String> {
    let time = chrono::DateTime::from_timestamp(timestamp? as i64, 0)?.with_timezone(&chrono::Local);
    let format = if stale || time.date_naive() != chrono::Local::now().date_naive() {
        language.text("%m-%d %H:%M", "%b %-d %H:%M")
    } else {
        "%H:%M"
    };
    let label = if ide { language.text("上次观察到变化", "Last observed change") } else { language.text("更新于", "Updated") };
    let tag = if stale { language.text("（已过期）", " (stale)") } else { "" };
    Some(format!("{label} {}{tag}", time.format(format)))
}

fn plan_label(plan: &str) -> String {
    if plan.eq_ignore_ascii_case("prolite") {
        return "Pro Lite".into();
    }
    plan.split('_').map(|word| {
        let mut chars = word.chars();
        match chars.next() {
            Some(first) => format!("{}{}", first.to_ascii_uppercase(), chars.as_str()),
            None => String::new(),
        }
    }).collect::<Vec<_>>().join(" ")
}

fn percent_text(value: Option<f64>) -> String {
    value.map_or_else(|| "—".into(), |v| format!("{}%", v.floor() as u64))
}

fn codex_tray_content(snapshot: &AppSnapshot, language: Language, time: f64) -> TrayContent {
    let quota = &snapshot.quota;
    let retry = quota.retry.filter(|r| r.at > time);
    let stale = quota.error.is_some() || retry.is_some_and(|r| r.limited);
    let remaining = |window: &quota_core::QuotaWindow| {
        window.resets_at.is_none_or(|at| at > time).then(|| window.remaining())
    };
    let mut windows: Vec<_> = quota.windows.iter().collect();
    windows.sort_by_key(|window| (window.bucket != "codex", window.duration_minutes.unwrap_or(i64::MAX)));
    let has_codex = windows.first().is_some_and(|window| window.bucket == "codex");
    let mut items = Vec::new();
    let mut tooltip_lines = Vec::new();
    #[cfg(target_os = "macos")]
    let readings = [300, 10080].map(|minutes| {
        windows.iter()
            .find(|window| (!has_codex || window.bucket == "codex") && window.duration_minutes == Some(minutes))
            .map(|window| percent_text(remaining(window)))
    });
    #[cfg(target_os = "macos")]
    let values = match readings {
        [None, Some(weekly)] => TrayValues::Single(weekly),
        columns => TrayValues::Columns(columns.map(|value| value.unwrap_or_else(|| "—".into()))),
    };

    for window in windows {
        let name = if window.bucket == "codex" {
            window.display_label(language)
        } else {
            format!("{} · {}", window.name, window.display_label(language))
        };
        let percent = remaining(window);
        let value = percent_text(percent);
        items.push(TrayMenuItemSpec::Quota {
            label: localized_format!(language, "{name} · 剩余 {value}", "{name} · {value} remaining"),
            remaining_percent: percent,
            resets_at: window.resets_at,
        });
        if !has_codex || window.bucket == "codex" {
            let reset = reset_time(language, window.resets_at);
            tooltip_lines.push(localized_format!(language, "{name}：剩余 {value}{reset}", "{name}: {value} remaining{reset}"));
        }
    }

    if let Some(limit) = &quota.individual_limit {
        let resets_at = limit.resets_at.map(|time| time as f64);
        let remaining = resets_at.is_none_or(|at| at > time).then_some(limit.remaining_percent);
        let value = percent_text(remaining);
        let label = localized_format!(language, "个人支出限额 · 剩余 {value}", "Individual spending limit · {value} remaining");
        tooltip_lines.push(format!("{label}{}", reset_time(language, resets_at)));
        items.push(TrayMenuItemSpec::Quota { label, remaining_percent: remaining, resets_at });
    }
    if let Some(credits) = &quota.credits {
        let balance = match credits {
            CodexCredits::Balance(value) => value.as_str(),
            CodexCredits::Unlimited => language.text("不限量", "Unlimited"),
        };
        items.push(TrayMenuItemSpec::ActionNote(localized_format!(language, "积分余额 · {balance}", "Credits · {balance}")));
    }
    if let Some(credits) = &quota.reset_credits {
        if credits.available_count > 0 {
            items.push(TrayMenuItemSpec::ActionNote(localized_format!(language, "重置卡 · {} 张可用", "Reset credits · {} available", credits.available_count)));
            tooltip_lines.push(localized_format!(language, "可用重置卡：{} 张", "Available reset credits: {}", credits.available_count));
            let available = credits.available_credits();
            for (index, credit) in available.iter().enumerate() {
                items.push(TrayMenuItemSpec::Deadline {
                    label: localized_format!(language, "重置卡 {}", "Reset credit {}", index + 1), timestamp: credit.expires_at, expires: true,
                });
            }
            if (available.len() as u64) < credits.available_count {
                items.push(TrayMenuItemSpec::Info(language.text("到期明细不完整", "Some expiry dates are unavailable").into()));
            }
        }
    }

    if let Some(message) = crate::i18n::quota_error_text(quota.error.as_ref(), retry, language) {
        items.push(TrayMenuItemSpec::Info(format!("⚠️ {message}")));
        tooltip_lines.push(message);
    }
    if let Some(note) = quota_timestamp(language, quota.last_success, stale, false) {
        tooltip_lines.push(note.clone());
        items.push(TrayMenuItemSpec::Info(note));
    }
    if items.is_empty() {
        let waiting = language.text("等待额度数据", "Waiting for quota data");
        items.push(TrayMenuItemSpec::Info(waiting.into()));
        tooltip_lines.push(waiting.into());
    }

    TrayContent {
        service: CODEX_TRAY,
        retry,
        title: match &quota.plan_type {
            Some(plan) => format!("Codex · {}", plan_label(plan)),
            None => language.text("Codex 额度", "Codex quota").into(),
        },
        #[cfg(target_os = "macos")]
        row: TrayRow { service: CODEX_TRAY, values, stale },
        tooltip: tooltip_lines.join("\n"),
        items,
    }
}

fn reset_time(language: Language, timestamp: Option<f64>) -> String {
    let Some(date) = timestamp.and_then(|t| chrono::DateTime::from_timestamp(t as i64, 0)) else {
        return String::new();
    };
    let date = date.with_timezone(&chrono::Local);
    let formatted = date.format(language.text("%m-%d %H:%M", "%b %-d %H:%M"));
    localized_format!(language, " · {formatted} 重置", " · resets {formatted}")
}

fn antigravity_name(group: &str, name: &str) -> String {
    if group == name || group.is_empty() {
        name.into()
    } else {
        format!("{group} · {name}")
    }
}

#[cfg(target_os = "macos")]
fn antigravity_summary(snapshot: &AppSnapshot, language: Language, tooltip: &mut Vec<String>, time: f64) -> TrayValues {
    let buckets = snapshot.antigravity.groups.iter()
        .flat_map(|group| group.buckets.iter().map(move |bucket| (group, bucket)))
        .filter(|(_, bucket)| !bucket.disabled);
    let has_window_type = buckets.clone().any(|(_, bucket)| matches!(bucket.window.as_deref(), Some("5h" | "weekly")));
    let mut minimum = |window: Option<&str>, label: &str| {
        let selected = buckets.clone()
            .filter(|(_, bucket)| bucket.resets_at.is_none_or(|at| at > time))
            .filter(|(_, bucket)| window.is_none() || bucket.window.as_deref() == window)
            .filter_map(|(group, bucket)| Some((group, bucket, bucket.remaining_percent?)))
            .min_by(|a, b| a.2.total_cmp(&b.2));
        let (value, detail) = if let Some((group, bucket, percent)) = selected {
            let model = match snapshot.settings.antigravity_source {
                crate::state::AntigravitySource::Ide => bucket.name.clone(),
                crate::state::AntigravitySource::Desktop => group.name.clone(),
                crate::state::AntigravitySource::Cli => antigravity_name(&group.name, &bucket.name),
            };
            let reset = reset_time(language, bucket.resets_at);
            (format!("{}%", percent.floor() as u64), format!(" · {model}{reset}"))
        } else {
            ("—".into(), String::new())
        };
        tooltip.push(localized_format!(language, "{label}：{value}{detail}", "{label}: {value}{detail}"));
        value
    };
    if !has_window_type && buckets.clone().any(|(_, bucket)| bucket.remaining_percent.is_some()) {
        return TrayValues::Single(minimum(None, language.text("最低已知剩余", "Lowest known remaining quota")));
    }
    TrayValues::Columns([
        minimum(Some("5h"), language.text("5 小时额度", "5-hour quota")),
        minimum(Some("weekly"), language.text("周额度", "Weekly quota")),
    ])
}

fn antigravity_tray_content(snapshot: &AppSnapshot, language: Language, time: f64) -> TrayContent {
    let quota = &snapshot.antigravity;
    let retry = quota.retry.filter(|r| r.at > time);
    let stale = quota.error.is_some() || retry.is_some_and(|r| r.limited);
    let mut items = Vec::new();
    let mut tooltip_lines = Vec::new();
    #[cfg(target_os = "macos")]
    let values = antigravity_summary(snapshot, language, &mut tooltip_lines, time);
    #[cfg(not(target_os = "macos"))]
    {
        let mut buckets = quota.groups.iter().flat_map(|group| &group.buckets).filter(|bucket| !bucket.disabled);
        let minimum = buckets.clone().filter(|b| b.resets_at.is_none_or(|at| at > time))
            .filter_map(|bucket| bucket.remaining_percent).reduce(f64::min);
        let value = percent_text(minimum);
        let status = if stale { " !" } else if quota.refreshing { " …" } else if buckets.any(|bucket| bucket.remaining_percent.is_none()) { " ?" } else { "" };
        tooltip_lines.push(localized_format!(language, "最低已知剩余 {value}{status}", "Lowest known remaining quota: {value}{status}"));
    }

    for group in &quota.groups {
        let group_name = if snapshot.settings.antigravity_source == crate::state::AntigravitySource::Ide {
            language.text("IDE 本地快照", "Local IDE snapshot")
        } else { &group.name };
        for bucket in &group.buckets {
            let window = match bucket.window.as_deref() {
                Some("5h") => language.text("五小时额度", "5-hour quota"),
                Some("weekly") => language.text("周额度", "Weekly quota"),
                _ => language.text("额度", "Quota"),
            };
            let display_name = antigravity_name(group_name, &bucket.name);
            let expired = bucket.resets_at.is_some_and(|at| at <= time);
            let remaining_percent = bucket.remaining_percent.filter(|_| !expired);
            #[cfg(not(target_os = "macos"))]
            {
                let detail = format!("{group_name} · {window} · {} [{}]", bucket.name, bucket.id);
                tooltip_lines.push(if bucket.disabled {
                    localized_format!(language, "{detail}：未启用", "{detail}: disabled")
                } else if expired {
                    localized_format!(language, "{detail}：等待实际重置", "{detail}: awaiting reset")
                } else if let Some(percent) = remaining_percent {
                    let remaining = percent.floor() as u64;
                    let reset = reset_time(language, bucket.resets_at);
                    localized_format!(language, "{detail}：剩余 {remaining}%{reset}", "{detail}: {remaining}% remaining{reset}")
                } else {
                    localized_format!(language, "{detail}：剩余未知", "{detail}: remaining quota unknown")
                });
            }
            if bucket.disabled {
                items.push(TrayMenuItemSpec::ActionNote(localized_format!(language, "{display_name} · {window} · 未启用", "{display_name} · {window} · Disabled")));
                continue;
            }
            let label = match remaining_percent {
                Some(percent) => localized_format!(language, "{display_name} · {window} · 剩余 {}%", "{display_name} · {window} · {}% remaining", percent.floor() as u64),
                None if expired => localized_format!(language, "{display_name} · {window} · 剩余 —", "{display_name} · {window} · — remaining"),
                None => localized_format!(language, "{display_name} · {window} · 剩余未知", "{display_name} · {window} · Remaining quota unknown"),
            };
            items.push(TrayMenuItemSpec::Quota {
                label,
                remaining_percent,
                resets_at: bucket.resets_at,
            });
        }
    }

    if let Some(message) = crate::i18n::quota_error_text(quota.error.as_ref(), retry, language) {
        let message = if !quota.groups.is_empty() && quota.last_success.is_none() {
            localized_format!(language, "上次额度数据已过期：{message}", "Quota data is stale: {message}")
        } else {
            message
        };
        items.push(TrayMenuItemSpec::Info(format!("⚠️ {message}")));
        tooltip_lines.push(message);
    }

    let source = snapshot.settings.antigravity_source;
    if let Some(note) = quota_timestamp(language, quota.last_success, stale, source == AntigravitySource::Ide) {
        tooltip_lines.push(note.clone());
        items.push(TrayMenuItemSpec::Info(note));
    }

    let source_label = match source {
        AntigravitySource::Cli => "CLI",
        AntigravitySource::Ide => "IDE",
        AntigravitySource::Desktop => language.text("桌面 App", "Desktop"),
    };
    TrayContent {
        service: ANTIGRAVITY_TRAY,
        retry,
        title: format!("Antigravity · {source_label}"),
        #[cfg(target_os = "macos")]
        row: TrayRow { service: ANTIGRAVITY_TRAY, values, stale },
        tooltip: tooltip_lines.join("\n"),
        items,
    }
}

fn update_menu_item(language: Language, update: &UpdateState) -> (String, bool) {
    match (update.status.as_str(), update.version.as_deref()) {
        ("checking", _) => (language.text("正在检查更新…", "Checking for Updates…").into(), false),
        ("downloading", _) => (language.text("正在下载更新…", "Downloading Update…").into(), false),
        ("installing", _) => (language.text("正在安装更新…", "Installing Update…").into(), false),
        ("available" | "installError", Some(version)) => {
            let version = version.trim_start_matches('v');
            (localized_format!(language, "更新至 v{version}…", "Update to v{version}…"), true)
        }
        _ => (language.text("检查更新…", "Check for Updates…").into(), true),
    }
}

fn apply_tray_content(app: &AppHandle, id: &'static str, sections: Vec<TrayContent>, snapshot: &AppSnapshot) {
    let language = snapshot.language();
    let Some(tray) = app.tray_by_id(id) else { return };
    let visible = !sections.is_empty() || (cfg!(target_os = "macos") && !snapshot.settings.tray_today_metrics.is_empty());
    let _ = tray.set_visible(visible);
    if !visible {
        app.state::<TrayCountdowns>().items.lock().unwrap().remove(id);
        return;
    }

    let mut countdowns = Vec::new();
    let menu = (|| -> tauri::Result<tauri::menu::Menu<tauri::Wry>> {
        use tauri::menu::{IconMenuItem, Menu, MenuItem, PredefinedMenuItem};
        let menu = Menu::new(app)?;
        for content in &sections {
            let open_id = format!("open:quota:{}", content.service);
            menu.append(&MenuItem::new(app, &content.title, false, None::<&str>)?)?;
            for spec in &content.items {
                match spec {
                    TrayMenuItemSpec::Quota { label, remaining_percent, resets_at } => {
                        let time = crate::state::now();
                        let icon = resets_at.is_none_or(|at| at > time).then(|| create_progress_capsule_icon(*remaining_percent));
                        let text = deadline_text(language, label, *resets_at, false, time);
                        let item = IconMenuItem::with_id(app, &open_id, &text, true, icon, None::<&str>)?;
                        menu.append(&item)?;
                        countdowns.push(TrayCountdown { language, item, label: label.clone(), timestamp: *resets_at, expires: false, text });
                    }
                    TrayMenuItemSpec::ActionNote(text) => {
                        let item = MenuItem::with_id(app, &open_id, text, true, None::<&str>)?;
                        menu.append(&item)?;
                    }
                    TrayMenuItemSpec::Deadline { label, timestamp, expires } => {
                        let text = deadline_text(language, label, *timestamp, *expires, crate::state::now());
                        let item = IconMenuItem::with_id(app, &open_id, &text, true, None, None::<&str>)?;
                        menu.append(&item)?;
                        countdowns.push(TrayCountdown { language, item, label: label.clone(), timestamp: *timestamp, expires: *expires, text });
                    }
                    TrayMenuItemSpec::Info(text) => {
                        let item = MenuItem::new(app, text, false, None::<&str>)?;
                        menu.append(&item)?;
                    }
                }
            }
            menu.append(&PredefinedMenuItem::separator(app)?)?;
        }
        if !sections.is_empty() {
            let target = if sections.len() == 1 { sections[0].service } else { "all" };
            let enabled = sections.iter().any(|section| !section.retry.is_some_and(|r| r.limited));
            menu.append(&MenuItem::with_id(app, format!("refresh:quota:{target}"), language.text("刷新额度", "Refresh Quota"), enabled, None::<&str>)?)?;
        }
        menu.append(&MenuItem::with_id(app, "open", language.text("打开面板", "Open Dashboard"), true, Some("CmdOrCtrl+0"))?)?;
        menu.append(&MenuItem::with_id(app, "settings", language.text("设置…", "Settings…"), true, Some("CmdOrCtrl+,"))?)?;
        let (label, enabled) = update_menu_item(language, &snapshot.update);
        menu.append(&MenuItem::with_id(app, "check-updates", label, enabled, None::<&str>)?)?;
        menu.append(&PredefinedMenuItem::separator(app)?)?;
        menu.append(&MenuItem::with_id(app, "quit", language.text("退出 Codex Quota", "Quit Codex Quota"), true, None::<&str>)?)?;
        Ok(menu)
    })();

    if let Ok(menu) = menu {
        #[cfg(target_os = "macos")]
        if objc2::available!(macos = 27.0) {
            let menu = menu.clone();
            let _ = app.run_on_main_thread(move || macos_tray::show_progress_icons(&menu));
        }
        if tray.set_menu(Some(menu)).is_ok() {
            app.state::<TrayCountdowns>().items.lock().unwrap().insert(id, countdowns);
        }
    }
    let tooltip = sections.iter().map(|section| format!("{}\n{}", section.title, section.tooltip))
        .collect::<Vec<_>>().join("\n\n");
    #[cfg(target_os = "macos")]
    macos_tray::render(&tray, sections.into_iter().map(|section| section.row).collect(), tooltip, snapshot);
    #[cfg(not(target_os = "macos"))]
    let _ = tray.set_tooltip(Some(format!("Codex Quota · {tooltip}")));
}

pub fn set_application_menu(app: &AppHandle, language: Language) -> tauri::Result<()> {
    use tauri::menu::{Menu, MenuItem, PredefinedMenuItem, Submenu};
    if controller(app).preview {
        if let Some(window) = app.get_webview_window("main") {
            window.set_title(language.text("Codex Quota · 离线验收", "Codex Quota · Offline preview"))?;
        }
    }
    let open = MenuItem::with_id(app, "open", language.text("打开面板", "Open Dashboard"), true, Some("CmdOrCtrl+0"))?;
    let settings = MenuItem::with_id(app, "settings", language.text("设置…", "Settings…"), true, Some("CmdOrCtrl+,"))?;
    let refresh = MenuItem::with_id(app, "refresh", language.text("刷新用量", "Refresh Usage"), true, Some("CmdOrCtrl+R"))?;
    let main = Submenu::with_items(
        app,
        "Codex Quota",
        true,
        &[&settings, &PredefinedMenuItem::separator(app)?],
    )?;
    #[cfg(target_os = "macos")]
    main.append_items(&[
        &PredefinedMenuItem::hide(app, Some(language.text("隐藏 Codex Quota", "Hide Codex Quota")))?,
        &PredefinedMenuItem::hide_others(app, Some(language.text("隐藏其他", "Hide Others")))?,
        &PredefinedMenuItem::show_all(app, Some(language.text("显示全部", "Show All")))?,
        &PredefinedMenuItem::separator(app)?,
    ])?;
    let quit_label = language.text("退出 Codex Quota", "Quit Codex Quota");
    if cfg!(target_os = "macos") && controller(app).store.lock().unwrap().snapshot.settings.cmd_q_closes_window {
        main.append_items(&[
            &MenuItem::with_id(app, "close-main", language.text("关闭主窗口", "Close Main Window"), true, Some("Cmd+Q"))?,
            &MenuItem::with_id(app, "quit", quit_label, true, None::<&str>)?,
        ])?;
    } else {
        main.append(&PredefinedMenuItem::quit(app, Some(quit_label))?)?;
    }
    let edit = Submenu::with_items(
        app,
        language.text("编辑", "Edit"),
        true,
        &[
            &PredefinedMenuItem::undo(app, Some(language.text("撤销", "Undo")))?,
            &PredefinedMenuItem::redo(app, Some(language.text("重做", "Redo")))?,
            &PredefinedMenuItem::separator(app)?,
            &PredefinedMenuItem::cut(app, Some(language.text("剪切", "Cut")))?,
            &PredefinedMenuItem::copy(app, Some(language.text("拷贝", "Copy")))?,
            &PredefinedMenuItem::paste(app, Some(language.text("粘贴", "Paste")))?,
            &PredefinedMenuItem::select_all(app, Some(language.text("全选", "Select All")))?,
        ],
    )?;
    #[cfg(target_os = "macos")]
    let close = MenuItem::with_id(app, "close", language.text("关闭窗口", "Close Window"), true, Some("Cmd+W"))?;
    #[cfg(not(target_os = "macos"))]
    let close = PredefinedMenuItem::close_window(app, Some(language.text("关闭窗口", "Close Window")))?;
    let window = Submenu::with_items(
        app,
        language.text("窗口", "Window"),
        true,
        &[
            &open,
            &refresh,
            &PredefinedMenuItem::minimize(app, Some(language.text("最小化", "Minimize")))?,
            &PredefinedMenuItem::maximize(app, Some(language.text("缩放", "Zoom")))?,
            &close,
        ],
    )?;
    #[cfg(target_os = "macos")]
    window.append_items(&[
        &PredefinedMenuItem::separator(app)?,
        &PredefinedMenuItem::bring_all_to_front(app, Some(language.text("前置全部窗口", "Bring All to Front")))?,
    ])?;
    app.set_menu(Menu::with_items(app, &[&main, &edit, &window])?)?;
    #[cfg(windows)]
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.hide_menu();
    }
    Ok(())
}

pub const POPOVER_LABEL: &str = "popover";
const POPOVER_WIDTH: f64 = 508.0;
const POPOVER_HEIGHT: f64 = 518.0;
#[cfg(target_os = "macos")]
const POPOVER_SERVICE_KEY: &str = "menuBar.popoverService";

#[derive(Default)]
struct PopoverRuntime(Mutex<PopoverState>);

#[derive(Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PopoverService {
    Codex,
    Antigravity,
}

#[derive(Clone, Copy, serde::Serialize)]
pub struct PopoverState {
    pinned: bool,
    service: PopoverService,
    #[serde(skip)]
    last_auto_hidden: Option<std::time::Instant>,
    #[serde(skip)]
    ready: bool,
}

impl Default for PopoverState {
    fn default() -> Self {
        Self { pinned: false, service: PopoverService::Codex, last_auto_hidden: None, ready: false }
    }
}

pub fn get_popover_state(app: &AppHandle) -> PopoverState {
    *app.state::<PopoverRuntime>().0.lock().unwrap()
}

fn emit_popover_state(app: &AppHandle) {
    let _ = app.emit_to(POPOVER_LABEL, "popover-state", get_popover_state(app));
}

pub fn set_popover_service(app: &AppHandle, service: PopoverService) {
    app.state::<PopoverRuntime>().0.lock().unwrap().service = service;
    #[cfg(target_os = "macos")]
    {
        let state = controller(app);
        let mut store = state.store.lock().unwrap();
        store.saved.preferences.insert(POPOVER_SERVICE_KEY.into(), serde_json::json!(service));
        if store.persist().is_err() {
            drop(store);
            state.emit(app);
        }
    }
}

fn create_popover_window(app: &AppHandle) -> tauri::Result<tauri::WebviewWindow> {
    if let Some(window) = app.get_webview_window(POPOVER_LABEL) {
        return Ok(window);
    }
    use tauri::window::{Effect, EffectState, EffectsBuilder};
    #[cfg(windows)]
    use tauri::window::Color;
    let builder = tauri::WebviewWindowBuilder::new(
        app,
        POPOVER_LABEL,
        tauri::WebviewUrl::App("index.html?popover=1".into()),
    )
    .title("Codex Quota")
    .inner_size(POPOVER_WIDTH, POPOVER_HEIGHT)
    .resizable(false)
    .decorations(false)
    .transparent(true)
    .shadow(true)
    .skip_taskbar(true)
    .always_on_top(true)
    .visible(false);
    #[cfg(target_os = "macos")]
    let builder = builder
        .visible_on_all_workspaces(true)
        .effects(
            EffectsBuilder::new()
                .effects([Effect::LiquidGlassClear, Effect::HudWindow])
                .state(EffectState::Active)
                .radius(18.0)
                .build(),
        );
    #[cfg(windows)]
    let builder = builder.effects(
        EffectsBuilder::new()
            .effects([Effect::Acrylic])
            .color(Color(24, 25, 30, 195))
            .build(),
    );
    builder.build()
}

fn position_popover(app: &AppHandle, popover: &tauri::WebviewWindow, rect: tauri::Rect) {
    let monitors = app.available_monitors().unwrap_or_default();
    #[cfg(target_os = "macos")]
    {
        let monitor = monitors
            .iter()
            .find(|m| {
                let scale = m.scale_factor();
                let pos = rect.position.to_logical::<f64>(scale);
                let size = rect.size.to_logical::<f64>(scale);
                let cx = pos.x + size.width * 0.5;
                let cy = pos.y + size.height * 0.5;
                let mpos = m.position().to_logical::<f64>(scale);
                let msize = m.size().to_logical::<f64>(scale);
                cx >= mpos.x && cx <= mpos.x + msize.width && cy >= mpos.y && cy <= mpos.y + msize.height
            })
            .cloned()
            .or_else(|| app.primary_monitor().ok().flatten());
        if let Some(monitor) = monitor {
            let scale = monitor.scale_factor();
            let pos = rect.position.to_logical::<f64>(scale);
            let size = rect.size.to_logical::<f64>(scale);
            let work = monitor.work_area();
            let wpos = work.position.to_logical::<f64>(scale);
            let wsize = work.size.to_logical::<f64>(scale);
            let min_x = wpos.x + 8.0;
            let max_x = (wpos.x + wsize.width - POPOVER_WIDTH - 8.0).max(min_x);
            let x = (pos.x + size.width * 0.5 - POPOVER_WIDTH * 0.5).clamp(min_x, max_x);
            let y = (pos.y + size.height + 6.0).max(wpos.y + 4.0);
            let _ = popover.set_position(tauri::LogicalPosition::new(x, y));
        }
    }
    #[cfg(not(target_os = "macos"))]
    {
        let monitor = monitors
            .iter()
            .find(|m| {
                let scale = m.scale_factor();
                let pos = rect.position.to_physical::<f64>(scale);
                let size = rect.size.to_physical::<f64>(scale);
                let cx = pos.x + size.width * 0.5;
                let cy = pos.y + size.height * 0.5;
                let mpos = m.position();
                let msize = m.size();
                cx >= f64::from(mpos.x)
                    && cx <= f64::from(mpos.x) + f64::from(msize.width)
                    && cy >= f64::from(mpos.y)
                    && cy <= f64::from(mpos.y) + f64::from(msize.height)
            })
            .cloned()
            .or_else(|| app.primary_monitor().ok().flatten());
        if let Some(monitor) = monitor {
            let scale = monitor.scale_factor();
            let pos = rect.position.to_physical::<f64>(scale);
            let size = rect.size.to_physical::<f64>(scale);
            let work = monitor.work_area();
            let wx = f64::from(work.position.x);
            let wy = f64::from(work.position.y);
            let ww = f64::from(work.size.width);
            let wh = f64::from(work.size.height);
            let pop_w = POPOVER_WIDTH * scale;
            let pop_h = POPOVER_HEIGHT * scale;
            let margin = 8.0 * scale;
            let min_x = wx + margin;
            let max_x = (wx + ww - pop_w - margin).max(min_x);
            let x = (pos.x + size.width * 0.5 - pop_w * 0.5).clamp(min_x, max_x);
            let y = if pos.y > wy + wh * 0.5 {
                (pos.y - pop_h - margin).min(wy + wh - pop_h - margin).max(wy + margin)
            } else {
                (pos.y + size.height + margin).max(wy + margin)
            };
            let _ = popover.set_position(tauri::PhysicalPosition::new(x.round() as i32, y.round() as i32));
        }
    }
}

pub fn remove_popover(app: &AppHandle) {
    if let Some(popover) = app.get_webview_window(POPOVER_LABEL) {
        if popover.destroy().is_ok() {
            *app.state::<PopoverRuntime>().0.lock().unwrap() = PopoverState::default();
        }
    }
}

pub fn hide_popover(app: &AppHandle) {
    if let Some(popover) = app.get_webview_window(POPOVER_LABEL) {
        let _ = popover.hide();
        let _ = app.emit_to(POPOVER_LABEL, "window-visibility", false);
    }
    {
        let runtime = app.state::<PopoverRuntime>();
        let mut state = runtime.0.lock().unwrap();
        state.pinned = false;
        state.last_auto_hidden = None;
    }
    emit_popover_state(app);
}

pub fn hide_popover_if_unpinned(app: &AppHandle) {
    let pinned = app.state::<PopoverRuntime>().0.lock().unwrap().pinned;
    if !pinned {
        hide_popover(app);
    }
}

pub fn set_popover_pinned(app: &AppHandle, pinned: bool) {
    {
        let runtime = app.state::<PopoverRuntime>();
        let mut state = runtime.0.lock().unwrap();
        state.pinned = pinned;
        state.last_auto_hidden = None;
    }
    if let Some(popover) = app.get_webview_window(POPOVER_LABEL) {
        let _ = popover.set_always_on_top(true);
    }
    emit_popover_state(app);
}

pub fn handle_popover_blur(app: &AppHandle) {
    let should_hide = {
        let runtime = app.state::<PopoverRuntime>();
        let mut state = runtime.0.lock().unwrap();
        if state.pinned {
            false
        } else {
            state.last_auto_hidden = Some(std::time::Instant::now());
            true
        }
    };
    if should_hide {
        if let Some(popover) = app.get_webview_window(POPOVER_LABEL) {
            let _ = popover.hide();
            let _ = app.emit_to(POPOVER_LABEL, "window-visibility", false);
        }
    }
}

fn toggle_popover(app: &AppHandle, tray_id: &str, rect: tauri::Rect) {
    let service = match tray_id {
        #[cfg(target_os = "macos")]
        MACOS_TRAY => {
            let state = controller(app);
            let store = state.store.lock().unwrap();
            match visible_services(&store.snapshot) {
                (true, true) => store.saved.preferences.get(POPOVER_SERVICE_KEY)
                    .and_then(|value| serde::Deserialize::deserialize(value).ok())
                    .unwrap_or(PopoverService::Codex),
                (true, false) => PopoverService::Codex,
                (false, true) => PopoverService::Antigravity,
                (false, false) => {
                    drop(store);
                    open_window(app);
                    let _ = app.emit_to("main", "navigate", "overview");
                    return;
                }
            }
        }
        ANTIGRAVITY_TRAY => PopoverService::Antigravity,
        _ => PopoverService::Codex,
    };
    let Ok(popover) = create_popover_window(app) else {
        return;
    };
    let visible = popover.is_visible().unwrap_or(false);
    let should_hide = {
        let runtime = app.state::<PopoverRuntime>();
        let mut state = runtime.0.lock().unwrap();
        let same_entry = cfg!(target_os = "macos") || state.service == service;
        // 点击菜单栏时，失焦事件可能先于鼠标抬起收起面板。
        let just_hid = state.last_auto_hidden.take()
            .is_some_and(|at| at.elapsed() < Duration::from_millis(300));
        let hide = same_entry && (visible || just_hid);
        if !hide {
            state.service = service;
        }
        hide
    };
    if should_hide {
        hide_popover(app);
        return;
    }
    position_popover(app, &popover, rect);
    if get_popover_state(app).ready {
        emit_popover_state(app);
        let _ = app.emit_to(POPOVER_LABEL, "window-visibility", true);
        let _ = popover.show();
        let _ = popover.set_focus();
    }
}

// 首次打开先等 Vue 读取服务和额度，避免显示空白的透明窗口。
pub fn popover_ready(app: &AppHandle) {
    app.state::<PopoverRuntime>().0.lock().unwrap().ready = true;
    if let Some(popover) = app.get_webview_window(POPOVER_LABEL) {
        let _ = popover.show();
        let _ = popover.set_focus();
    }
}

pub fn setup(app: &AppHandle) -> tauri::Result<()> {
    use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
    use tauri::tray::{MouseButton, MouseButtonState, TrayIconEvent};
    let language = controller(app).store.lock().unwrap().snapshot.language();
    app.manage(TrayCountdowns::default());
    app.manage(PopoverRuntime::default());
    let open = MenuItem::with_id(app, "open", language.text("打开面板", "Open Dashboard"), true, Some("CmdOrCtrl+0"))?;
    let quit = MenuItem::with_id(app, "quit", language.text("退出 Codex Quota", "Quit Codex Quota"), true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&open, &PredefinedMenuItem::separator(app)?, &quit])?;
    for (id, bytes) in TRAY_ICONS {
        tauri::tray::TrayIconBuilder::with_id(id)
            .icon(tray_icon(bytes, false)?)
            .icon_as_template(cfg!(target_os = "macos"))
            .menu(&menu)
            .show_menu_on_left_click(false)
            .on_tray_icon_event(|tray, event| match event {
                TrayIconEvent::Click {
                    button: MouseButton::Left, button_state: MouseButtonState::Up, id, rect, ..
                } => {
                    let app = tray.app_handle().clone();
                    let _ = tray.app_handle().run_on_main_thread(move || {
                        toggle_popover(&app, id.as_ref(), rect);
                    });
                }
                // macOS 在右键按下时就打开原生菜单，面板不一定会失焦。
                TrayIconEvent::Click {
                    button: MouseButton::Right, button_state: MouseButtonState::Down, ..
                } => hide_popover_if_unpinned(tray.app_handle()),
                _ => {}
            })
            .build(app)?;
    }
    #[cfg(windows)]
    taskbar_theme::sync(app);
    set_application_menu(app, language)?;
    app.on_menu_event(|app, event| match event.id.as_ref() {
        #[cfg(target_os = "macos")]
        "close" => {
            let _ = app.emit_to("main", "close-active-view", ());
        }
        #[cfg(target_os = "macos")]
        "close-main" => {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.close();
            }
        }
        "settings" => {
            open_window(app);
            let _ = app.emit("navigate", "settings");
        }
        "refresh" => {
            let _ = app.emit("refresh-usage", ());
        }
        "open" => open_window(app),
        "check-updates" => {
            open_window(app);
            let _ = app.emit_to("main", "check-updates", ());
        }
        "quit" => app.exit(0),
        id => match id.rsplit_once(':') {
            Some(("open:quota", service)) => {
                open_window(app);
                let _ = app.emit_to("main", "open-quota", service);
            }
            Some(("refresh:quota", target)) => {
                if matches!(target, CODEX_TRAY | "all") {
                    let app = app.clone();
                    tauri::async_runtime::spawn(async move { monitor::refresh_quota(&app, true).await });
                }
                if matches!(target, ANTIGRAVITY_TRAY | "all") {
                    let app = app.clone();
                    tauri::async_runtime::spawn(async move { monitor::refresh_antigravity(&app, true).await });
                }
            }
            _ => {}
        }
    });
    power::install(app);
    let countdown_app = app.clone();
    tauri::async_runtime::spawn(async move {
        let state = controller(&countdown_app);
        let mut interval = tokio::time::interval(Duration::from_secs(1));
        interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        loop {
            interval.tick().await;
            if state.paused.load(std::sync::atomic::Ordering::Relaxed) {
                continue;
            }
            let app = countdown_app.clone();
            let _ = countdown_app.run_on_main_thread(move || {
                let time = crate::state::now();
                let timers = app.state::<TrayCountdowns>();
                if timers.next_change.lock().unwrap().is_some_and(|at| at <= time) {
                    let snapshot = controller(&app).store.lock().unwrap().snapshot.clone();
                    update_tray(&app, &snapshot);
                    return;
                }
                for countdown in timers.items.lock().unwrap().values_mut().flatten() {
                    let text = deadline_text(countdown.language, &countdown.label, countdown.timestamp, countdown.expires, time);
                    if text != countdown.text && countdown.item.set_text(&text).is_ok() {
                        countdown.text = text;
                    }
                }
            });
        }
    });
    #[cfg(target_os = "macos")]
    if let Some(window) = app.get_webview_window("main") {
        update_app_icon(app, window.theme()?);
    }
    Ok(())
}

#[cfg(target_os = "macos")]
pub fn update_app_icon(app: &AppHandle, theme: tauri::Theme) {
    use objc2::{AnyThread, MainThreadMarker};
    use objc2_app_kit::{NSApplication, NSImage};
    use objc2_foundation::NSData;

    let _ = app.run_on_main_thread(move || {
        let mtm = MainThreadMarker::new().expect("Dock icon updates run on the main thread");
        let bytes: &[u8] = if theme == tauri::Theme::Dark {
            include_bytes!("../icons/dock-dark.png")
        } else {
            include_bytes!("../icons/icon.icns")
        };
        let data = NSData::with_bytes(bytes);
        if let Some(image) = NSImage::initWithData(NSImage::alloc(), &data) {
            // AppKit requires a non-null image; both variants are bundled assets.
            unsafe { NSApplication::sharedApplication(mtm).setApplicationIconImage(Some(&image)) };
        }
    });
}

pub fn open_external(app: &AppHandle, value: &str) -> Result<(), String> {
    let url = url::Url::parse(value).map_err(|_| "链接格式无效")?;
    let allowed = url.scheme() == "https"
        && (url.host_str() == Some("github.com") && url.path().starts_with("/sunpm/codex-quota/")
            || url.host_str() == Some("x.com")
                && url
                    .path()
                    .strip_prefix("/thsottiaux/status/").or_else(|| url.path().strip_prefix("/_mohansolo/status/"))
                    .is_some_and(|v| !v.is_empty() && v.bytes().all(|c| c.is_ascii_digit()))
            || url.host_str() == Some("aihot.news")
                && ["/codex-reset", "/antigravity-reset", "/terms"].contains(&url.path())
            || [("developers.openai.com", "/api/docs/pricing"), ("ai.google.dev", "/gemini-api/docs/pricing")]
                .iter().any(|(host, path)| url.host_str() == Some(host) && url.path() == *path));
    if !allowed {
        return Err("此链接不属于应用的数据来源。".into());
    }
    app.opener()
        .open_url(value, None::<&str>)
        .map_err(|_| "无法打开链接，请检查默认浏览器。".into())
}

pub fn open_notification_settings(app: &AppHandle) -> Result<(), String> {
    let target = if cfg!(target_os = "macos") {
        "x-apple.systempreferences:com.apple.Notifications-Settings.extension"
    } else {
        "ms-settings:notifications"
    };
    app.opener()
        .open_url(target, None::<&str>)
        .map_err(|_| "无法打开系统通知设置。".into())
}

#[cfg(target_os = "macos")]
pub fn autostart_enabled(_app: &AppHandle) -> bool {
    use objc2_service_management::{SMAppService, SMAppServiceStatus};
    unsafe { SMAppService::mainAppService().status() == SMAppServiceStatus::Enabled }
}
#[cfg(not(target_os = "macos"))]
pub fn autostart_enabled(app: &AppHandle) -> bool {
    use tauri_plugin_autostart::ManagerExt;
    app.autolaunch().is_enabled().unwrap_or(false)
}

#[cfg(target_os = "macos")]
pub fn set_autostart(_app: &AppHandle, enabled: bool) -> Result<(), String> {
    use objc2_service_management::{SMAppService, SMAppServiceStatus};
    unsafe {
        let service = SMAppService::mainAppService();
        if enabled {
            service.registerAndReturnError()
        } else {
            service.unregisterAndReturnError()
        }
        .map_err(|_| "设置登录启动失败，请将应用移入“应用程序”后重试。")?;
        if service.status() == SMAppServiceStatus::RequiresApproval {
            return Err("请在系统设置 → 通用 → 登录项中允许此应用。".into());
        }
    }
    Ok(())
}
#[cfg(not(target_os = "macos"))]
pub fn set_autostart(app: &AppHandle, enabled: bool) -> Result<(), String> {
    use tauri_plugin_autostart::ManagerExt;
    if enabled {
        app.autolaunch().enable()
    } else {
        app.autolaunch().disable()
    }
    .map_err(|_| "设置登录启动失败，请检查系统权限。".into())
}

#[derive(serde::Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum NotificationPermission {
    Granted,
    Denied,
    Prompt,
    System,
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub enum NotificationAlertStyle {
    Persistent,
    Banner,
    Disabled,
    Unknown,
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NotificationStatus {
    pub permission: NotificationPermission,
    pub alert_style: NotificationAlertStyle,
}

#[cfg(target_os = "macos")]
pub async fn notification_permission(request: bool) -> Result<NotificationStatus, String> {
    use block2::RcBlock;
    use objc2::runtime::Bool;
    use objc2_foundation::NSError;
    use objc2_user_notifications::{
        UNAlertStyle, UNAuthorizationOptions, UNAuthorizationStatus, UNNotificationSetting,
        UNNotificationSettings, UNUserNotificationCenter,
    };
    use std::sync::Mutex;
    if !crate::notifications::is_bundled() {
        return Ok(NotificationStatus {
            permission: NotificationPermission::System,
            alert_style: NotificationAlertStyle::Unknown,
        });
    }
    if request {
        let (sender, receiver) = tokio::sync::oneshot::channel();
        {
            let sender = Mutex::new(Some(sender));
            let block = RcBlock::new(move |_granted: Bool, error: *mut NSError| {
                if let Some(sender) = sender.lock().unwrap().take() {
                    let _ = sender.send(if error.is_null() {
                        Ok(())
                    } else {
                        Err("无法申请通知权限。".to_string())
                    });
                }
            });
            UNUserNotificationCenter::currentNotificationCenter()
                .requestAuthorizationWithOptions_completionHandler(
                    UNAuthorizationOptions::Alert | UNAuthorizationOptions::Sound,
                    &block,
                );
        }
        receiver
            .await
            .map_err(|_| "无法申请通知权限。".to_string())??;
    }
    let (sender, receiver) = tokio::sync::oneshot::channel();
    {
        let sender = Mutex::new(Some(sender));
        let block = RcBlock::new(move |settings: std::ptr::NonNull<UNNotificationSettings>| {
            let settings = unsafe { settings.as_ref() };
            let status = settings.authorizationStatus();
            let status = if status == UNAuthorizationStatus::Authorized
                || status == UNAuthorizationStatus::Provisional
            {
                NotificationPermission::Granted
            } else if status == UNAuthorizationStatus::Denied {
                NotificationPermission::Denied
            } else {
                NotificationPermission::Prompt
            };
            if let Some(sender) = sender.lock().unwrap().take() {
                let alert_style = if status != NotificationPermission::Granted {
                    NotificationAlertStyle::Unknown
                } else if settings.alertSetting() == UNNotificationSetting::Disabled {
                    NotificationAlertStyle::Disabled
                } else if settings.alertSetting() != UNNotificationSetting::Enabled {
                    NotificationAlertStyle::Unknown
                } else if settings.alertStyle() == UNAlertStyle::Alert {
                    NotificationAlertStyle::Persistent
                } else if settings.alertStyle() == UNAlertStyle::Banner {
                    NotificationAlertStyle::Banner
                } else if settings.alertStyle() == UNAlertStyle::None {
                    NotificationAlertStyle::Disabled
                } else {
                    NotificationAlertStyle::Unknown
                };
                let _ = sender.send(NotificationStatus {
                    alert_style,
                    permission: status,
                });
            }
        });
        UNUserNotificationCenter::currentNotificationCenter()
            .getNotificationSettingsWithCompletionHandler(&block);
    }
    receiver.await.map_err(|_| "无法读取通知权限。".to_string())
}
#[cfg(not(target_os = "macos"))]
pub async fn notification_permission(_request: bool) -> Result<NotificationStatus, String> {
    Ok(NotificationStatus {
        permission: NotificationPermission::System,
        alert_style: NotificationAlertStyle::Unknown,
    })
}

#[cfg(target_os = "macos")]
pub mod power {
    use super::*;
    use objc2::{rc::Retained, runtime::ProtocolObject};
    use objc2_foundation::NSObjectProtocol;
    use std::cell::RefCell;
    thread_local! {static OBSERVERS:RefCell<Vec<Retained<ProtocolObject<dyn NSObjectProtocol>>>>=const{RefCell::new(Vec::new())};}
    pub fn install(app: &AppHandle) {
        use objc2_app_kit::{
            NSWorkspace, NSWorkspaceDidWakeNotification, NSWorkspaceWillSleepNotification,
        };
        let center = NSWorkspace::sharedWorkspace().notificationCenter();
        for (name, paused) in unsafe {
            [
                (NSWorkspaceWillSleepNotification, true),
                (NSWorkspaceDidWakeNotification, false),
            ]
        } {
            let app = app.clone();
            let block = block2::RcBlock::new(
                move |_notification: std::ptr::NonNull<objc2_foundation::NSNotification>| {
                    controller(&app).set_paused(&app, paused);
                },
            );
            let observer = unsafe {
                center.addObserverForName_object_queue_usingBlock(Some(name), None, None, &block)
            };
            OBSERVERS.with(|observers| observers.borrow_mut().push(observer));
        }
    }
    pub fn cleanup() {
        let center = objc2_app_kit::NSWorkspace::sharedWorkspace().notificationCenter();
        OBSERVERS.with(|observers| {
            for observer in observers.borrow_mut().drain(..) {
                let object: &ProtocolObject<dyn NSObjectProtocol> = &observer;
                unsafe { center.removeObserver(object.as_ref()) };
            }
        });
    }
}

#[cfg(windows)]
pub mod power {
    use super::*;
    use std::{cell::RefCell, ffi::c_void};
    use windows_sys::Win32::{System::Power::*, UI::WindowsAndMessaging::DEVICE_NOTIFY_CALLBACK};
    thread_local! {static REGISTRATION:RefCell<Option<(HPOWERNOTIFY,*mut AppHandle)>>=const{RefCell::new(None)};}
    unsafe extern "system" fn changed(
        context: *const c_void,
        kind: u32,
        _setting: *const c_void,
    ) -> u32 {
        let app = unsafe { &*context.cast::<AppHandle>() };
        if kind == 4 {
            controller(app).set_paused(app, true);
        } else if kind == 18 || kind == 7 {
            controller(app).set_paused(app, false);
        }
        0
    }
    pub fn install(app: &AppHandle) {
        let context = Box::into_raw(Box::new(app.clone()));
        let params = DEVICE_NOTIFY_SUBSCRIBE_PARAMETERS {
            Callback: Some(changed),
            Context: context.cast(),
        };
        let mut handle = std::ptr::null_mut();
        let result = unsafe {
            PowerRegisterSuspendResumeNotification(
                DEVICE_NOTIFY_CALLBACK,
                (&params as *const DEVICE_NOTIFY_SUBSCRIBE_PARAMETERS)
                    .cast_mut()
                    .cast(),
                &mut handle,
            )
        };
        if result == 0 {
            // windows-sys returns a pointer here, but unregister accepts HPOWERNOTIFY.
            REGISTRATION.with(|r| *r.borrow_mut() = Some((handle as HPOWERNOTIFY, context)));
        } else {
            unsafe { drop(Box::from_raw(context)) };
            controller(app).store.lock().unwrap().snapshot.error =
                Some("无法监听系统睡眠状态。".into());
        }
    }
    pub fn cleanup() {
        REGISTRATION.with(|r| {
            if let Some((handle, context)) = r.borrow_mut().take() {
                unsafe {
                    PowerUnregisterSuspendResumeNotification(handle);
                    drop(Box::from_raw(context));
                }
            }
        });
    }
}

#[cfg(not(any(target_os = "macos", windows)))]
pub mod power {
    use super::*;
    pub fn install(_app: &AppHandle) {}
    pub fn cleanup() {}
}

pub async fn send_notification(
    app: &AppHandle,
    title: &str,
    body: &str,
    source_url: Option<&str>,
) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        let _ = app;
        crate::notifications::send(title, body, source_url).await
    }
    #[cfg(not(target_os = "macos"))]
    {
        use tauri_plugin_notification::NotificationExt;
        let mut notification = app.notification().builder().title(title).body(body);
        if let Some(url) = source_url {
            notification = notification.extra("sourceUrl", url);
        }
        notification
            .show()
            .map_err(|_| "通知发送失败，请检查系统通知设置。".into())
    }
}
