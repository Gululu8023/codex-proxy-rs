use super::*;

/// 规则详情展示的「典型表达」必须真能被对应内置规则命中，避免示例误导管理员。
/// 示例是前端的语言无关数据，与评分器使用同一套归一化和匹配条件校验。
#[test]
fn rule_examples_match_their_builtin_rules() {
    let examples: BTreeMap<String, Vec<String>> = serde_json::from_str(include_str!(
        "../../../../../../frontend/src/views/prompt-guard/ruleExamples.json"
    ))
    .expect("rule examples");
    let rules = Rules::new().expect("builtin rules");
    for (id, texts) in &examples {
        let rule = rules
            .rules
            .iter()
            .find(|rule| rule.data.name == *id)
            .unwrap_or_else(|| panic!("unknown rule {id}"));
        for example in texts {
            let text = normalize(example);
            assert!(
                rule.pattern.is_match(&text)
                    && rule.all.iter().all(|r| r.is_match(&text))
                    && (rule.alternatives.is_empty() || any(&rule.alternatives, &text))
                    && !any(&rule.exclude, &text),
                "{id} does not match example {example:?}"
            );
        }
    }
}
