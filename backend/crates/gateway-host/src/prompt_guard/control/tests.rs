use super::*;

fn rule_json() -> Value {
    json!({"id":"custom_metadata", "pattern":"alpha", "category":"malicious", "weight":50})
}

#[test]
fn rule_metadata_supports_old_json_and_rejects_null() {
    let rule: GuardRule = serde_json::from_value(rule_json()).unwrap();
    assert!(rule.name.is_empty());
    assert!(rule.summary.is_empty());
    for field in ["name", "summary"] {
        let mut value = rule_json();
        value[field] = Value::Null;
        assert!(serde_json::from_value::<GuardRule>(value).is_err());
    }
    let input = json!({"id":1,"revision":1,"name":"name","summary":"summary","pattern":"changed"});
    assert!(serde_json::from_value::<CandidateMetadataUpdate>(input).is_err());
}

#[test]
fn rule_metadata_normalizes_before_character_limits() {
    let mut rule: GuardRule = serde_json::from_value(rule_json()).unwrap();
    rule.name = format!("　{} ", "名🙂".repeat(20));
    rule.summary = format!(" {}　", "说🙂".repeat(100));
    normalize_metadata(&mut rule.name, &mut rule.summary).unwrap();
    Rules::validate_custom(&rule).unwrap();
    assert_eq!(rule.name.chars().count(), 40);
    assert_eq!(rule.summary.chars().count(), 200);
    let unchanged = rule.clone();
    Rules::validate_custom(&rule).unwrap();
    assert_eq!(rule, unchanged);
    rule.name.push('名');
    assert!(Rules::validate_custom(&rule).is_err());
    rule.name.pop();
    rule.summary.push('说');
    assert!(Rules::validate_custom(&rule).is_err());
    rule.name = "　 ".into();
    rule.summary = "　 ".into();
    normalize_metadata(&mut rule.name, &mut rule.summary).unwrap();
    assert!(rule.name.is_empty() && rule.summary.is_empty());
    Rules::validate_custom(&rule).unwrap();
}

#[test]
fn rule_metadata_rejects_controls_before_trimming() {
    for invalid in ['\0', '\n', '\r', '\t', '\u{0085}', '\u{2028}', '\u{2029}'] {
        for field in ["name", "summary"] {
            let mut rule: GuardRule = serde_json::from_value(rule_json()).unwrap();
            if field == "name" {
                rule.name = format!("{invalid}name");
            } else {
                rule.summary = format!("summary{invalid}");
            }
            assert!(Rules::validate_custom(&rule).is_err());
            assert!(normalize_metadata(&mut rule.name, &mut rule.summary).is_err());
        }
    }
}

#[test]
fn generated_proposals_preserve_only_administrator_metadata() {
    let mut existing: GuardRule = serde_json::from_value(rule_json()).unwrap();
    existing.name = "管理员名称".into();
    existing.summary = "管理员说明".into();
    for include_metadata in [false, true] {
        let mut proposed = rule_json();
        proposed["pattern"] = json!("omega");
        if include_metadata {
            proposed["name"] = json!("model name");
            proposed["summary"] = json!("model summary");
        }
        let content = json!({"rule":proposed,"rationale":"reason"}).to_string();
        let (regenerated, rationale) = parse_proposal(&content, Some(&existing)).unwrap();
        assert_eq!(regenerated.name, existing.name);
        assert_eq!(regenerated.summary, existing.summary);
        assert_eq!(regenerated.pattern, "omega");
        assert_eq!(rationale, "reason");
        let (generated, _) = parse_proposal(&content, None).unwrap();
        assert!(generated.name.is_empty() && generated.summary.is_empty());
    }
}

#[test]
fn catalog_exposes_metadata_only_for_custom_rules() {
    let mut rule: GuardRule = serde_json::from_value(rule_json()).unwrap();
    rule.name = "显示名称".into();
    rule.summary = "作用说明".into();
    let catalog = Rules::with_custom(std::slice::from_ref(&rule))
        .unwrap()
        .catalog();
    for item in catalog["rules"].as_array().unwrap() {
        if item["source"] == "custom" {
            assert_eq!(item["id"], rule.id);
            assert_eq!(item["name"], rule.name);
            assert_eq!(item["summary"], rule.summary);
        } else {
            assert!(item.get("name").is_none());
            assert!(item.get("summary").is_none());
        }
    }
}
