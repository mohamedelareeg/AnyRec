//! Permission engine (ADR-0007): autonomy modes, per-side-effect policy, spend caps, publish allow-list, emergency stop.
//! `decide` is a pure function so every rule is unit-tested.
use serde::{Deserialize, Serialize};
#[cfg(not(test))]
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Hash)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    Assistant,  // read-only: recommend, never act
    Approval,   // prepare, then ask for every action
    Supervised, // run pre-approved categories, ask for the rest
    Autonomous, // run authorised workflows within limits
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Hash)]
#[serde(rename_all = "snake_case")]
pub enum SideEffect { Read, Write, Destructive, Spend, Publish, Account }

#[derive(PartialEq, Eq, Debug, Clone)]
pub enum Decision {
    Allow,
    Ask(String),
    Deny(String),
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Caps { pub per_job_usd: f64, pub per_day_usd: f64, pub per_month_usd: f64 }

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Policy {
    pub mode: Mode,
    pub caps: Caps,
    /// Supervised mode runs these categories without asking (Destructive / Account / Publish are never pre-approvable here).
    pub preapproved: Vec<SideEffect>,
    /// Publish targets (account handles) that may be posted to without asking in Autonomous mode.
    pub publish_allow: Vec<String>,
}

impl Default for Policy {
    fn default() -> Policy {
        // Safe default: read-only, with conservative caps so enabling a mode never opens an unbounded spend.
        Policy { mode: Mode::Assistant, caps: Caps { per_job_usd: 5.0, per_day_usd: 20.0, per_month_usd: 100.0 }, preapproved: vec![SideEffect::Read, SideEffect::Write], publish_allow: vec![] }
    }
}

#[derive(Default, Clone, Copy, Debug)]
pub struct Spent { pub job: f64, pub day: f64, pub month: f64 }

#[cfg(not(test))]
static STOP: AtomicBool = AtomicBool::new(false);
// In tests the flag is per-thread so parallel tests cannot halt each other.
#[cfg(test)]
thread_local! { static STOP_T: std::cell::Cell<bool> = const { std::cell::Cell::new(false) }; }
#[cfg(not(test))]
pub fn emergency_stop(on: bool) { STOP.store(on, Ordering::SeqCst); }
#[cfg(not(test))]
pub fn is_stopped() -> bool { STOP.load(Ordering::SeqCst) }
#[cfg(test)]
pub fn emergency_stop(on: bool) { STOP_T.with(|c| c.set(on)); }
#[cfg(test)]
pub fn is_stopped() -> bool { STOP_T.with(|c| c.get()) }

/// Decide whether a tool call may run.
/// `est_usd` is the tool's own cost estimate; `target` is the publish target when relevant.
pub fn decide(p: &Policy, se: SideEffect, est_usd: f64, spent: Spent, target: Option<&str>, stopped: bool) -> Decision {
    use Decision::*;
    if se == SideEffect::Read { return Allow; }
    if stopped { return Deny("emergency stop is active".into()); }
    // spend caps apply in every mode, before anything else
    if se == SideEffect::Spend {
        if spent.job + est_usd > p.caps.per_job_usd { return Deny(format!("would exceed the per-job cap (${:.2})", p.caps.per_job_usd)); }
        if spent.day + est_usd > p.caps.per_day_usd { return Deny(format!("would exceed the daily cap (${:.2})", p.caps.per_day_usd)); }
        if spent.month + est_usd > p.caps.per_month_usd { return Deny(format!("would exceed the monthly cap (${:.2})", p.caps.per_month_usd)); }
    }
    match p.mode {
        Mode::Assistant => Deny("Assistant mode is read-only".into()),
        Mode::Approval => Ask(format!("{se:?} action needs your approval")),
        Mode::Supervised => {
            let never = matches!(se, SideEffect::Destructive | SideEffect::Account | SideEffect::Publish);
            if !never && p.preapproved.contains(&se) { Allow } else { Ask(format!("{se:?} action needs your approval")) }
        }
        Mode::Autonomous => match se {
            SideEffect::Write | SideEffect::Spend => Allow,
            SideEffect::Publish => match target {
                Some(t) if p.publish_allow.iter().any(|a| a == t) => Allow,
                _ => Ask("publish target is not on the allow-list".into()),
            },
            SideEffect::Destructive | SideEffect::Account => Ask(format!("{se:?} actions always need explicit approval")),
            SideEffect::Read => Allow,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Decision::*;
    use SideEffect::*;

    fn pol(mode: Mode) -> Policy { Policy { mode, ..Policy::default() } }
    const NONE: Spent = Spent { job: 0.0, day: 0.0, month: 0.0 };

    #[test]
    fn reads_are_always_allowed_even_when_stopped() {
        for m in [Mode::Assistant, Mode::Approval, Mode::Supervised, Mode::Autonomous] {
            assert_eq!(decide(&pol(m), Read, 0.0, NONE, None, true), Allow);
        }
    }

    #[test]
    fn assistant_denies_every_side_effect() {
        for se in [Write, Destructive, Spend, Publish, Account] {
            assert!(matches!(decide(&pol(Mode::Assistant), se, 0.0, NONE, None, false), Deny(_)), "{se:?}");
        }
    }

    #[test]
    fn approval_mode_asks_for_everything_that_acts() {
        for se in [Write, Destructive, Spend, Publish, Account] {
            assert!(matches!(decide(&pol(Mode::Approval), se, 0.1, NONE, None, false), Ask(_)), "{se:?}");
        }
    }

    #[test]
    fn supervised_runs_only_preapproved_non_sensitive_categories() {
        let p = pol(Mode::Supervised); // preapproved: read + write
        assert_eq!(decide(&p, Write, 0.0, NONE, None, false), Allow);
        assert!(matches!(decide(&p, Spend, 0.5, NONE, None, false), Ask(_)));
        let mut p2 = p.clone();
        p2.preapproved = vec![Spend, Destructive, Publish, Account];
        assert!(matches!(decide(&p2, Destructive, 0.0, NONE, None, false), Ask(_)), "destructive can never be pre-approved");
        assert!(matches!(decide(&p2, Publish, 0.0, NONE, Some("@a"), false), Ask(_)));
        assert!(matches!(decide(&p2, Account, 0.0, NONE, None, false), Ask(_)));
        assert_eq!(decide(&p2, Spend, 0.5, NONE, None, false), Allow);
    }

    #[test]
    fn autonomous_is_bounded_by_caps_and_allow_list() {
        let mut p = pol(Mode::Autonomous);
        p.publish_allow = vec!["@mychannel".into()];
        assert_eq!(decide(&p, Write, 0.0, NONE, None, false), Allow);
        assert_eq!(decide(&p, Spend, 1.0, NONE, None, false), Allow);
        assert_eq!(decide(&p, Publish, 0.0, NONE, Some("@mychannel"), false), Allow);
        assert!(matches!(decide(&p, Publish, 0.0, NONE, Some("@other"), false), Ask(_)));
        assert!(matches!(decide(&p, Destructive, 0.0, NONE, None, false), Ask(_)));
        assert!(matches!(decide(&p, Account, 0.0, NONE, None, false), Ask(_)));
    }

    #[test]
    fn spend_caps_hold_in_every_mode() {
        for m in [Mode::Approval, Mode::Supervised, Mode::Autonomous] {
            let mut p = pol(m);
            p.preapproved = vec![Spend];
            assert!(matches!(decide(&p, Spend, 6.0, NONE, None, false), Deny(r) if r.contains("per-job")), "{m:?}");
            assert!(matches!(decide(&p, Spend, 1.0, Spent { job: 0.0, day: 19.5, month: 0.0 }, None, false), Deny(r) if r.contains("daily")), "{m:?}");
            assert!(matches!(decide(&p, Spend, 1.0, Spent { job: 0.0, day: 0.0, month: 99.5 }, None, false), Deny(r) if r.contains("monthly")), "{m:?}");
        }
    }

    #[test]
    fn emergency_stop_blocks_everything_that_acts() {
        for m in [Mode::Approval, Mode::Supervised, Mode::Autonomous] {
            assert!(matches!(decide(&pol(m), Write, 0.0, NONE, None, true), Deny(r) if r.contains("emergency")));
        }
    }
}
