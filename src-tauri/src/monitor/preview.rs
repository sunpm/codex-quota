use crate::state::{now, AntigravitySnapshot, AntigravitySource, QuotaSnapshot, Store};
use quota_core::{
    AntigravityBucket, AntigravityGroup, QuotaWindow, RateLimitResetCredit, RateLimitResetCredits,
};

pub(super) fn populate(store: &mut Store) {
    let time = now();
    #[cfg(target_os = "macos")]
    {
        store.snapshot.usage.tray_today = Some(crate::usage_summary::TrayToday {
            start: 0,
            revision: 0,
            tokens: 1_280_000,
            cost: Some(quota_core::Decimal::new(635, 2)),
        });
    }
    store.snapshot.quota = QuotaSnapshot {
        plan_type: Some("pro".into()),
        windows: [
            ("primary", 300, 15.0, 8100.0),
            ("secondary", 10080, 38.0, 288000.0),
        ]
        .into_iter()
        .map(|(slot, minutes, used_percent, delay)| QuotaWindow {
            id: format!("codex:{slot}:{minutes}"),
            bucket: "codex".into(),
            name: "Codex".into(),
            used_percent,
            duration_minutes: Some(minutes),
            resets_at: Some(time + delay),
            label: None,
        })
        .collect(),
        reset_credits: Some(RateLimitResetCredits {
            available_count: 3,
            credits: Some(
                [2400.0, 64800.0, 360000.0]
                    .map(|delay| RateLimitResetCredit {
                        id: format!("preview-{delay}"),
                        reset_type: "codexRateLimits".into(),
                        status: "available".into(),
                        expires_at: Some(time + delay),
                    })
                    .into(),
            ),
        }),
        last_success: Some(time),
        ..Default::default()
    };

    if std::env::var("CODEX_QUOTA_PREVIEW").as_deref() == Ok("reset") {
        store.snapshot.quota.windows[0].resets_at = Some(time + 30.0);
        store.snapshot.quota.error = Some("服务请求过于频繁。".into());
        store.snapshot.quota.retry = Some(crate::state::QuotaRetry { at: time + 60.0, limited: true });
    }

    let bucket =
        |name: &str, window: Option<&str>, percent, delay: Option<f64>| AntigravityBucket {
            id: format!("{name}-{}", window.unwrap_or("model")),
            name: name.into(),
            window: window.map(str::to_owned),
            remaining_percent: Some(percent),
            resets_at: delay.map(|delay| time + delay),
            disabled: false,
        };
    let group = |name: &str, buckets| AntigravityGroup {
        name: name.into(),
        buckets,
    };
    use AntigravitySource::{Cli, Desktop, Ide};
    for source in [Cli, Ide, Desktop] {
        let groups = match source {
            Cli => vec![
                group(
                    "Gemini",
                    vec![
                        bucket("Gemini", Some("5h"), 96.0, Some(4800.0)),
                        bucket("Gemini", Some("weekly"), 82.0, Some(250000.0)),
                    ],
                ),
                group(
                    "Claude / GPT",
                    vec![
                        bucket("Claude / GPT", Some("5h"), 75.0, Some(9000.0)),
                        bucket("Claude / GPT", Some("weekly"), 91.0, Some(500000.0)),
                    ],
                ),
                group(
                    "Argon",
                    vec![bucket("Argon", Some("weekly"), 68.0, Some(345600.0))],
                ),
            ],
            Ide => vec![group(
                "IDE 本地快照",
                vec![
                    bucket("Gemini", None, 99.0, Some(3600.0)),
                    bucket("Argon", None, 78.0, Some(5400.0)),
                ],
            )],
            Desktop => vec![group(
                "Gemini",
                vec![bucket("Gemini", Some("weekly"), 100.0, None)],
            )],
        };
        let snapshot = AntigravitySnapshot {
            groups,
            last_success: (source != Ide).then_some(time),
            ..Default::default()
        };
        if source == store.snapshot.settings.antigravity_source {
            store.snapshot.antigravity = snapshot;
        } else {
            store.antigravity_readings.insert(source, snapshot);
        }
    }
}
