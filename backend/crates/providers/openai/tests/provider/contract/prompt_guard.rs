use super::*;
use async_trait::async_trait;
use gateway_core::engine::prompt_guard::{PromptGuard, PromptGuardContext};
use gateway_core::error::ProviderError;
use gateway_core::lifecycle::Deadline;
use gateway_core::operation::ClientTurn;
use std::sync::atomic::{AtomicUsize, Ordering};

#[derive(Debug, Default)]
struct ObservedGuard {
    checks: Mutex<Vec<(String, Value)>>,
    refusals: AtomicUsize,
}

#[async_trait]
impl PromptGuard for ObservedGuard {
    async fn check(
        &self,
        operation: &Operation,
        _: PromptGuardContext<'_>,
        _: &CancellationToken,
        _: Deadline,
    ) -> Result<(), ProviderError> {
        let Operation::Generate(request) = operation else {
            panic!("generate request");
        };
        assert_eq!(
            request.protocol_payload().context()["session_id"],
            "guard-context"
        );
        let turn = request
            .client_turn()
            .expect("entry-point identity survives final body replacement");
        self.checks.lock().unwrap().push((
            turn.thread_id().to_owned(),
            serde_json::from_slice(&operation.wire_body().unwrap()).unwrap(),
        ));
        Ok(())
    }

    async fn observe_refusal(&self, _: PromptGuardContext<'_>) {
        self.refusals.fetch_add(1, Ordering::SeqCst);
    }
}

#[tokio::test]
async fn prompt_guard_policy_and_refusal_close_the_http_sse_websocket_paths() {
    for transport in ["http_error", "sse", "websocket"] {
        for policy in [true, false] {
            if transport == "http_error" && !policy {
                continue;
            }
            let store = Arc::new(MemoryAccountStore::default());
            create_account(&store, "acct_provider_contract").await;
            let before = store.account("acct_provider_contract").unwrap();
            let cooldowns = Arc::new(MemoryCooldownPort::new());
            let error = json!({"code":"server_error","type":"server_error","codex_error_info":"cyber_policy","message":"synthetic refusal"});
            let terminal = if policy {
                json!({"type":"response.failed","response":{"id":"resp_guard","error":error}})
            } else {
                json!({"type":"response.completed","response":{"id":"resp_guard","output":[{"type":"message","id":"msg_guard","role":"assistant","content":[{"type":"refusal","refusal":"declined"}]}],"usage":{"input_tokens":4,"output_tokens":2}}})
            };
            let events = vec![
                json!({"type":"response.created","response":{"id":"resp_guard","model":"gpt-5.4"}}),
                json!({"type":"response.refusal.delta","output_index":0,"content_index":0,"delta":"declined"}),
                terminal.clone(),
            ];
            let (url, http, websocket) = if transport == "websocket" {
                let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
                let url = format!("http://{}", listener.local_addr().unwrap());
                let task = tokio::spawn(async move {
                    let (socket, _) = listener.accept().await.unwrap();
                    let mut socket = accept_codex_test_websocket(socket).await;
                    socket.next().await.unwrap().unwrap();
                    for event in events {
                        socket
                            .send(Message::Text(event.to_string().into()))
                            .await
                            .unwrap();
                    }
                });
                (url, None, Some(task))
            } else {
                let server = MockServer::start().await;
                let response = if transport == "http_error" {
                    ResponseTemplate::new(500).set_body_json(json!({"error":error}))
                } else {
                    ResponseTemplate::new(200).set_body_raw(
                        events
                            .iter()
                            .map(|event| format!("data: {event}\n\n"))
                            .collect::<String>(),
                        "text/event-stream",
                    )
                };
                Mock::given(method("POST"))
                    .and(path("/codex/responses"))
                    .respond_with(response)
                    .expect(1)
                    .mount(&server)
                    .await;
                (server.uri(), Some(server), None)
            };
            let guard = Arc::new(ObservedGuard::default());
            let payload = ProtocolPayload::json_object(
                "openai",
                json!({"model":"gpt-5.4","input":"hello"})
                    .as_object()
                    .unwrap()
                    .clone(),
            )
            .unwrap()
            .with_context(Map::from_iter([
                ("use_websocket".into(), json!(transport == "websocket")),
                ("session_id".into(), json!("guard-context")),
            ]));
            let operation = Operation::Generate(
                GenerateRequest::from_protocol_payload(payload)
                    .with_client_turn(ClientTurn::new("guard-thread".into(), "guard-turn".into())),
            );
            let request_context = RequestAttemptContext::new(
                ModelRequestId::new("req_guard_contract").unwrap(),
                ClientApiKeyId::new("key_openai_contract").unwrap(),
            )
            .with_prompt_guard(Some(guard.clone()))
            .with_request_location(Some(global_request_location()));
            let context = AttemptContext::new(
                request_context,
                NonZeroU32::MIN,
                SystemTime::now() + Duration::from_secs(30),
                account_policy(),
                AccountAttemptContext::new(BTreeSet::new(), None, None)
                    .with_account_scope(contract_account_scope()),
                None,
                CancellationToken::new(),
            );
            let (provider, pool) = provider_with_cooldowns(&store, url, cooldowns);
            let mut stream = provider
                .execute(planned_request("openai", operation), context)
                .await
                .unwrap();
            let mut failure = None;
            let mut completed = false;
            while let Some(event) = stream.next().await {
                match event {
                    Ok(event) => {
                        completed |= event
                            .canonical_facts()
                            .iter()
                            .any(|event| matches!(event, GatewayEvent::Completed(_)))
                    }
                    Err(error) => {
                        failure = Some(error);
                        break;
                    }
                }
            }
            if policy {
                let failure = failure.expect("policy rejection");
                let fields = failure.upstream_failure_fields().unwrap();
                assert_eq!(fields.code.as_deref(), Some("server_error"));
                assert_eq!(fields.error_type.as_deref(), Some("server_error"));
                assert_eq!(fields.codex_error_info.as_deref(), Some("cyber_policy"));
                assert_eq!(
                    gateway_core::engine::prompt_guard::upstream_policy_code(&failure),
                    Some("cyber_policy")
                );
                assert!(failure.retry_is_prohibited());
                assert!(!provider_openai::openai_failure_affects_account_score(
                    &failure
                ));
                assert_eq!(guard.refusals.load(Ordering::SeqCst), 0);
                assert_eq!(
                    store.account("acct_provider_contract").unwrap().revision(),
                    before.revision()
                );
            } else {
                assert!(failure.is_none(), "native refusal remains successful");
                assert!(completed);
                assert_eq!(guard.refusals.load(Ordering::SeqCst), 1);
            }
            {
                let checks = guard.checks.lock().unwrap();
                assert!(!checks.is_empty());
                for (thread, body) in checks.iter() {
                    assert_eq!(thread, "guard-thread");
                    assert_eq!(body["model"], "gpt-5.4");
                    assert!(!body.to_string().contains("guard-thread"));
                    assert!(!body.to_string().contains("guard-context"));
                }
            }
            if let Some(task) = websocket {
                task.await.unwrap();
            }
            if let Some(server) = http {
                assert_eq!(server.received_requests().await.unwrap().len(), 1);
            }
            drop(stream);
            pool.shutdown().await;
        }
    }
}
