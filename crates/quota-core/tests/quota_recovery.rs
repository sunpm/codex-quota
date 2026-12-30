use quota_core::{
    DeadlineReminderTracker, LowQuotaThresholds, LowQuotaTracker, QuotaHistory, QuotaWindow,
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
        continuous = history.reconcile_and_observe("a", &mut windows, now, continuous, 180.0);
        for recovered in recovery.observe("a", &windows, now) {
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
fn old_week_does_not_block_another_window_or_account() {
    let mut history = QuotaHistory::default();
    let mut initial = [window(300, 10.0, 500.0), window(10080, 0.0, 9000.0)];
    history.reconcile_and_observe("a", &mut initial, 10.0, false, 180.0);
    let mut mixed = [window(300, 12.0, 500.0), window(10080, 40.0, 5000.0)];
    assert!(history.reconcile_and_observe("a", &mut mixed, 70.0, true, 180.0));
    assert_eq!(mixed[0].used_percent, 12.0);
    assert_eq!(mixed[1], initial[1]);
    assert_eq!(history.series[&initial[1].id].points.len(), 1);

    let mut other = [window(10080, 40.0, 5000.0)];
    assert!(history.reconcile_and_observe("b", &mut other, 130.0, true, 180.0));
    assert_eq!(other[0].remaining(), 60.0);
}

#[test]
fn missing_reset_keeps_the_last_known_cycle_for_comparison() {
    let mut history = QuotaHistory::default();
    let mut full = [window(10080, 0.0, 9000.0)];
    history.reconcile_and_observe("a", &mut full, 10.0, false, 180.0);

    let mut unknown = [window(10080, 1.0, 9000.0)];
    unknown[0].resets_at = None;
    assert!(history.reconcile_and_observe("a", &mut unknown, 70.0, true, 180.0));
    assert_eq!(unknown[0].resets_at, None);

    let mut old = [window(10080, 40.0, 5000.0)];
    assert!(!history.reconcile_and_observe("a", &mut old, 130.0, true, 180.0));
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
        history.reconcile_and_observe("a", &mut windows, now, true, 180.0);
        alerts.extend(low.observe("a", &windows, thresholds, now));
        let deadline = windows[0].resets_at.unwrap();
        deadlines.extend(reminders.observe("a:5h".into(), deadline, now, &[10]));
    }
    assert_eq!(alerts.len(), 1);
    assert_eq!(alerts[0].remaining(), 20.0);
    assert_eq!(deadlines, [10]);
    let points = &history.series["codex:primary:300"].points;
    assert_eq!(points.last().unwrap().segment, points[0].segment);
    assert_eq!(points.last().unwrap().used_percent, 81.0);
}
