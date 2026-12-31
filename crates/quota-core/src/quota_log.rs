use crate::{
    fingerprint, parse_timestamp,
    quota::Cycle,
    usage::{collect_files, log_reader},
    LimitWindow, QuotaHistory, QuotaWindow,
};
use serde::Deserialize;
use std::{collections::BTreeMap, fs, io::BufRead, path::Path, time::UNIX_EPOCH};

pub struct QuotaGap {
    account: String,
    before: f64,
    windows: BTreeMap<String, GapWindow>,
}

struct GapWindow {
    start: f64,
    previous_date: f64,
    previous_used: f64,
}

#[derive(Default)]
pub struct QuotaLogEvidence {
    pub(crate) readings: BTreeMap<String, (f64, f64)>,
}

impl QuotaHistory {
    // 仅查阅可能漏掉提前重置的区间。正常轮询和单纯时间漂移不重复扫描用量日志。
    pub fn gap(
        &self,
        account: &str,
        windows: &[QuotaWindow],
        now: f64,
        continuous: bool,
        maximum_gap: f64,
    ) -> Option<QuotaGap> {
        if self.account_fingerprint.as_deref() != Some(account) {
            return None;
        }
        let mut gaps = BTreeMap::new();
        for window in windows {
            let Some(series) = self.series.get(&window.id) else {
                continue;
            };
            if self.uninterrupted(series, now, continuous, maximum_gap) {
                continue;
            }
            if let Cycle::PossibleReset {
                start,
                previous_date,
                previous_used,
                ..
            } = series.cycle(window, now, maximum_gap)
            {
                gaps.insert(
                    window.id.clone(),
                    GapWindow {
                        start,
                        previous_date,
                        previous_used,
                    },
                );
            }
        }
        (!gaps.is_empty()).then(|| QuotaGap {
            account: account.into(),
            before: now,
            windows: gaps,
        })
    }
}

#[derive(Deserialize)]
#[serde(tag = "type")]
enum LogRow {
    #[serde(rename = "session_meta")]
    Session { payload: SessionOwner },
    #[serde(rename = "event_msg")]
    Event {
        timestamp: String,
        payload: LogEvent,
    },
}

#[derive(Deserialize)]
struct SessionOwner {
    #[serde(default)]
    account_scoped: bool,
    creator_account_id: Option<String>,
}

#[derive(Deserialize)]
struct LogEvent {
    #[serde(rename = "type")]
    kind: String,
    rate_limits: LogLimits,
}

#[derive(Deserialize)]
struct LogLimits {
    limit_id: String,
    primary: Option<LimitWindow>,
    secondary: Option<LimitWindow>,
}

impl QuotaGap {
    pub fn read(self, home: &Path) -> QuotaLogEvidence {
        let mut files = Vec::new();
        let mut failures = 0;
        for directory in ["sessions", "archived_sessions"] {
            collect_files(&home.join(directory), &mut files, &mut failures);
        }
        let since = self
            .windows
            .values()
            .map(|w| w.start)
            .fold(self.before, f64::min);
        let mut evidence = QuotaLogEvidence::default();
        for path in files {
            let Ok(meta) = fs::metadata(&path) else {
                continue;
            };
            if meta
                .modified()
                .ok()
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .is_some_and(|t| t.as_secs_f64() < since)
            {
                continue;
            }
            if let Ok(reader) = log_reader(&path, 0, meta.len()) {
                self.read_session(reader, &mut evidence);
            }
        }
        evidence
    }

    fn read_session(&self, mut reader: impl BufRead, evidence: &mut QuotaLogEvidence) {
        let mut line = String::new();
        let mut owned = false;
        loop {
            line.clear();
            if !matches!(reader.read_line(&mut line), Ok(n) if n > 0) {
                break;
            }
            if !line.contains("\"session_meta\"") && (!owned || !line.contains("\"token_count\"")) {
                continue;
            }
            let Ok(row) = serde_json::from_str::<LogRow>(&line) else {
                continue;
            };
            match row {
                LogRow::Session { payload } => {
                    owned = payload.account_scoped
                        && payload
                            .creator_account_id
                            .is_some_and(|id| !id.is_empty() && fingerprint(&id) == self.account);
                }
                LogRow::Event { timestamp, payload } if owned && payload.kind == "token_count" => {
                    if let Some(date) = parse_timestamp(&timestamp).filter(|t| *t < self.before) {
                        self.record(date, payload.rate_limits, evidence);
                    }
                }
                _ => {}
            }
        }
    }

    fn record(&self, date: f64, limits: LogLimits, evidence: &mut QuotaLogEvidence) {
        for (slot, value) in [("primary", limits.primary), ("secondary", limits.secondary)] {
            let Some(window) = value.and_then(|v| v.window(&limits.limit_id, slot, None)) else {
                continue;
            };
            let Some(gap) = self.windows.get(&window.id) else {
                continue;
            };
            // 两个来源推算的起点都应在上次采样之后、这条日志之前，截止时间可能有偏差。
            let Some(start) = window.starts_at() else {
                continue;
            };
            if date < gap.start
                || start <= gap.previous_date
                || start > date
                || window.used_percent >= gap.previous_used
            {
                continue;
            }
            // 只补一条能证明用量回落的最早读数，不用日志覆盖实时快照。
            let first = evidence
                .readings
                .entry(window.id)
                .or_insert((date, window.used_percent));
            if date < first.0 {
                *first = (date, window.used_percent);
            }
        }
    }
}
