use super::*;
use gateway_admin::ports::prompt_guard::GuardRule;

fn candidate() -> GuardRule {
    GuardRule {
        id: "custom_block_boundary".into(),
        name: String::new(),
        summary: String::new(),
        pattern: "alpha".into(),
        category: "malicious".into(),
        weight: 50,
        strict: false,
        signal_only: false,
        all_patterns: vec!["omega".into()],
        any_patterns: Vec::new(),
        exclude_patterns: Vec::new(),
    }
}

#[test]
fn learning_requires_a_runtime_hit_within_one_block() {
    let rule = candidate();
    let config = PromptGuardConfig::default();
    assert!(!rules::matches_custom(&rule, &["alpha".into(), "omega".into()], &config).unwrap());
    assert!(rules::matches_custom(&rule, &["alpha\nomega".into()], &config).unwrap());
    assert!(rules::matches_custom(&rule, &["ａｌｐｈａ\u{200b} omega".into()], &config).unwrap());
}

#[test]
fn learning_requires_effective_candidate_score() {
    let mut rule = candidate();
    let mut config = PromptGuardConfig::default();
    let blocks = vec!["alpha omega".into()];
    config.disabled_rules.push(rule.id.clone());
    assert!(!rules::matches_custom(&rule, &blocks, &config).unwrap());
    config.disabled_rules.clear();
    rule.signal_only = true;
    assert!(!rules::matches_custom(&rule, &blocks, &config).unwrap());
    rule.signal_only = false;
    rule.exclude_patterns.push("omega".into());
    assert!(!rules::matches_custom(&rule, &blocks, &config).unwrap());
    assert!(!rules::matches_custom(&candidate(), &[], &config).unwrap());
}
