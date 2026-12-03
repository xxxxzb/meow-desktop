//! Structured per-subscription user rule overlay (add, reorder, disable) and deterministic merge.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::api::RuleEntry;

/// Scope key used in `AppSettings::rule_overlays` when no subscription is active (bootstrap mode).
pub const BOOTSTRAP_RULE_SCOPE: &str = "__default__";

fn is_zero(v: &usize) -> bool {
    *v == 0
}

/// Stable identity for a single rule occurrence within a base+added rule list.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct RuleRef {
    pub rule: String,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub occurrence: usize,
}

impl RuleRef {
    #[must_use]
    pub fn new(rule: impl Into<String>, occurrence: usize) -> Self {
        Self {
            rule: rule.into(),
            occurrence,
        }
    }
}

/// Relative placement for a reordered rule.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum RulePlacement {
    Top,
    Before { anchor: RuleRef },
    After { anchor: RuleRef },
}

impl RulePlacement {
    #[must_use]
    pub fn anchor(&self) -> Option<&RuleRef> {
        match self {
            Self::Top => None,
            Self::Before { anchor } | Self::After { anchor } => Some(anchor),
        }
    }
}

/// A single user-initiated rule priority move.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RuleMove {
    pub rule: RuleRef,
    pub placement: RulePlacement,
}

/// Structured user rule modifications layered over a subscription's (or bootstrap) base rules.
///
/// Stored per subscription scope in `AppSettings::rule_overlays` so:
/// - Original profile YAML files under `profiles/` are never mutated or corrupted.
/// - Refreshing a subscription cleanly re-merges user additions, surviving reorders, and disables.
/// - Switching subscriptions isolates each profile's rules and target proxy groups.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct RuleOverlay {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub added_rules: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub moves: Vec<RuleMove>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub disabled_rules: Vec<RuleRef>,
}

impl RuleOverlay {
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.added_rules.is_empty() && self.moves.is_empty() && self.disabled_rules.is_empty()
    }

    pub fn record_append(&mut self, rule: &str) {
        let trimmed = rule.trim();
        if !trimmed.is_empty() {
            self.added_rules.push(trimmed.to_string());
        }
    }

    /// Records a rule reorder and prunes superseded earlier moves of the same rule.
    pub fn record_move(&mut self, rule: RuleRef, placement: RulePlacement, base_rules: &[String]) {
        if placement.anchor() == Some(&rule) {
            return;
        }
        // Any earlier move of `rule` that is not referenced as an anchor by a later move has no
        // observable effect once `rule` is repositioned again.
        let mut remove_indices = Vec::new();
        for (idx, mv) in self.moves.iter().enumerate().rev() {
            if mv.rule == rule {
                remove_indices.push(idx);
            } else if mv.placement.anchor() == Some(&rule) {
                break;
            }
        }
        for idx in remove_indices {
            self.moves.remove(idx);
        }
        self.moves.push(RuleMove { rule, placement });

        let unmoved = build_base_with_added(base_rules, &self.added_rules);
        let moved = apply_moves(unmoved.clone(), &self.moves);
        if moved == unmoved {
            self.moves.clear();
        }
    }

    pub fn set_disabled(&mut self, rule: RuleRef, disabled: bool) {
        if disabled {
            if !self.disabled_rules.contains(&rule) {
                self.disabled_rules.push(rule);
            }
        } else {
            self.disabled_rules.retain(|r| r != &rule);
        }
    }
}

/// A single resolved runtime rule entry with its stable identity and disabled flag.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResolvedRule {
    pub id: RuleRef,
    pub raw: String,
    pub disabled: bool,
}

/// Result of merging a `RuleOverlay` onto a list of base rules.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ResolvedRules {
    pub entries: Vec<ResolvedRule>,
}

impl ResolvedRules {
    #[must_use]
    pub fn raw_rules(&self) -> Vec<String> {
        self.entries.iter().map(|e| e.raw.clone()).collect()
    }

    #[must_use]
    pub fn has_disabled(&self) -> bool {
        self.entries.iter().any(|e| e.disabled)
    }

    /// Maps each live `/rules` index to its index in `self.entries`.
    ///
    /// Uses direct 1:1 mapping when lengths match; falls back to subsequence alignment when the
    /// core skipped an unparseable rule line from the subscription.
    #[must_use]
    pub fn align_with_live(&self, live: &[RuleEntry]) -> Vec<Option<usize>> {
        if self.entries.len() == live.len() {
            return (0..live.len()).map(Some).collect();
        }
        let mut out = Vec::with_capacity(live.len());
        let mut cursor = 0usize;
        for live_rule in live {
            if let Some(rel) = self.entries[cursor..]
                .iter()
                .position(|cand| rule_matches_entry(&cand.raw, live_rule))
            {
                let matched = cursor + rel;
                out.push(Some(matched));
                cursor = matched + 1;
            } else {
                out.push(None);
            }
        }
        out
    }

    /// Resolves the stable `RuleRef` for a live `/rules` index.
    #[must_use]
    pub fn rule_ref_at(&self, live: Option<&[RuleEntry]>, index: usize) -> Option<RuleRef> {
        let mapped = match live {
            Some(live_rules) => self
                .align_with_live(live_rules)
                .get(index)
                .copied()
                .flatten(),
            None => Some(index),
        }?;
        self.entries.get(mapped).map(|e| e.id.clone())
    }

    /// Computes live `/rules` indices that must be marked `disabled: true` via `PATCH /rules/disable`.
    #[must_use]
    pub fn live_disabled_indices(&self, live: &[RuleEntry]) -> Vec<usize> {
        self.align_with_live(live)
            .into_iter()
            .enumerate()
            .filter_map(|(live_idx, resolved_idx)| {
                let idx = resolved_idx?;
                self.entries
                    .get(idx)
                    .filter(|e| e.disabled)
                    .map(|_| live_idx)
            })
            .collect()
    }
}

/// Applies `overlay` onto `base_rules` deterministically without mutating the source list.
#[must_use]
pub fn apply_rule_overlay(base_rules: &[String], overlay: Option<&RuleOverlay>) -> ResolvedRules {
    let empty = RuleOverlay::default();
    let ov = overlay.unwrap_or(&empty);
    let tagged = build_base_with_added(base_rules, &ov.added_rules);
    let ordered = apply_moves(tagged, &ov.moves);
    let entries = ordered
        .into_iter()
        .map(|id| {
            let disabled = ov.disabled_rules.contains(&id);
            let raw = id.rule.clone();
            ResolvedRule { id, raw, disabled }
        })
        .collect();
    ResolvedRules { entries }
}

fn build_base_with_added(base_rules: &[String], added_rules: &[String]) -> Vec<RuleRef> {
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut out = Vec::with_capacity(base_rules.len() + added_rules.len());
    for raw in base_rules.iter().chain(added_rules.iter()) {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            continue;
        }
        let key = trimmed.to_string();
        let occ = counts.entry(key.clone()).or_insert(0);
        let id = RuleRef::new(key, *occ);
        *occ += 1;
        out.push(id);
    }
    out
}

fn apply_moves(mut items: Vec<RuleRef>, moves: &[RuleMove]) -> Vec<RuleRef> {
    for mv in moves {
        let Some(src_idx) = items.iter().position(|r| r == &mv.rule) else {
            continue;
        };
        match &mv.placement {
            RulePlacement::Top => {
                let item = items.remove(src_idx);
                items.insert(0, item);
            }
            RulePlacement::Before { anchor } => {
                if anchor == &mv.rule || !items.iter().any(|r| r == anchor) {
                    continue;
                }
                let item = items.remove(src_idx);
                if let Some(anchor_idx) = items.iter().position(|r| r == anchor) {
                    items.insert(anchor_idx, item);
                } else {
                    items.insert(src_idx.min(items.len()), item);
                }
            }
            RulePlacement::After { anchor } => {
                if anchor == &mv.rule || !items.iter().any(|r| r == anchor) {
                    continue;
                }
                let item = items.remove(src_idx);
                if let Some(anchor_idx) = items.iter().position(|r| r == anchor) {
                    items.insert(anchor_idx + 1, item);
                } else {
                    items.insert(src_idx.min(items.len()), item);
                }
            }
        }
    }
    items
}

fn normalize_rule_type(s: &str) -> String {
    s.chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|c| c.to_ascii_lowercase())
        .collect()
}

/// Splits top-level commas outside balanced parentheses (handles Clash `AND`/`OR`/`NOT` rules).
fn split_top_level_commas(raw: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut depth = 0usize;
    let mut start = 0usize;
    for (idx, ch) in raw.char_indices() {
        match ch {
            '(' => depth = depth.saturating_add(1),
            ')' => depth = depth.saturating_sub(1),
            ',' if depth == 0 => {
                parts.push(raw[start..idx].trim());
                start = idx + 1;
            }
            _ => {}
        }
    }
    parts.push(raw[start..].trim());
    parts
}

fn rule_matches_entry(raw: &str, entry: &RuleEntry) -> bool {
    let parts = split_top_level_commas(raw.trim());
    let (rule_type, payload, proxy) = match parts.as_slice() {
        [ty, target] => (*ty, "", *target),
        [ty, payload, target, ..] => (*ty, *payload, *target),
        _ => return false,
    };
    normalize_rule_type(rule_type) == normalize_rule_type(&entry.rule_type)
        && payload == entry.payload.trim()
        && proxy == entry.proxy.trim()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::RuleExtra;

    fn strs(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| (*s).to_string()).collect()
    }

    fn entry(index: usize, rule_type: &str, payload: &str, proxy: &str) -> RuleEntry {
        RuleEntry {
            index,
            rule_type: rule_type.into(),
            payload: payload.into(),
            proxy: proxy.into(),
            size: -1,
            extra: RuleExtra::default(),
        }
    }

    #[test]
    fn append_reorder_and_disable_merge_deterministically() {
        let base = strs(&[
            "DOMAIN-SUFFIX,alpha.test,DIRECT",
            "DOMAIN,beta.test,节点选择",
            "MATCH,节点选择",
        ]);
        let mut ov = RuleOverlay::default();
        ov.record_append("DOMAIN-SUFFIX,gamma.test,DIRECT");

        // Bubble gamma from index 3 -> 2 -> 1 -> 0 (consecutive moves coalesce into 1 Top move).
        let gamma = RuleRef::new("DOMAIN-SUFFIX,gamma.test,DIRECT", 0);
        let match_rule = RuleRef::new("MATCH,节点选择", 0);
        let beta = RuleRef::new("DOMAIN,beta.test,节点选择", 0);
        ov.record_move(
            gamma.clone(),
            RulePlacement::Before { anchor: match_rule },
            &base,
        );
        ov.record_move(
            gamma.clone(),
            RulePlacement::Before {
                anchor: beta.clone(),
            },
            &base,
        );
        ov.record_move(gamma.clone(), RulePlacement::Top, &base);
        assert_eq!(ov.moves.len(), 1);
        assert_eq!(ov.moves[0].placement, RulePlacement::Top);

        ov.set_disabled(gamma.clone(), true);
        ov.set_disabled(beta, true);

        let resolved = apply_rule_overlay(&base, Some(&ov));
        assert_eq!(
            resolved.raw_rules(),
            strs(&[
                "DOMAIN-SUFFIX,gamma.test,DIRECT",
                "DOMAIN-SUFFIX,alpha.test,DIRECT",
                "DOMAIN,beta.test,节点选择",
                "MATCH,节点选择",
            ])
        );
        assert!(resolved.entries[0].disabled);
        assert!(!resolved.entries[1].disabled);
        assert!(resolved.entries[2].disabled);
        assert!(!resolved.entries[3].disabled);

        // Re-enable gamma and verify it clears cleanly.
        ov.set_disabled(gamma, false);
        let resolved2 = apply_rule_overlay(&base, Some(&ov));
        assert!(!resolved2.entries[0].disabled);
        assert!(resolved2.entries[2].disabled);
    }

    #[test]
    fn moving_back_to_original_order_clears_moves() {
        let base = strs(&[
            "DOMAIN-SUFFIX,alpha.test,DIRECT",
            "DOMAIN,beta.test,节点选择",
            "MATCH,节点选择",
        ]);
        let mut ov = RuleOverlay::default();
        let alpha = RuleRef::new("DOMAIN-SUFFIX,alpha.test,DIRECT", 0);
        let beta = RuleRef::new("DOMAIN,beta.test,节点选择", 0);

        ov.record_move(alpha.clone(), RulePlacement::After { anchor: beta }, &base);
        assert_eq!(
            apply_rule_overlay(&base, Some(&ov)).raw_rules(),
            strs(&[
                "DOMAIN,beta.test,节点选择",
                "DOMAIN-SUFFIX,alpha.test,DIRECT",
                "MATCH,节点选择",
            ])
        );

        ov.record_move(alpha, RulePlacement::Top, &base);
        assert!(ov.moves.is_empty());
        assert!(ov.is_empty());
    }

    #[test]
    fn move_coalescing_preserves_anchor_dependencies() {
        let base = strs(&["A", "B", "C"]);
        let a = RuleRef::new("A", 0);
        let b = RuleRef::new("B", 0);
        let c = RuleRef::new("C", 0);
        let mut ov = RuleOverlay::default();

        // [A, B, C] -> [B, A, C] -> [B, C, A] -> [A, B, C]
        ov.record_move(a.clone(), RulePlacement::After { anchor: b }, &base);
        ov.record_move(c, RulePlacement::Before { anchor: a.clone() }, &base);
        assert_eq!(
            apply_rule_overlay(&base, Some(&ov)).raw_rules(),
            strs(&["B", "C", "A"])
        );

        ov.record_move(a, RulePlacement::Top, &base);
        assert_eq!(
            apply_rule_overlay(&base, Some(&ov)).raw_rules(),
            strs(&["A", "B", "C"])
        );
        assert!(ov.moves.is_empty());
    }

    #[test]
    fn subscription_update_merges_added_reordered_and_disabled_rules_safely() {
        let sub_v1 = strs(&[
            "DOMAIN-SUFFIX,alpha.test,DIRECT",
            "DOMAIN,beta.test,节点选择",
            "DOMAIN,gamma.test,节点选择",
            "MATCH,节点选择",
        ]);
        let mut ov = RuleOverlay::default();
        ov.record_append("DOMAIN-SUFFIX,user.test,DIRECT");
        ov.record_move(
            RuleRef::new("DOMAIN-SUFFIX,user.test,DIRECT", 0),
            RulePlacement::Top,
            &sub_v1,
        );
        ov.record_move(
            RuleRef::new("DOMAIN,gamma.test,节点选择", 0),
            RulePlacement::Before {
                anchor: RuleRef::new("DOMAIN,beta.test,节点选择", 0),
            },
            &sub_v1,
        );
        ov.set_disabled(RuleRef::new("DOMAIN,beta.test,节点选择", 0), true);
        ov.set_disabled(RuleRef::new("DOMAIN-SUFFIX,user.test,DIRECT", 0), true);

        // Subscription v2 inserts a new rule and removes beta.test.
        let sub_v2 = strs(&[
            "DOMAIN-SUFFIX,alpha.test,DIRECT",
            "DOMAIN,new-upstream.test,节点选择",
            "DOMAIN,gamma.test,节点选择",
            "MATCH,节点选择",
        ]);
        let merged = apply_rule_overlay(&sub_v2, Some(&ov));
        assert_eq!(
            merged.raw_rules(),
            strs(&[
                "DOMAIN-SUFFIX,user.test,DIRECT",
                "DOMAIN-SUFFIX,alpha.test,DIRECT",
                "DOMAIN,new-upstream.test,节点选择",
                "DOMAIN,gamma.test,节点选择",
                "MATCH,节点选择",
            ])
        );
        // user.test stays disabled; missing beta.test is skipped without disabling any other rule.
        assert!(merged.entries[0].disabled);
        assert!(merged.entries[1..].iter().all(|e| !e.disabled));
    }

    #[test]
    fn duplicate_rule_strings_track_occurrence_across_reorder_and_disable() {
        let base = strs(&["DOMAIN,dup.test,DIRECT", "MATCH,节点选择"]);
        let mut ov = RuleOverlay::default();
        ov.record_append("DOMAIN,dup.test,DIRECT");

        let second_dup = RuleRef::new("DOMAIN,dup.test,DIRECT", 1);
        ov.record_move(second_dup.clone(), RulePlacement::Top, &base);
        ov.set_disabled(second_dup, true);

        let resolved = apply_rule_overlay(&base, Some(&ov));
        assert_eq!(
            resolved.raw_rules(),
            strs(&[
                "DOMAIN,dup.test,DIRECT",
                "DOMAIN,dup.test,DIRECT",
                "MATCH,节点选择",
            ])
        );
        assert!(resolved.entries[0].disabled);
        assert!(!resolved.entries[1].disabled);
        assert!(!resolved.entries[2].disabled);
    }

    #[test]
    fn aligns_when_core_skips_unparseable_rule_line() {
        let base = strs(&[
            "DOMAIN-SUFFIX,alpha.test,DIRECT",
            "NOT_A_VALID_RULE",
            "IP-CIDR,10.0.0.0/8,DIRECT,no-resolve",
            "MATCH,节点选择",
        ]);
        let mut ov = RuleOverlay::default();
        ov.set_disabled(
            RuleRef::new("IP-CIDR,10.0.0.0/8,DIRECT,no-resolve", 0),
            true,
        );

        let resolved = apply_rule_overlay(&base, Some(&ov));
        // Live core dropped `NOT_A_VALID_RULE`, so IP-CIDR is at live index 1 (not 2).
        let live = vec![
            entry(0, "DomainSuffix", "alpha.test", "DIRECT"),
            entry(1, "IPCIDR", "10.0.0.0/8", "DIRECT"),
            entry(2, "Match", "", "节点选择"),
        ];
        assert_eq!(resolved.live_disabled_indices(&live), vec![1]);
        assert_eq!(
            resolved.rule_ref_at(Some(&live), 1),
            Some(RuleRef::new("IP-CIDR,10.0.0.0/8,DIRECT,no-resolve", 0))
        );
    }
}
