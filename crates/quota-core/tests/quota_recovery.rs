use quota_core::{
    fingerprint, DeadlineReminderTracker, LowQuotaThresholds, LowQuotaTracker, QuotaEvidence,
    QuotaHistory, QuotaPoint, QuotaWindow, RateLimitResetCredit, RateLimitResetCredits,
    RecoveryTracker,
};

fn window(minutes: i64, used: f64, reset: f64) -> QuotaWindow {
    QuotaWindow {
        id: format!("codex:primary:{minutes}"),
        bucket: "codex".into(),
        name: "Codex".into(),
        used_percent: used,
        duration_minutes: Some(minutes),
        resets_at: Some(reset),
        label: None,
    }
}

fn observe(
    history: &mut QuotaHistory,
    account: &str,
    windows: &mut [QuotaWindow],
    now: f64,
    continuous: bool,
) -> bool {
    history.reconcile_and_observe(account, windows, now, continuous, 180.0, Default::default())
}

#[test]
fn weekly_reset_rejects_old_cycle_and_notifies_once() {
    // 2026-12-30 的周额度采样。满额时下次重置时间仍在后移。
    let old = 1_799_111_402.0;
    let new = 1_799_199_711.0;
    let samples = [
        (1_798_594_846.457, 39.0, old),
        (1_798_594_911.289, 0.0, new),
        (1_798_594_976.330, 39.0, old),
        (1_798_595_041.759, 39.0, old),
        (1_798_595_230.052, 40.0, old),
        (1_798_595_291.294, 0.0, 1_799_200_091.0),
        (1_798_595_354.558, 0.0, 1_799_200_094.0),
    ];
    let mut history = QuotaHistory::default();
    let mut recovery = RecoveryTracker::default();
    let mut continuous = false;
    let mut notifications = Vec::new();
    let mut remaining = Vec::new();
    for (now, used, reset) in samples {
        let mut windows = [window(10080, used, reset)];
        continuous = observe(&mut history, "a", &mut windows, now, continuous);
        for recovered in recovery.observe("a", &history.tracking_windows(&windows), now) {
            notifications.push((now, recovered.id));
        }
        remaining.push(windows[0].remaining());
        if now == samples[1].0 {
            let saved = serde_json::to_vec(&(&history, &recovery)).unwrap();
            (history, recovery) = serde_json::from_slice(&saved).unwrap();
            continuous = false;
        }
        if (samples[2].0..=samples[4].0).contains(&now) {
            assert_eq!(windows[0].resets_at, Some(new));
            assert_eq!(history.last_observation, Some(samples[1].0));
            assert!(!continuous);
        }
    }
    assert_eq!(remaining, [61.0, 100.0, 100.0, 100.0, 100.0, 100.0, 100.0]);
    assert_eq!(
        notifications,
        [(samples[1].0, "codex:primary:10080".into())]
    );
    let points = &history.series["codex:primary:10080"].points;
    assert_eq!(
        points.iter().map(|p| p.date).collect::<Vec<_>>(),
        [samples[0].0, samples[1].0, samples[5].0, samples[6].0]
    );
}

#[test]
fn late_old_response_does_not_move_the_weekly_reset_past_its_first_reading() {
    // 12 月 30 日 09:48:14 开始新周期，09:48:17 仍收到旧周期已用 40%。
    let old = 1_799_111_402.0;
    let new = 1_799_200_094.0;
    let mut history = QuotaHistory::default();
    let mut recovery = RecoveryTracker::default();
    let mut notifications = Vec::new();
    for (now, used, reset) in [
        (1_798_595_194.474, 39.0, old),
        (1_798_595_205.668, 40.0, old),
        (1_798_595_297.242, 40.0, old),
        (1_798_595_303.701, 0.0, new),
        (1_798_595_309.220, 0.0, new),
        (1_798_595_314.996, 0.0, new),
        (1_798_595_320.276, 0.0, new),
        (1_798_595_328.332, 0.0, new),
        (1_798_595_333.661, 0.0, new),
        (1_798_595_339.470, 0.0, new),
        (1_798_595_344.543, 0.0, new),
        (1_798_595_348.386, 0.0, new),
        (1_798_595_358.251, 0.0, new),
    ] {
        let mut live = [window(10080, used, reset)];
        assert!(observe(&mut history, "a", &mut live, now, true));
        let tracked = history.tracking_windows(&live);
        assert_eq!(tracked[0].resets_at, Some(reset));
        for _ in recovery.observe("a", &tracked, now) {
            notifications.push(now);
        }
    }
    let points = &history.series["codex:primary:10080"].points;
    let resets: Vec<_> = points
        .iter()
        .filter(|p| p.starts_new_cycle)
        .map(|p| p.date)
        .collect();
    assert_eq!(resets, [1_798_595_303.701]);
    assert_eq!(notifications, resets);

    // 再回放一条旧响应，不能覆盖已经识别的新周期。
    let mut stale = [window(10080, 40.0, old)];
    assert!(!observe(
        &mut history,
        "a",
        &mut stale,
        1_798_595_360.0,
        true
    ));
    assert_eq!(stale[0].resets_at, Some(new));
    assert_eq!(history.last_observation, Some(1_798_595_358.251));
}

#[test]
fn delayed_reading_inside_the_drift_interval_does_not_freeze_the_new_week() {
    // 只保留中断前的旧响应和 16:54 后的读数。09:48:17 落在两个推算起点之间。
    let mut history = QuotaHistory::default();
    for (now, used, reset) in [
        (1_798_595_205.668, 40.0, 1_799_111_402.0),
        (1_798_595_297.242, 40.0, 1_799_111_402.0),
        (1_798_620_887.179, 15.0, 1_799_200_099.0),
        (1_798_620_912.238, 15.0, 1_799_200_094.0),
        (1_798_686_484.951, 30.0, 1_799_200_094.0),
    ] {
        let mut live = [window(10080, used, reset)];
        assert!(observe(&mut history, "a", &mut live, now, true));
        assert_eq!(live[0].resets_at, Some(reset));
        assert_eq!(history.last_observation, Some(now));
    }
    let series = &history.series["codex:primary:10080"];
    assert_eq!(series.window.remaining(), 70.0);
    assert_eq!(
        series.points.iter().filter(|p| p.starts_new_cycle).count(),
        1
    );
}

#[test]
fn weekly_usage_resumes_from_saved_deadline_five_seconds_late() {
    // 12 月 30 日最后保存的 85%，以及次日 Codex 返回的 70%、69%。
    let mut history = QuotaHistory::default();
    let mut saved = [window(10080, 15.0, 1_799_200_099.0)];
    observe(&mut history, "a", &mut saved, 1_798_620_887.179, false);
    let mut history: QuotaHistory =
        serde_json::from_slice(&serde_json::to_vec(&history).unwrap()).unwrap();
    assert_eq!(history.series[&saved[0].id].window.remaining(), 85.0);

    let mut continuous = false;
    for (now, used, remaining) in [
        (1_798_686_484.951, 30.0, 70.0),
        (1_798_686_549.907, 31.0, 69.0),
    ] {
        let mut windows = [window(10080, used, 1_799_200_094.0)];
        continuous = observe(&mut history, "a", &mut windows, now, continuous);
        assert!(continuous);
        assert_eq!(windows[0].remaining(), remaining);
        assert_eq!(windows[0].resets_at, Some(1_799_200_094.0));
        assert_eq!(history.last_observation, Some(now));
        let series = &history.series[&windows[0].id];
        assert_eq!(series.window, windows[0]);
        let latest = series.points.last().unwrap();
        assert_eq!((latest.date, latest.used_percent), (now, used));
    }
}

#[test]
fn drift_across_the_first_usage_sample_does_not_freeze_updates() {
    // 首条用量在窗口开始后 2 秒出现。重置时间短暂后移 5 秒再恢复。
    let mut history = QuotaHistory::default();
    for (now, used, reset) in [
        (102.0, 1.0, 18_100.0),
        (162.0, 2.0, 18_105.0),
        (222.0, 3.0, 18_100.0),
        (282.0, 4.0, 18_100.0),
    ] {
        let mut windows = [window(300, used, reset)];
        assert!(observe(&mut history, "a", &mut windows, now, true));
        assert_eq!(windows[0].used_percent, used);
        assert_eq!(history.last_observation, Some(now));
    }
    let points = &history.series["codex:primary:300"].points;
    assert_eq!(
        points.first().unwrap().segment,
        points.last().unwrap().segment
    );
}

#[test]
fn previous_drift_recorded_as_a_new_cycle_does_not_block_valid_usage() {
    let mut history = QuotaHistory::default();
    let mut first = [window(300, 1.0, 18_100.0)];
    observe(&mut history, "a", &mut first, 102.0, false);

    // v0.44.1 在用量持续增长时把后移 5 秒的读数存成了第二段。
    let series = history.series.get_mut(&first[0].id).unwrap();
    series.window = window(300, 2.0, 18_105.0);
    series.points.push(QuotaPoint {
        date: 162.0,
        used_percent: 2.0,
        segment: 2,
        resets_at: Some(18_105.0),
        starts_new_cycle: false,
    });
    history.last_observation = Some(162.0);

    let mut next = [window(300, 3.0, 18_100.0)];
    assert!(observe(&mut history, "a", &mut next, 222.0, false));
    assert_eq!(next[0].used_percent, 3.0);
    assert_eq!(history.last_observation, Some(222.0));
}

#[test]
fn old_window_stays_rejected_after_first_use() {
    let mut history = QuotaHistory::default();
    let mut full = [window(300, 0.0, 18_100.0)];
    let mut current = [window(300, 1.0, 18_180.0)];
    let old = window(300, 40.0, 14_000.0);
    observe(&mut history, "a", &mut full, 100.0, false);
    assert!(!observe(&mut history, "a", &mut [old.clone()], 160.0, true));
    assert!(observe(&mut history, "a", &mut current, 220.0, false));
    assert_eq!(current[0].resets_at, Some(18_180.0));
    let mut stale = [old];
    assert!(!observe(&mut history, "a", &mut stale, 280.0, true));
    assert_eq!(stale, current);
    assert_eq!(history.last_observation, Some(220.0));
}

#[test]
fn first_use_fixing_a_rolling_deadline_does_not_rearm_recovery() {
    let mut history = QuotaHistory::default();
    let mut recovery = RecoveryTracker::default();
    let mut notifications = Vec::new();
    for (now, used, reset) in [
        (40.0, 50.0, 14_000.0),
        (100.0, 0.0, 18_100.0),
        (160.0, 1.0, 18_130.0),
        (220.0, 0.0, 18_130.0),
        (280.0, 2.0, 18_130.0),
        (340.0, 0.0, 18_340.0),
    ] {
        let mut windows = [window(300, used, reset)];
        assert!(observe(&mut history, "a", &mut windows, now, true));
        for _ in recovery.observe("a", &history.tracking_windows(&windows), now) {
            notifications.push(now);
        }
    }
    assert_eq!(notifications, [100.0, 340.0]);
}

#[test]
fn old_week_does_not_block_another_window_or_account() {
    let mut history = QuotaHistory::default();
    let mut initial = [window(300, 10.0, 500.0), window(10080, 0.0, 9000.0)];
    observe(&mut history, "a", &mut initial, 10.0, false);
    let mut mixed = [window(300, 12.0, 500.0), window(10080, 40.0, 5000.0)];
    assert!(observe(&mut history, "a", &mut mixed, 70.0, true));
    assert_eq!(mixed[0].used_percent, 12.0);
    assert_eq!(mixed[1], initial[1]);
    assert_eq!(history.series[&initial[1].id].points.len(), 1);

    let mut other = [window(10080, 40.0, 5000.0)];
    assert!(observe(&mut history, "b", &mut other, 130.0, true));
    assert_eq!(other[0].remaining(), 60.0);
}

#[test]
fn missing_reset_keeps_the_last_known_cycle_for_comparison() {
    let mut history = QuotaHistory::default();
    let mut full = [window(10080, 0.0, 9000.0)];
    observe(&mut history, "a", &mut full, 10.0, false);

    let mut unknown = [window(10080, 1.0, 9000.0)];
    unknown[0].resets_at = None;
    assert!(observe(&mut history, "a", &mut unknown, 70.0, true));
    assert_eq!(unknown[0].resets_at, None);

    let mut old = [window(10080, 40.0, 5000.0)];
    assert!(!observe(&mut history, "a", &mut old, 130.0, true));
    assert_eq!(old, unknown);
    assert_eq!(history.last_observation, Some(70.0));
}

#[test]
fn recovery_deduplication_survives_restart_and_allows_the_next_cycle() {
    let mut tracker = RecoveryTracker::default();
    let used = [window(300, 1.0, 500.0)];
    let full = [window(300, 0.0, 900.0)];
    assert!(tracker.observe("a", &used, 10.0).is_empty());
    assert_eq!(tracker.observe("a", &full, 70.0), full);
    let mut tracker: RecoveryTracker =
        serde_json::from_slice(&serde_json::to_vec(&tracker).unwrap()).unwrap();
    let spent = [window(300, 1.0, 900.0)];
    assert!(tracker.observe("a", &spent, 130.0).is_empty());
    assert!(tracker.observe("a", &full, 190.0).is_empty());
    assert!(tracker.observe("a", &spent, 250.0).is_empty());
    let next = [window(300, 0.0, 1200.0)];
    assert_eq!(tracker.observe("a", &next, 310.0), next);
}

#[test]
fn reset_time_drift_preserves_usage_and_reminder_cycles() {
    let mut history = QuotaHistory::default();
    let mut low = LowQuotaTracker::default();
    let mut reminders = DeadlineReminderTracker::default();
    let thresholds = LowQuotaThresholds {
        five_hour: 20,
        weekly: 20,
        other: 20,
    };
    let mut alerts = Vec::new();
    let mut deadlines = Vec::new();
    for (now, used, reset) in [
        (10.0, 79.0, 500.0),
        (70.0, 80.0, 498.0),
        (130.0, 81.0, 501.0),
    ] {
        let mut windows = [window(300, used, reset)];
        observe(&mut history, "a", &mut windows, now, true);
        let tracked = history.tracking_windows(&windows);
        alerts.extend(low.observe("a", &tracked, thresholds, now));
        let deadline = windows[0].resets_at.unwrap();
        assert_eq!(deadline, reset);
        assert_eq!(tracked[0].resets_at, Some(500.0));
        deadlines.extend(reminders.observe(
            "a:5h".into(),
            deadline,
            tracked[0].resets_at.unwrap(),
            now,
            &[10],
        ));
    }
    assert_eq!(alerts.len(), 1);
    assert_eq!(alerts[0].remaining(), 20.0);
    assert_eq!(deadlines, [10]);
    let points = &history.series["codex:primary:300"].points;
    assert_eq!(points.last().unwrap().segment, points[0].segment);
    assert_eq!(points.last().unwrap().used_percent, 81.0);
}

#[test]
fn interrupted_usage_updates_the_live_deadline_without_claiming_a_reset() {
    let mut history = QuotaHistory::default();
    let mut recovery = RecoveryTracker::default();
    let mut initial = [window(300, 25.0, 14_000.0)];
    observe(&mut history, "a", &mut initial, 100.0, false);
    recovery.observe("a", &initial, 100.0);

    let mut next = [window(300, 40.0, 18_300.0)];
    assert!(observe(&mut history, "a", &mut next, 600.0, true));
    assert_eq!(next[0].remaining(), 60.0);
    assert_eq!(next[0].resets_at, Some(18_300.0));
    let points = &history.series[&next[0].id].points;
    assert_ne!(points[0].segment, points[1].segment);
    assert!(!points[1].starts_new_cycle);
    assert!(recovery
        .observe("a", &history.tracking_windows(&next), 600.0)
        .is_empty());
}

#[test]
fn passing_the_original_deadline_does_not_count_the_same_usage_twice() {
    let mut history = QuotaHistory::default();
    for (now, used, reset) in [
        (450.0, 40.0, 500.0),
        (490.0, 45.0, 505.0),
        (501.0, 46.0, 505.0),
    ] {
        let mut current = [window(300, used, reset)];
        assert!(observe(&mut history, "a", &mut current, now, true));
        assert_eq!(current[0].resets_at, Some(reset));
        let point = history.series[&current[0].id].points.last().unwrap();
        assert!(!point.starts_new_cycle);
    }
}

#[test]
fn reset_reminder_follows_the_live_deadline_once_per_cycle() {
    let mut reminders = DeadlineReminderTracker::default();
    assert_eq!(
        reminders.observe("quota".into(), 710.0, 710.0, 100.0, &[10]),
        None
    );
    assert_eq!(
        reminders.observe("quota".into(), 705.0, 710.0, 106.0, &[10]),
        Some(10)
    );
    assert_eq!(
        reminders.observe("quota".into(), 708.0, 710.0, 110.0, &[10]),
        None
    );
}

fn session(owner: &str, scoped: bool, events: &[serde_json::Value]) -> String {
    let header = serde_json::json!({
        "type": "session_meta",
        "payload": { "creator_account_id": owner, "account_scoped": scoped }
    });
    std::iter::once(header.to_string())
        .chain(events.iter().map(ToString::to_string))
        .collect::<Vec<_>>()
        .join("\n")
}

fn usage_event(stamp: &str, used: f64, reset: i64) -> serde_json::Value {
    serde_json::json!({
        "type": "event_msg", "timestamp": stamp,
        "payload": { "type": "token_count", "rate_limits": {
            "limit_id": "codex", "primary": { "window_minutes": 300, "used_percent": used, "resets_at": reset }
        }}
    })
}

#[test]
fn weekly_gap_uses_the_same_log_reading_across_deadline_drift() {
    let home = tempfile::tempdir().unwrap();
    let dir = home.path().join("sessions");
    std::fs::create_dir(&dir).unwrap();
    let mut event = usage_event("2026-12-30T01:48:23.701Z", 0.0, 1_799_200_094);
    event["payload"]["rate_limits"]["primary"]["window_minutes"] = 10080.into();
    std::fs::write(dir.join("weekly.jsonl"), session("a", true, &[event])).unwrap();

    // 跳过中间的应用采样，分别从 16:53 和 16:54 的真实读数恢复。
    let account = fingerprint("a");
    for (now, reset) in [
        (1_798_620_817.876, 1_799_200_094.0),
        (1_798_620_887.179, 1_799_200_099.0),
    ] {
        let mut history = QuotaHistory::default();
        let mut prior = [window(10080, 10.0, 1_799_111_402.0)];
        observe(&mut history, &account, &mut prior, 1_798_513_471.709, false);
        let mut live = [window(10080, 15.0, reset)];
        let logs = history
            .gap(&account, &live, now, false, 180.0)
            .unwrap()
            .read(home.path());
        assert!(history.reconcile_and_observe(
            &account,
            &mut live,
            now,
            false,
            180.0,
            QuotaEvidence {
                logs,
                reset_credits: None
            }
        ));
        assert_eq!(live[0].remaining(), 85.0);
        assert_eq!(live[0].resets_at, Some(reset));
        let points = &history.series[&live[0].id].points;
        assert_eq!(points.len(), 3);
        assert_eq!(
            (points[1].date, points[1].used_percent),
            (1_798_595_303.701, 0.0)
        );
        assert!(points[1].starts_new_cycle);
        assert!(!points[2].starts_new_cycle);
        assert_eq!(points[1].resets_at, points[2].resets_at);
    }
}

#[test]
fn gap_logs_confirm_a_missed_reset_without_replaying_an_alert() {
    let home = tempfile::tempdir().unwrap();
    let dir = home.path().join("archived_sessions");
    std::fs::create_dir(&dir).unwrap();
    let data = session(
        "a",
        true,
        &[
            usage_event("1970-01-01T00:06:40Z", 12.0, 18_300),
            usage_event("1970-01-01T00:05:30Z", 0.0, 18_300),
        ],
    );
    std::fs::write(
        dir.join("sample.jsonl.zst"),
        zstd::encode_all(data.as_bytes(), 1).unwrap(),
    )
    .unwrap();

    let account = fingerprint("a");
    let mut history = QuotaHistory::default();
    let mut recovery = RecoveryTracker::default();
    let mut prior = [window(300, 25.0, 14_000.0)];
    observe(&mut history, &account, &mut prior, 100.0, false);
    recovery.observe(&account, &prior, 100.0);
    let mut next = [window(300, 40.0, 18_300.0)];
    let gap = history.gap(&account, &next, 600.0, false, 180.0).unwrap();
    let logs = gap.read(home.path());
    assert!(history.reconcile_and_observe(
        &account,
        &mut next,
        600.0,
        false,
        180.0,
        QuotaEvidence {
            logs,
            reset_credits: None
        }
    ));
    let points = &history.series[&next[0].id].points;
    assert_eq!(points.len(), 3);
    assert_eq!((points[1].date, points[1].used_percent), (330.0, 0.0));
    assert!(points[1].starts_new_cycle);
    assert_ne!(points[0].segment, points[1].segment);
    assert_eq!(next[0].remaining(), 60.0);
    assert_eq!(history.last_observation, Some(600.0));
    assert!(recovery
        .observe(&account, &history.tracking_windows(&next), 600.0)
        .is_empty());
    assert!(!observe(&mut history, &account, &mut prior, 660.0, true));
    assert_eq!(prior, next);
}

#[test]
fn gap_logs_require_matching_owner_window_time_and_usage() {
    let home = tempfile::tempdir().unwrap();
    let dir = home.path().join("sessions");
    std::fs::create_dir(&dir).unwrap();
    let valid = usage_event("1970-01-01T00:05:30Z", 1.0, 18_300);
    std::fs::write(
        dir.join("other.jsonl"),
        session("b", true, std::slice::from_ref(&valid)),
    )
    .unwrap();
    std::fs::write(
        dir.join("unscoped.jsonl"),
        session("a", false, std::slice::from_ref(&valid)),
    )
    .unwrap();
    let mut other_window = valid.clone();
    other_window["payload"]["rate_limits"]["primary"]["window_minutes"] = 10080.into();
    let mut other_bucket = valid;
    other_bucket["payload"]["rate_limits"]["limit_id"] = "other".into();
    std::fs::write(
        dir.join("current.jsonl"),
        session(
            "a",
            true,
            &[
                other_window,
                other_bucket,
                usage_event("1970-01-01T00:05:40Z", 1.0, 14_000),
                usage_event("1970-01-01T00:05:40Z", 1.0, 18_090),
                usage_event("1970-01-01T00:05:40Z", 1.0, 18_360),
                usage_event("1970-01-01T00:05:40Z", -1.0, 18_300),
                usage_event("1970-01-01T00:05:40Z", 30.0, 18_300),
                usage_event("1970-01-01T00:04:59Z", 1.0, 18_300),
                usage_event("1970-01-01T00:10:00Z", 1.0, 18_300),
            ],
        ),
    )
    .unwrap();
    let account = fingerprint("a");
    let mut history = QuotaHistory::default();
    let mut prior = [window(300, 25.0, 14_000.0)];
    observe(&mut history, &account, &mut prior, 100.0, false);
    let mut next = [window(300, 40.0, 18_300.0)];
    assert!(history.gap(&account, &prior, 600.0, false, 180.0).is_none());
    assert!(history
        .gap(&fingerprint("b"), &next, 600.0, false, 180.0)
        .is_none());
    let logs = history
        .gap(&account, &next, 600.0, true, 180.0)
        .unwrap()
        .read(home.path());
    history.reconcile_and_observe(
        &account,
        &mut next,
        600.0,
        true,
        180.0,
        QuotaEvidence {
            logs,
            reset_credits: None,
        },
    );
    let points = &history.series[&next[0].id].points;
    assert_eq!(points.len(), 2);
    assert!(!points[1].starts_new_cycle);
}

fn inventory(status: &str, expiry: f64) -> RateLimitResetCredits {
    RateLimitResetCredits {
        available_count: u64::from(status == "available"),
        credits: Some(vec![RateLimitResetCredit {
            id: "sample-card".into(),
            reset_type: "codexRateLimits".into(),
            status: status.into(),
            expires_at: Some(expiry),
        }]),
    }
}

fn observe_with_cards(
    history: &mut QuotaHistory,
    account: &str,
    now: f64,
    windows: &mut [QuotaWindow],
    cards: Option<&RateLimitResetCredits>,
) {
    assert!(history.reconcile_and_observe(
        account,
        windows,
        now,
        false,
        180.0,
        QuotaEvidence {
            reset_credits: cards,
            logs: Default::default(),
        }
    ));
}

#[test]
fn redeemed_credit_confirms_higher_usage_after_restart_and_blocks_stale_windows() {
    let mut history = QuotaHistory::default();
    let mut prior = [window(300, 25.0, 14_000.0), window(10080, 10.0, 500_000.0)];
    observe_with_cards(
        &mut history,
        "a",
        100.0,
        &mut prior,
        Some(&inventory("available", 900.0)),
    );
    let saved = serde_json::to_string(&history).unwrap();
    assert!(!saved.contains("sample-card"));
    let mut history: QuotaHistory = serde_json::from_str(&saved).unwrap();
    let mut next = [window(300, 40.0, 18_300.0), window(10080, 15.0, 605_100.0)];
    observe_with_cards(
        &mut history,
        "a",
        600.0,
        &mut next,
        Some(&inventory("redeemed", 900.0)),
    );
    for window in &next {
        let points = &history.series[&window.id].points;
        assert_eq!(points.len(), 2);
        assert!(points[1].starts_new_cycle);
    }
    assert!(!observe(&mut history, "a", &mut prior, 660.0, false));
    assert_eq!(prior, next);
    assert_eq!(history.last_observation, Some(600.0));
}

#[test]
fn missing_expired_or_incomplete_credit_details_do_not_confirm_a_reset() {
    let empty = RateLimitResetCredits {
        available_count: 0,
        credits: Some(vec![]),
    };
    for (expiry, current, expected) in [
        (900.0, None, false),
        (
            900.0,
            Some(RateLimitResetCredits {
                available_count: 0,
                credits: None,
            }),
            false,
        ),
        (
            900.0,
            Some(RateLimitResetCredits {
                available_count: 1,
                credits: Some(vec![]),
            }),
            false,
        ),
        (900.0, Some(inventory("redeeming", 900.0)), false),
        (550.0, Some(empty.clone()), false),
        (900.0, Some(empty), true),
    ] {
        let mut history = QuotaHistory::default();
        let mut prior = [window(300, 25.0, 14_000.0)];
        observe_with_cards(
            &mut history,
            "a",
            100.0,
            &mut prior,
            Some(&inventory("available", expiry)),
        );
        let mut next = [window(300, 40.0, 18_300.0)];
        observe_with_cards(&mut history, "a", 600.0, &mut next, current.as_ref());
        assert_eq!(
            history.series[&next[0].id].points[1].starts_new_cycle,
            expected
        );
    }
}

#[test]
fn a_card_cannot_confirm_an_unrelated_window_or_another_accounts_reset() {
    let mut history = QuotaHistory::default();
    let mut prior = [window(300, 25.0, 14_000.0), window(60, 10.0, 3_000.0)];
    observe_with_cards(
        &mut history,
        "a",
        100.0,
        &mut prior,
        Some(&inventory("available", 900.0)),
    );
    let mut next = [window(300, 30.0, 14_005.0), window(60, 15.0, 3_900.0)];
    observe_with_cards(
        &mut history,
        "a",
        600.0,
        &mut next,
        Some(&inventory("redeemed", 900.0)),
    );
    for series in history.series.values() {
        assert!(!series.points.last().unwrap().starts_new_cycle);
    }
    observe_with_cards(
        &mut history,
        "a",
        660.0,
        &mut next,
        Some(&inventory("available", 900.0)),
    );
    observe_with_cards(
        &mut history,
        "b",
        700.0,
        &mut next,
        Some(&inventory("redeemed", 900.0)),
    );
    for series in history.series.values() {
        assert_eq!(series.points.len(), 1);
        assert!(!series.points[0].starts_new_cycle);
    }
}
