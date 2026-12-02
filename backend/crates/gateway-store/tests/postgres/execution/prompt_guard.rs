use super::*;
use gateway_admin::{
    model::prompt_guard_records::PromptGuardQuery,
    ports::prompt_guard::{GuardIncident, GuardListQuery, PromptGuardStore},
};
use gateway_core::engine::prompt_guard::{
    CategoryScore, GuardAction, PromptGuardAssessment, ReviewAssessment, RuleHit,
    UpstreamPolicyAssessment,
};
use gateway_store::postgres::prompt_guard::PgPromptGuardStore;

#[test]
fn upstream_policy_filter_accepts_only_supported_values() {
    let base =
        json!({"start":Utc::now() - Duration::hours(1), "end":Utc::now(), "page":1,"pageSize":1});
    let query: PromptGuardQuery = serde_json::from_value(base.clone()).unwrap();
    query.validate().unwrap();
    for code in [
        "any",
        "cyber_policy",
        "content_policy_violation",
        "refusal",
        "",
        "upstream_refusal",
        "unknown",
    ] {
        let mut input = base.clone();
        input["upstreamPolicy"] = json!(code);
        let query: PromptGuardQuery = serde_json::from_value(input).unwrap();
        assert_eq!(
            query.validate().is_ok(),
            matches!(
                code,
                "any" | "cyber_policy" | "content_policy_violation" | "refusal"
            )
        );
    }
}

#[tokio::test]
async fn prompt_guard_filters_summaries_profiles_and_key_names_share_root_facts() {
    let Some(db) = TestDatabase::create("guard_query_metadata").await else {
        return;
    };
    let execution = PgExecutionStore::new(db.pool.clone());
    let observations = admin_observability_store(&db.pool);
    let guard = PgPromptGuardStore::new(db.pool.clone());
    for key in ["key_zero_attempt", "key_deleted"] {
        sqlx::query("insert into client_api_keys(id,name,key,created_at,updated_at) values($1,'Current name',$2,now(),now())")
            .bind(key).bind(format!("synthetic-{key}")).execute(&db.pool).await.unwrap();
    }
    for (id, action, policy) in [
        ("req_cyber", Some(GuardAction::Allow), Some("cyber_policy")),
        (
            "req_content",
            Some(GuardAction::Warn),
            Some("content_policy_violation"),
        ),
        ("req_refusal", Some(GuardAction::Allow), Some("refusal")),
        ("req_plain", Some(GuardAction::Allow), None),
        ("req_legacy", Some(GuardAction::Allow), None),
        ("req_missing", None, None),
        (
            "req_disabled",
            Some(GuardAction::Disabled),
            Some("cyber_policy"),
        ),
        ("req_old", Some(GuardAction::Allow), Some("cyber_policy")),
        (
            "req_deleted",
            Some(GuardAction::Allow),
            Some("cyber_policy"),
        ),
    ] {
        let mut request = accepted_request(id);
        request.client_api_key_name_snapshot = Some("Historical name".into());
        if id == "req_old" {
            request.started_at -= StdDuration::from_secs(31 * 86400);
        }
        if id == "req_deleted" {
            request.client_api_key_ref = ClientApiKeyId::new("key_deleted").unwrap();
        }
        execution
            .create_model_request(request.clone())
            .await
            .unwrap();
        let assessment = action.map(|action| {
            let mut assessment = PromptGuardAssessment::pending();
            assessment.action = action;
            assessment.would_action = action;
            assessment.upstream_policy = policy.map(|code| UpstreamPolicyAssessment {
                code: code.into(),
                recorded: true,
                lock_applied: false,
            });
            assessment
        });
        execution
            .finalize_model_request_with_prompt_guard(early_failure(&request), assessment)
            .await
            .unwrap();
    }
    execution
        .create_model_request(accepted_request("req_running"))
        .await
        .unwrap();
    // 兼容旧摘要缺字段；SQL NULL、缺字段与显式 JSON null 均不计入上游拒绝。
    sqlx::query("update model_requests set request_observation_json = request_observation_json #- '{prompt_guard,upstreamPolicy}' where id='req_legacy'")
        .execute(&db.pool).await.unwrap();
    sqlx::query("delete from client_api_keys where id='key_deleted'")
        .execute(&db.pool)
        .await
        .unwrap();
    let base: PromptGuardQuery = serde_json::from_value(json!({
        "start":Utc::now() - Duration::hours(1), "end":Utc::now() + Duration::hours(1), "page":1, "pageSize":100
    })).unwrap();
    let all = observations
        .prompt_guard_records(base.clone())
        .await
        .unwrap();
    assert_eq!(all.summary.total, 8);
    assert_eq!(all.summary.upstream_rejected, 5);
    assert_eq!(all.summary.cyber_policy, 3);
    assert_eq!(all.summary.missing, 1);
    assert_eq!(all.items.len(), 8);
    for record in &all.items {
        assert_eq!(
            record.client_key_name.as_deref(),
            if record.request_id == "req_deleted" {
                None
            } else {
                Some("Current name")
            }
        );
    }
    for (code, expected, cyber) in [
        ("any", 5, 3),
        ("cyber_policy", 3, 3),
        ("content_policy_violation", 1, 0),
        ("refusal", 1, 0),
    ] {
        let mut query = base.clone();
        query.upstream_policy = Some(code.into());
        query.page_size = 1;
        let page = observations
            .prompt_guard_records(query.clone())
            .await
            .unwrap();
        assert_eq!(page.items.len(), 1);
        assert_eq!(page.summary.total, expected);
        assert_eq!(page.summary.upstream_rejected, expected);
        assert_eq!(page.summary.cyber_policy, cyber);
        query.page_size = 100;
        let complete = observations.prompt_guard_records(query).await.unwrap();
        assert_eq!(complete.items.len() as u64, expected);
        assert!(complete.items.iter().all(|item| {
            let policy = item
                .assessment
                .as_ref()
                .unwrap()
                .upstream_policy
                .as_ref()
                .unwrap();
            code == "any" || policy.code == code
        }));
    }
    let mut query = base.clone();
    query.upstream_policy = Some("any".into());
    query.action = Some("allow".into());
    let page = observations
        .prompt_guard_records(query.clone())
        .await
        .unwrap();
    assert_eq!(page.summary.total, 3);
    assert_eq!(page.summary.upstream_rejected, 3);
    assert_eq!(page.summary.cyber_policy, 2);
    query.request_id = Some("req_old".into());
    let page = observations
        .prompt_guard_records(query.clone())
        .await
        .unwrap();
    assert_eq!(page.summary.total, 1);
    assert_eq!(page.items[0].request_id, "req_old");
    query.action = Some("block".into());
    assert_eq!(
        observations
            .prompt_guard_records(query)
            .await
            .unwrap()
            .summary
            .total,
        0
    );

    let list = GuardListQuery {
        page: 1,
        page_size: 1,
        protocol: Some("openai".into()),
        status: None,
    };
    let profiles = guard.profiles(list.clone()).await.unwrap();
    assert_eq!(profiles["total"], 2);
    assert_eq!(profiles["items"].as_array().unwrap().len(), 1);
    let profile = &profiles["items"][0];
    assert_eq!(profile["key"], "key_zero_attempt");
    assert_eq!(profile["client_key_name"], "Current name");
    assert_eq!(profile["requests"], 5);
    assert_eq!(profile["upstream_rejections"], 3);
    assert_eq!(profile["cyber_policy_rejections"], 1);
    let mut second = list.clone();
    second.page = 2;
    let profiles = guard.profiles(second).await.unwrap();
    assert_eq!(profiles["total"], 2);
    assert!(profiles["items"][0]["client_key_name"].is_null());
    assert_eq!(profiles["items"][0]["cyber_policy_rejections"], 1);
    for (request_id, key) in [
        ("req_cyber", "key_zero_attempt"),
        ("req_deleted", "key_deleted"),
    ] {
        guard
            .record_incident(
                GuardIncident {
                    request_id: request_id.into(),
                    client_key_id: key.into(),
                    protocol: "openai".into(),
                    model: "coding".into(),
                    fingerprint: request_id.into(),
                    lock_scopes: vec!["session:one".into(), "prompt:one".into()],
                    evidence: None,
                    evidence_quality: "disabled".into(),
                    code: "cyber_policy".into(),
                    learning_enabled: false,
                },
                Some(1),
            )
            .await
            .unwrap();
    }
    let locks = guard
        .locks(GuardListQuery {
            page_size: 100,
            ..list.clone()
        })
        .await
        .unwrap();
    assert_eq!(locks["total"], 2);
    assert_eq!(locks["items"].as_array().unwrap().len(), 2);
    for lock in locks["items"].as_array().unwrap() {
        assert_eq!(
            lock["client_key_name"],
            if lock["client_key_id"] == "key_deleted" {
                Value::Null
            } else {
                json!("Current name")
            }
        );
    }
    sqlx::query("delete from client_api_keys where id='key_zero_attempt'")
        .execute(&db.pool)
        .await
        .unwrap();
    let after = observations.prompt_guard_records(base).await.unwrap();
    assert_eq!(after.summary.total, all.summary.total);
    assert_eq!(
        after.summary.upstream_rejected,
        all.summary.upstream_rejected
    );
    assert!(
        after
            .items
            .iter()
            .all(|item| item.client_key_name.is_none())
    );
    let profiles = guard.profiles(list.clone()).await.unwrap();
    assert_eq!(profiles["total"], 2);
    assert_eq!(profiles["items"][0]["requests"], 5);
    assert!(profiles["items"][0]["client_key_name"].is_null());
    let locks = guard.locks(list).await.unwrap();
    assert_eq!(locks["total"], 2);
    assert_eq!(locks["items"].as_array().unwrap().len(), 1);
    assert!(locks["items"][0]["client_key_name"].is_null());
    db.close().await;
}

#[tokio::test]
async fn prompt_guard_summary_survives_finalization_and_duplicate_delivery() {
    let Some(db) = TestDatabase::create("prompt_guard_summary").await else {
        return;
    };
    let store = PgExecutionStore::new(db.pool.clone());
    let request = accepted_request("req_guard_summary");
    store.create_model_request(request.clone()).await.unwrap();
    let mut assessment = PromptGuardAssessment::pending();
    assessment.action = GuardAction::Block;
    assessment.would_action = GuardAction::Block;
    assessment.categories.push(CategoryScore {
        category: "malicious".into(),
        raw_score: 50,
        decision_score: 50,
        observation_only: false,
    });
    assessment.hits.push(RuleHit {
        rule_id: "custom_example".into(),
        category: "malicious".into(),
        origin: "current_user".into(),
        source: "input[0]".into(),
        representation: "original".into(),
        weight: 50,
        effective_weight: 50,
        signal_only: false,
        observation_only: false,
    });
    assessment.review = Some(ReviewAssessment {
        result: "risky".into(),
        confidence_bps: Some(9000),
        threshold_bps: 8000,
        evaluated_categories: vec!["malicious".into()],
        input_chars: 10,
        selected_blocks: 1,
        omitted_blocks: 0,
        omitted_chars: 0,
        projection: "complete".into(),
        redacted: true,
        request_mode: "chat_completions".into(),
        category_scores: std::collections::BTreeMap::from([("malicious".into(), 9000)]),
    });
    assessment.upstream_policy = Some(UpstreamPolicyAssessment {
        code: "cyber_policy".into(),
        recorded: true,
        lock_applied: true,
    });
    store
        .finalize_model_request_with_prompt_guard(early_failure(&request), Some(assessment.clone()))
        .await
        .unwrap();
    assert_eq!(
        store
            .finalize_model_request_with_prompt_guard(
                early_failure(&request),
                Some(PromptGuardAssessment::pending()),
            )
            .await
            .expect_err("finalized request rejects duplicate delivery")
            .kind(),
        StoreErrorKind::InvalidState
    );
    let (outcome, recorded): (String, Value) = sqlx::query_as(
        "select outcome, request_observation_json->'prompt_guard' from model_requests where id=$1",
    )
    .bind(request.id.as_str())
    .fetch_one(&db.pool)
    .await
    .unwrap();
    assert_eq!(outcome, "failed");
    assert_eq!(recorded, serde_json::to_value(&assessment).unwrap());
    for (field, invalid) in [
        ("rawScore", json!(-1)),
        ("hits", json!([{"prompt":"must not be stored"}])),
        ("review", json!({})),
        ("action", json!("unknown")),
        ("terminal", Value::Null),
    ] {
        let mut malformed = recorded.clone();
        malformed[field] = invalid;
        let valid: bool = sqlx::query_scalar("select prompt_guard_assessment_valid($1)")
            .bind(malformed)
            .fetch_one(&db.pool)
            .await
            .unwrap();
        assert!(!valid, "invalid {field}");
    }
    db.close().await;
}

#[tokio::test]
async fn prompt_guard_records_preserve_unknown_model_with_and_without_summary() {
    let Some(db) = TestDatabase::create("guard_records_unknown_model").await else {
        return;
    };
    let store = PgExecutionStore::new(db.pool.clone());
    for (id, assessment) in [
        (
            "req_unknown_model_summary",
            Some(PromptGuardAssessment::pending()),
        ),
        ("req_unknown_model_missing", None),
    ] {
        let mut request = accepted_request(id);
        request.requested_model = None;
        store.create_model_request(request.clone()).await.unwrap();
        store
            .finalize_model_request_with_prompt_guard(early_failure(&request), assessment)
            .await
            .unwrap();
    }
    let query = serde_json::from_value(json!({
        "start": Utc::now() - Duration::hours(1), "end": Utc::now() + Duration::hours(1),
        "page": 1, "pageSize": 25
    }))
    .unwrap();
    let page = admin_observability_store(&db.pool)
        .prompt_guard_records(query)
        .await
        .unwrap();
    assert_eq!(page.summary.total, 2);
    assert_eq!(page.summary.recorded, 1);
    assert_eq!(page.summary.missing, 1);
    assert_eq!(page.items.len(), 2);
    assert!(page.items.iter().all(|record| record.model.is_none()));
    db.close().await;
}
