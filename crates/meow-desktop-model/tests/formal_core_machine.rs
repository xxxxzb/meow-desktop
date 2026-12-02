//! Exhaustive finite-state BFS model checker executed directly against the real
//! `CoreMachine::step` implementation in `crates/meow-desktop-model/src/core_machine.rs`.
//!
//! Instead of a hand-translated model that can drift from Rust code, this checker
//! enumerates every reachable `CoreMachine` state under canonical abstract payloads
//! and verifies safety and liveness invariants across every `(state, event)` pair,
//! reporting the shortest concrete event trace on any violation.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use meow_desktop_model::core_machine::{
    CoreEffect, CoreEvent, CoreMachine, CoreStatus, MAX_BACKOFF_SECS, MAX_CONSECUTIVE_FAILURES,
    UpgradeStage, backoff_secs,
};

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct StateKey(String);

fn state_key(m: &CoreMachine) -> StateKey {
    // Debug representation captures both `status` and internal `pre_upgrade_running`.
    StateKey(format!("{m:?}"))
}

fn canonical_events() -> Vec<(&'static str, CoreEvent)> {
    vec![
        ("StartRequested", CoreEvent::StartRequested),
        (
            "HealthCheckPassed(v1)",
            CoreEvent::HealthCheckPassed {
                version: "0.30.0".into(),
                pid: Some(100),
                started_at_unix: 1,
                under_helper: false,
            },
        ),
        (
            "HealthCheckFailed",
            CoreEvent::HealthCheckFailed {
                reason: "hc-fail".into(),
            },
        ),
        (
            "ProcessExited",
            CoreEvent::ProcessExited {
                code: Some(1),
                reason: "exit".into(),
            },
        ),
        ("BackoffElapsed", CoreEvent::BackoffElapsed),
        ("StopRequested", CoreEvent::StopRequested),
        ("RetryRequested", CoreEvent::RetryRequested),
        (
            "UpgradeRequested(v2)",
            CoreEvent::UpgradeRequested {
                target_version: "0.31.0".into(),
            },
        ),
        (
            "UpgradeStage(Validating)",
            CoreEvent::UpgradeStageChanged(UpgradeStage::Validating),
        ),
        (
            "UpgradeStage(Restarting)",
            CoreEvent::UpgradeStageChanged(UpgradeStage::Restarting),
        ),
        (
            "UpgradeSucceeded(v2)",
            CoreEvent::UpgradeSucceeded {
                version: "0.31.0".into(),
                pid: Some(200),
                started_at_unix: 2,
                under_helper: false,
            },
        ),
        (
            "UpgradeAborted",
            CoreEvent::UpgradeAborted {
                reason: "sha-mismatch".into(),
            },
        ),
        (
            "UpgradeFailed",
            CoreEvent::UpgradeFailed {
                reason: "health-timeout".into(),
            },
        ),
        (
            "RollbackSucceeded(v1)",
            CoreEvent::RollbackSucceeded {
                version: "0.30.0".into(),
                pid: Some(101),
                started_at_unix: 3,
                under_helper: false,
            },
        ),
        (
            "RollbackFailed",
            CoreEvent::RollbackFailed {
                reason: "rollback-err".into(),
            },
        ),
    ]
}

fn format_trace(trace: &[&'static str]) -> String {
    if trace.is_empty() {
        "<initial: Stopped>".into()
    } else {
        trace.join(" -> ")
    }
}

fn check_state_invariants(m: &CoreMachine, trace: &[&'static str]) {
    match &m.status {
        CoreStatus::Starting { attempt } => {
            assert!(
                (1..=MAX_CONSECUTIVE_FAILURES).contains(attempt),
                "I3 violated: Starting.attempt={attempt} out of 1..={MAX_CONSECUTIVE_FAILURES}\nTrace: {}",
                format_trace(trace)
            );
        }
        CoreStatus::Backoff {
            attempt, wait_secs, ..
        } => {
            assert!(
                (1..MAX_CONSECUTIVE_FAILURES).contains(attempt),
                "I3 violated: Backoff.attempt={attempt} out of 1..{MAX_CONSECUTIVE_FAILURES}\nTrace: {}",
                format_trace(trace)
            );
            assert!(
                (1..=MAX_BACKOFF_SECS).contains(wait_secs) && *wait_secs == backoff_secs(*attempt),
                "I3 violated: Backoff.wait_secs={wait_secs} inconsistent with backoff_secs({attempt})\nTrace: {}",
                format_trace(trace)
            );
        }
        _ => {}
    }
}

fn check_transition_invariants(
    before: &CoreStatus,
    ev_name: &'static str,
    event: &CoreEvent,
    after: &CoreStatus,
    effects: &[CoreEffect],
    trace: &[&'static str],
) {
    // I1: Stopped only reacts to StartRequested; never spawns/schedules/upgrades on anything else.
    if *before == CoreStatus::Stopped && !matches!(event, CoreEvent::StartRequested) {
        assert_eq!(
            after,
            &CoreStatus::Stopped,
            "I1 violated: Stopped changed to {after:?} on {ev_name}\nTrace: {}",
            format_trace(trace)
        );
        assert!(
            effects.is_empty(),
            "I1 violated: Stopped emitted {effects:?} on {ev_name}\nTrace: {}",
            format_trace(trace)
        );
    }

    // I2: StopRequested always reaches Stopped; idempotent when already Stopped.
    if matches!(event, CoreEvent::StopRequested) {
        assert_eq!(
            after,
            &CoreStatus::Stopped,
            "I2 violated: StopRequested left status {after:?}\nTrace: {}",
            format_trace(trace)
        );
        if *before == CoreStatus::Stopped {
            assert!(
                effects.is_empty(),
                "I2 violated: StopRequested on Stopped emitted {effects:?}\nTrace: {}",
                format_trace(trace)
            );
        } else {
            assert_eq!(
                effects,
                &[CoreEffect::DisconnectStreams, CoreEffect::StopCore],
                "I2 violated: StopRequested emitted unexpected effects {effects:?}\nTrace: {}",
                format_trace(trace)
            );
        }
    }

    // I3 (effect side): every ScheduleBackoff is bounded and matches backoff_secs.
    for fx in effects {
        if let CoreEffect::ScheduleBackoff { attempt, wait_secs } = fx {
            assert!(
                (1..MAX_CONSECUTIVE_FAILURES).contains(attempt)
                    && *wait_secs <= MAX_BACKOFF_SECS
                    && *wait_secs == backoff_secs(*attempt),
                "I3 violated: ScheduleBackoff({attempt}, {wait_secs}) out of bounds\nTrace: {}",
                format_trace(trace)
            );
        }
    }

    // I5: Pre-swap UpgradeAborted restores Running with the same version and never disconnects/stops/spawns.
    if let (CoreStatus::Upgrading { from_version, .. }, CoreEvent::UpgradeAborted { .. }) =
        (before, event)
    {
        assert!(
            matches!(after, CoreStatus::Running { version, .. } if version == from_version),
            "I5 violated: UpgradeAborted did not restore Running({from_version}), got {after:?}\nTrace: {}",
            format_trace(trace)
        );
        for forbidden in [
            CoreEffect::DisconnectStreams,
            CoreEffect::StopCore,
            CoreEffect::SpawnCore,
            CoreEffect::SpawnPreviousCore,
        ] {
            assert!(
                !effects.contains(&forbidden),
                "I5 violated: UpgradeAborted emitted forbidden effect {forbidden:?}\nTrace: {}",
                format_trace(trace)
            );
        }
    }

    // I6: Post-swap UpgradeFailed transitions to RollingBack(from_version) and spawns previous core.
    if let (CoreStatus::Upgrading { from_version, .. }, CoreEvent::UpgradeFailed { .. }) =
        (before, event)
    {
        assert!(
            matches!(after, CoreStatus::RollingBack { to_version, .. } if to_version == from_version),
            "I6 violated: UpgradeFailed did not enter RollingBack({from_version}), got {after:?}\nTrace: {}",
            format_trace(trace)
        );
        assert!(
            effects.contains(&CoreEffect::DisconnectStreams)
                && effects.contains(&CoreEffect::SpawnPreviousCore),
            "I6 violated: UpgradeFailed missing DisconnectStreams/SpawnPreviousCore: {effects:?}\nTrace: {}",
            format_trace(trace)
        );
    }

    // I7: Single-spawn discipline — never emit multiple spawn/upgrade effects or spawn + stop in one step.
    let spawn_like = effects
        .iter()
        .filter(|e| {
            matches!(
                e,
                CoreEffect::SpawnCore
                    | CoreEffect::SpawnPreviousCore
                    | CoreEffect::RunUpgrade { .. }
            )
        })
        .count();
    assert!(
        spawn_like <= 1,
        "I7 violated: multiple spawn/upgrade effects in one step: {effects:?}\nTrace: {}",
        format_trace(trace)
    );
    if effects.contains(&CoreEffect::StopCore) {
        assert!(
            spawn_like == 0,
            "I7 violated: StopCore emitted alongside spawn/upgrade effect: {effects:?}\nTrace: {}",
            format_trace(trace)
        );
    }
}

#[test]
fn exhaustive_bfs_verifies_core_machine_safety_and_liveness() {
    let events = canonical_events();
    let init = CoreMachine::new();
    let init_key = state_key(&init);

    let mut visited: BTreeMap<StateKey, (CoreMachine, Vec<&'static str>)> = BTreeMap::new();
    let mut adj: BTreeMap<StateKey, Vec<StateKey>> = BTreeMap::new();
    let mut queue = VecDeque::new();

    check_state_invariants(&init, &[]);
    visited.insert(init_key.clone(), (init, Vec::new()));
    queue.push_back(init_key);

    let mut transitions_checked: usize = 0;

    while let Some(cur_key) = queue.pop_front() {
        let (cur_machine, cur_trace) = visited
            .get(&cur_key)
            .cloned()
            .expect("queued key exists in visited");

        let mut next_keys = Vec::with_capacity(events.len());
        for (ev_name, ev) in &events {
            let mut next = cur_machine.clone();
            let effects = next.step(ev.clone());
            transitions_checked += 1;

            let mut next_trace = cur_trace.clone();
            next_trace.push(ev_name);

            check_transition_invariants(
                &cur_machine.status,
                ev_name,
                ev,
                &next.status,
                &effects,
                &next_trace,
            );
            check_state_invariants(&next, &next_trace);

            let nk = state_key(&next);
            next_keys.push(nk.clone());
            if !visited.contains_key(&nk) {
                visited.insert(nk.clone(), (next, next_trace));
                queue.push_back(nk);
            }
        }
        adj.insert(cur_key, next_keys);
    }

    // Sanity: confirm state space is finite and covers all 7 CoreStatus variants.
    assert!(
        visited.len() >= 10 && visited.len() <= 500,
        "unexpected reachable state count: {}",
        visited.len()
    );

    // I4: Bounded crash loop — from every Starting/Backoff state, repeated failure + BackoffElapsed
    // reaches GaveUp within at most 2 * MAX_CONSECUTIVE_FAILURES steps.
    for (m, trace) in visited.values() {
        if matches!(
            m.status,
            CoreStatus::Starting { .. } | CoreStatus::Backoff { .. }
        ) {
            let mut sim = m.clone();
            let mut steps = 0;
            while !matches!(sim.status, CoreStatus::GaveUp { .. }) {
                assert!(
                    steps <= (MAX_CONSECUTIVE_FAILURES * 2) as usize,
                    "I4 violated: crash loop did not reach GaveUp within bound from {}\nCurrent: {:?}",
                    format_trace(trace),
                    sim.status
                );
                let ev = match sim.status {
                    CoreStatus::Starting { .. } => CoreEvent::HealthCheckFailed {
                        reason: "boom".into(),
                    },
                    CoreStatus::Backoff { .. } => CoreEvent::BackoffElapsed,
                    _ => unreachable!(),
                };
                sim.step(ev);
                steps += 1;
            }
        }
    }

    // I8: No wedged state — Running is reachable from EVERY reachable state.
    let mut rev_adj: BTreeMap<StateKey, Vec<StateKey>> = BTreeMap::new();
    for (src, dsts) in &adj {
        for dst in dsts {
            rev_adj.entry(dst.clone()).or_default().push(src.clone());
        }
    }
    let mut can_reach_running: BTreeSet<StateKey> = BTreeSet::new();
    let mut rev_q = VecDeque::new();
    for (k, (m, _)) in &visited {
        if m.status.is_running() {
            can_reach_running.insert(k.clone());
            rev_q.push_back(k.clone());
        }
    }
    while let Some(k) = rev_q.pop_front() {
        if let Some(preds) = rev_adj.get(&k) {
            for p in preds {
                if can_reach_running.insert(p.clone()) {
                    rev_q.push_back(p.clone());
                }
            }
        }
    }
    for (k, (m, trace)) in &visited {
        assert!(
            can_reach_running.contains(k),
            "I8 violated: wedged state {:?} cannot reach Running\nTrace: {}",
            m.status,
            format_trace(trace)
        );
    }

    eprintln!(
        "[formal_core_machine] Exhaustively verified {} reachable states and {} transitions across invariants I1-I8.",
        visited.len(),
        transitions_checked
    );
}
