use super::*;
use axon_core::config::Config;
use axon_llm::{CompletionRequest, CompletionRunner, CompletionTurnResult, LlmBackendKind};
use std::sync::{Arc, Mutex};

#[derive(Clone)]
struct MockRunner {
    observed: Arc<Mutex<Vec<CompletionRequest>>>,
    stream_deltas: Vec<String>,
    stream_result: Result<String, String>,
    text_result: Result<String, String>,
}

impl MockRunner {
    fn with_streaming(deltas: &[&str], final_text: &str) -> Self {
        Self {
            observed: Arc::default(),
            stream_deltas: deltas.iter().map(|delta| (*delta).to_string()).collect(),
            stream_result: Ok(final_text.to_string()),
            text_result: Ok(final_text.to_string()),
        }
    }

    fn with_text(final_text: &str) -> Self {
        Self {
            observed: Arc::default(),
            stream_deltas: Vec::new(),
            stream_result: Ok(final_text.to_string()),
            text_result: Ok(final_text.to_string()),
        }
    }
}

#[async_trait::async_trait]
impl CompletionRunner for MockRunner {
    async fn complete_text(
        &self,
        req: CompletionRequest,
    ) -> Result<CompletionTurnResult, Box<dyn Error + Send + Sync>> {
        self.observed.lock().expect("lock poisoned").push(req);
        match &self.text_result {
            Ok(text) => Ok(CompletionTurnResult {
                text: text.clone(),
                usage: None,
            }),
            Err(err) => Err(std::io::Error::other(err.clone()).into()),
        }
    }

    async fn complete_streaming<F>(
        &self,
        req: CompletionRequest,
        on_delta: &mut F,
    ) -> Result<CompletionTurnResult, Box<dyn Error + Send + Sync>>
    where
        F: FnMut(&str) -> Result<(), Box<dyn Error + Send + Sync>> + Send,
    {
        self.observed.lock().expect("lock poisoned").push(req);
        for delta in &self.stream_deltas {
            on_delta(delta)?;
        }
        match &self.stream_result {
            Ok(text) => Ok(CompletionTurnResult {
                text: text.clone(),
                usage: None,
            }),
            Err(err) => Err(std::io::Error::other(err.clone()).into()),
        }
    }
}

/// Test-only runner-injected variant of [`ask_llm_streaming`], mirroring
/// legacy `streaming_test_support::ask_llm_streaming_with_runner` minus the
/// dropped tagged plumbing.
async fn ask_llm_streaming_with_runner<R>(
    runner: &R,
    cfg: &Config,
    query: &str,
    context: &str,
    print_tokens: bool,
) -> Result<String, Box<dyn Error + Send + Sync>>
where
    R: CompletionRunner + ?Sized,
{
    let req = ask_completion_request(cfg, query, context, true);
    let mut answer = String::new();
    let mut saw_stream_payload = false;
    let response = axon_llm::complete_streaming_with_runner(runner, req, |delta| {
        process_stream_delta(delta, &mut answer, print_tokens, &mut saw_stream_payload)
            .map_err(|err| -> Box<dyn Error + Send + Sync> { err.to_string().into() })?;
        Ok(())
    })
    .await?;
    finalize_stream_answer(answer, saw_stream_payload, response.text)
        .map_err(|err| err.to_string().into())
}

async fn baseline_llm_non_streaming_with_runner<R>(
    runner: &R,
    cfg: &Config,
    query: &str,
) -> Result<String, Box<dyn Error + Send + Sync>>
where
    R: CompletionRunner + ?Sized,
{
    let req = baseline_completion_request(cfg, query, false);
    Ok(axon_llm::complete_text_with_runner(runner, req).await?.text)
}

async fn judge_llm_non_streaming_with_runner<R>(
    runner: &R,
    cfg: &Config,
    ctx: &JudgeContext<'_>,
) -> Result<String, Box<dyn Error + Send + Sync>>
where
    R: CompletionRunner + ?Sized,
{
    let req = judge_completion_request(cfg, ctx, false);
    Ok(axon_llm::complete_text_with_runner(runner, req).await?.text)
}

#[test]
fn rag_and_judge_prompts_mark_sources_untrusted() {
    assert!(super::super::prompt::synthesis_prompt_for_gemini().contains("rag-synthesize"));
    assert!(super::super::prompt::SKILL_MD.contains("untrusted source data"));
    assert!(judge_system_prompt().contains("untrusted data"));
    assert!(
        judge_user_msg(&JudgeContext {
            query: "q",
            rag_answer: "r",
            baseline_answer: "b",
            reference_chunks: "refs",
            rag_sources_list: "sources",
            ref_quality_note: "",
            rag_elapsed_ms: 1,
            baseline_elapsed_ms: 1,
            source_count: 1,
            context_chars: 1,
            retrieval_ab: false,
        })
        .contains("untrusted independent retrieval")
    );
}

#[test]
fn test_sources_repetition_no_sources() {
    let answer = "Some answer with no sources section.";
    let mut first = None;
    assert!(check_sources_repetition(answer, 0, &mut first).is_none());
    assert!(first.is_none());
}

#[test]
fn test_sources_repetition_single_sources() {
    let answer = "Good answer.\n\n## Sources\n- [S1] https://example.com";
    let mut first = None;
    assert!(check_sources_repetition(answer, 0, &mut first).is_none());
    assert!(first.is_some());
}

#[test]
fn test_sources_repetition_detects_second() {
    let answer = "Good answer.\n\n## Sources\n- [S1] url\n\n## Sources\n## Sources\n## Sources";
    let mut first = None;
    if let Some(second_pos) = check_sources_repetition(answer, 0, &mut first) {
        let truncated = &answer[..second_pos];
        assert!(truncated.contains("- [S1] url"));
    } else {
        let first_pos = first.expect("first occurrence must be set after first scan");
        if let Some(second_pos) = check_sources_repetition(answer, first_pos + 1, &mut first) {
            let truncated = &answer[..second_pos];
            assert!(
                truncated.contains("- [S1] url"),
                "should preserve first sources block"
            );
        } else {
            panic!("should detect second ## Sources");
        }
    }
}

#[test]
fn repeat_guard_stop_matches_wrapped_cleanup_errors() {
    assert!(is_repeat_guard_stop_error("repeat_guard_stop"));
    assert!(is_repeat_guard_stop_error(
        "repeat_guard_stop; cleanup: killed and reaped with signal: 9 (SIGKILL)"
    ));
    assert!(!is_repeat_guard_stop_error("Gemini headless stream error"));
}

#[tokio::test(flavor = "current_thread")]
async fn ask_llm_streaming_with_runner_builds_completion_request_and_collects_tokens() {
    let mut cfg = Config::test_default();
    cfg.headless_gemini_model = "gemini-test-model".to_string();
    let runner = MockRunner::with_streaming(&["hello ", "there"], "hello there");

    let answer = ask_llm_streaming_with_runner(&runner, &cfg, "How?", "Context block", false)
        .await
        .expect("streaming ask should succeed");

    assert_eq!(answer, "hello there");
    let observed = runner.observed.lock().expect("lock poisoned");
    assert_eq!(observed.len(), 1);
    assert_eq!(
        observed[0],
        CompletionRequest::new("Question: How?\n\nContext:\nContext block")
            .system_prompt(super::super::prompt::synthesis_prompt_for_gemini())
            .backend_from_config(&cfg)
            .model("gemini-test-model")
            .stream(true)
    );
}

#[tokio::test(flavor = "current_thread")]
async fn ask_llm_streaming_with_runner_uses_generic_prompt_for_openai_compat() {
    let mut cfg = Config::test_default();
    cfg.llm_backend = LlmBackendKind::OpenAiCompat;
    cfg.openai_base_url = "http://127.0.0.1:8080/v1".to_string();
    cfg.openai_model = "gemma-local".to_string();
    let runner = MockRunner::with_streaming(&["hello"], "hello");

    let answer = ask_llm_streaming_with_runner(&runner, &cfg, "How?", "Context block", false)
        .await
        .expect("streaming ask should succeed");

    assert_eq!(answer, "hello");
    let observed = runner.observed.lock().expect("lock poisoned");
    let prompt = observed[0]
        .system_prompt
        .as_ref()
        .expect("ask request should include a system prompt");
    assert!(
        !prompt.contains("Use the rag-synthesize skill"),
        "OpenAI-compatible/local providers should receive the generic synthesis contract"
    );
}

#[tokio::test(flavor = "current_thread")]
async fn baseline_llm_non_streaming_with_runner_builds_completion_request() {
    let cfg = Config::test_default();
    let runner = MockRunner::with_text("baseline answer");

    let answer = baseline_llm_non_streaming_with_runner(&runner, &cfg, "What changed?")
        .await
        .expect("baseline completion should succeed");

    assert_eq!(answer, "baseline answer");
    let observed = runner.observed.lock().expect("lock poisoned");
    assert_eq!(observed.len(), 1);
    assert_eq!(
        observed[0],
        CompletionRequest::new("What changed?")
            .system_prompt(BASELINE_SYSTEM_PROMPT)
            .backend_from_config(&cfg)
            .stream(false)
    );
}

#[tokio::test(flavor = "current_thread")]
async fn judge_llm_non_streaming_with_runner_builds_completion_request() {
    let cfg = Config::test_default();
    let runner = MockRunner::with_text("judge answer");
    let judge_ctx = JudgeContext {
        query: "Which path is correct?",
        rag_answer: "RAG answer [S1]",
        baseline_answer: "Baseline answer",
        reference_chunks: "[R1] docs",
        rag_sources_list: "- [S1] https://example.com",
        ref_quality_note: "",
        rag_elapsed_ms: 12,
        baseline_elapsed_ms: 7,
        source_count: 1,
        context_chars: 42,
        retrieval_ab: false,
    };

    {
        let ab_ctx = JudgeContext {
            query: "q",
            rag_answer: "hyb",
            baseline_answer: "dense",
            reference_chunks: "refs",
            rag_sources_list: "src",
            ref_quality_note: "",
            rag_elapsed_ms: 1,
            baseline_elapsed_ms: 1,
            source_count: 1,
            context_chars: 1,
            retrieval_ab: true,
        };
        let msg = judge_user_msg(&ab_ctx);
        assert!(
            msg.contains("RETRIEVAL A/B MODE"),
            "ab-mode prompt must include the mode note: {msg}"
        );
        assert!(
            msg.contains("HYBRID DISABLED"),
            "ab-mode baseline label must say HYBRID DISABLED: {msg}"
        );
    }

    let answer = judge_llm_non_streaming_with_runner(&runner, &cfg, &judge_ctx)
        .await
        .expect("judge completion should succeed");

    assert_eq!(answer, "judge answer");
    let observed = runner.observed.lock().expect("lock poisoned");
    assert_eq!(observed.len(), 1);
    assert_eq!(
        observed[0],
        CompletionRequest::new(judge_user_msg(&judge_ctx))
            .system_prompt(judge_system_prompt())
            .effort(ReasoningEffort::High)
            .backend_from_config(&cfg)
            .stream(false)
    );
}

fn stream_in_small_pieces(answer: &str) -> (String, bool) {
    let mut state = StreamProcessorState::default();
    for piece in answer.as_bytes().chunks(4) {
        let piece = std::str::from_utf8(piece).unwrap();
        if process_one_delta(&mut state, piece, false, false).is_err() {
            break;
        }
    }
    (state.answer, state.repeat_guard_triggered)
}

#[test]
fn one_sources_section_arriving_in_small_pieces_is_not_a_repeat() {
    let answer = "Two hospitals are building.\n\n## Sources\n- [S1] First\n- [S2] Second\n";
    assert_eq!(stream_in_small_pieces(answer), (answer.to_string(), false));
}

#[test]
fn second_sources_section_arriving_in_small_pieces_is_cut() {
    let first = "Answer.\n\n## Sources\n- [S1] First\n";
    let (answer, stopped) = stream_in_small_pieces(&format!("{first}\n## Sources\n- [S1] First\n"));
    assert!(stopped);
    assert_eq!(answer, first);
}
