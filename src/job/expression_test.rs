use super::*;

use super::super::execute::StepOutcome;

fn empty_ctx() -> ExprContext<'static> {
    static EMPTY_MAP: std::sync::LazyLock<HashMap<String, String>> =
        std::sync::LazyLock::new(HashMap::new);
    static EMPTY_STEPS: std::sync::LazyLock<HashMap<String, HashMap<String, String>>> =
        std::sync::LazyLock::new(HashMap::new);
    static EMPTY_OUTCOMES: std::sync::LazyLock<HashMap<String, StepOutcome>> =
        std::sync::LazyLock::new(HashMap::new);
    static NULL_JSON: std::sync::LazyLock<serde_json::Value> =
        std::sync::LazyLock::new(|| serde_json::json!({}));

    ExprContext {
        env: &EMPTY_MAP,
        secrets: &EMPTY_MAP,
        step_outputs: &EMPTY_STEPS,
        step_outcomes: &EMPTY_OUTCOMES,
        context_data: &NULL_JSON,
        job_failed: false,
        job_cancelled: false,
        action_status: None,
        workspace_path: None,
    }
}

fn ctx_with_env(env: &HashMap<String, String>) -> ExprContext<'_> {
    static EMPTY_MAP: std::sync::LazyLock<HashMap<String, String>> =
        std::sync::LazyLock::new(HashMap::new);
    static EMPTY_STEPS: std::sync::LazyLock<HashMap<String, HashMap<String, String>>> =
        std::sync::LazyLock::new(HashMap::new);
    static EMPTY_OUTCOMES: std::sync::LazyLock<HashMap<String, StepOutcome>> =
        std::sync::LazyLock::new(HashMap::new);
    static NULL_JSON: std::sync::LazyLock<serde_json::Value> =
        std::sync::LazyLock::new(|| serde_json::json!({}));

    ExprContext {
        env,
        secrets: &EMPTY_MAP,
        step_outputs: &EMPTY_STEPS,
        step_outcomes: &EMPTY_OUTCOMES,
        context_data: &NULL_JSON,
        job_failed: false,
        job_cancelled: false,
        action_status: None,
        workspace_path: None,
    }
}

// ── evaluate_condition ──────────────────────────────────────────────

#[test]
fn condition_none_defaults_to_success() {
    let ctx = empty_ctx();
    assert!(evaluate_condition(None, &ctx).unwrap());
}

#[test]
fn condition_none_fails_when_job_failed() {
    let mut ctx = empty_ctx();
    ctx.job_failed = true;
    assert!(!evaluate_condition(None, &ctx).unwrap());
}

#[test]
fn condition_success() {
    let ctx = empty_ctx();
    assert!(evaluate_condition(Some("success()"), &ctx).unwrap());
}

#[test]
fn condition_success_false_when_failed() {
    let mut ctx = empty_ctx();
    ctx.job_failed = true;
    assert!(!evaluate_condition(Some("success()"), &ctx).unwrap());
}

#[test]
fn condition_failure() {
    let ctx = empty_ctx();
    assert!(!evaluate_condition(Some("failure()"), &ctx).unwrap());
}

#[test]
fn condition_failure_true_when_failed() {
    let mut ctx = empty_ctx();
    ctx.job_failed = true;
    assert!(evaluate_condition(Some("failure()"), &ctx).unwrap());
}

#[test]
fn condition_failure_false_when_failed_then_cancelled() {
    let mut ctx = empty_ctx();
    ctx.job_failed = true;
    ctx.job_cancelled = true;
    assert!(!evaluate_condition(Some("failure()"), &ctx).unwrap());
}

#[test]
fn condition_always() {
    let mut ctx = empty_ctx();
    assert!(evaluate_condition(Some("always()"), &ctx).unwrap());
    ctx.job_failed = true;
    assert!(evaluate_condition(Some("always()"), &ctx).unwrap());
    ctx.job_cancelled = true;
    assert!(evaluate_condition(Some("always()"), &ctx).unwrap());
}

#[test]
fn condition_cancelled() {
    let ctx = empty_ctx();
    assert!(!evaluate_condition(Some("cancelled()"), &ctx).unwrap());
}

#[test]
fn condition_cancelled_true_when_cancelled() {
    let mut ctx = empty_ctx();
    ctx.job_cancelled = true;
    assert!(evaluate_condition(Some("cancelled()"), &ctx).unwrap());
}

#[test]
fn condition_not_cancelled() {
    let ctx = empty_ctx();
    assert!(evaluate_condition(Some("!cancelled()"), &ctx).unwrap());
}

#[test]
fn action_status_decides_success_and_failure_over_the_job() {
    let mut ctx = empty_ctx();
    ctx.job_failed = true;
    ctx.action_status = Some(StepConclusion::Succeeded);
    assert!(evaluate_condition(Some("success()"), &ctx).unwrap());
    assert!(evaluate_condition(None, &ctx).unwrap());
    assert!(!evaluate_condition(Some("failure()"), &ctx).unwrap());

    ctx.job_failed = false;
    ctx.action_status = Some(StepConclusion::Failed);
    assert!(!evaluate_condition(Some("success()"), &ctx).unwrap());
    assert!(evaluate_condition(Some("failure()"), &ctx).unwrap());
}

#[test]
fn cancelled_action_is_neither_successful_nor_failed() {
    let mut ctx = empty_ctx();
    ctx.job_cancelled = true;
    ctx.action_status = Some(StepConclusion::Cancelled);

    assert!(!evaluate_condition(Some("success()"), &ctx).unwrap());
    assert!(!evaluate_condition(Some("failure()"), &ctx).unwrap());
    assert!(evaluate_condition(Some("cancelled()"), &ctx).unwrap());
}

// The official runner keeps a composite action's status apart from the job's, so
// a step that starts after a cancel the action survived still sees success().
#[test]
fn successful_action_in_a_cancelled_job_sees_both_success_and_cancelled() {
    let mut ctx = empty_ctx();
    ctx.job_cancelled = true;
    ctx.action_status = Some(StepConclusion::Succeeded);

    assert!(evaluate_condition(Some("success()"), &ctx).unwrap());
    assert!(evaluate_condition(Some("cancelled()"), &ctx).unwrap());
}

#[test]
fn action_step_condition_defaults_to_success() {
    assert_eq!(action_step_condition(None), "success()");
    assert_eq!(action_step_condition(Some("  ")), "success()");
}

#[test]
fn action_step_condition_requires_success_without_a_status_function() {
    assert_eq!(
        action_step_condition(Some("env.DEPLOY == 'true'")),
        "success() && (env.DEPLOY == 'true')"
    );
    assert_eq!(
        action_step_condition(Some("${{ inputs.verbose }}")),
        "success() && (inputs.verbose)"
    );
    assert_eq!(
        action_step_condition(Some("'failure()' == env.X")),
        "success() && ('failure()' == env.X)"
    );
}

#[test]
fn action_step_condition_keeps_a_status_function() {
    assert_eq!(action_step_condition(Some("always()")), "always()");
    assert_eq!(
        action_step_condition(Some("${{ failure() && env.X }}")),
        "failure() && env.X"
    );
    assert_eq!(action_step_condition(Some("!cancelled()")), "!cancelled()");
}

#[test]
fn condition_equality() {
    let mut env = HashMap::new();
    env.insert("GITHUB_EVENT_NAME".into(), "push".into());
    let ctx = ctx_with_env(&env);
    assert!(evaluate_condition(Some("github.event_name == 'push'"), &ctx).unwrap());
    assert!(!evaluate_condition(Some("github.event_name == 'pull_request'"), &ctx).unwrap());
}

#[test]
fn condition_and_or() {
    let mut env = HashMap::new();
    env.insert("GITHUB_REF".into(), "refs/heads/main".into());
    env.insert("GITHUB_EVENT_NAME".into(), "push".into());
    let ctx = ctx_with_env(&env);

    assert!(
        evaluate_condition(
            Some("github.ref == 'refs/heads/main' && github.event_name == 'push'"),
            &ctx,
        )
        .unwrap()
    );
    assert!(
        evaluate_condition(
            Some("github.ref == 'refs/heads/dev' || github.event_name == 'push'"),
            &ctx,
        )
        .unwrap()
    );
    assert!(
        !evaluate_condition(
            Some("github.ref == 'refs/heads/dev' && github.event_name == 'push'"),
            &ctx,
        )
        .unwrap()
    );
}

#[test]
fn condition_contains() {
    let mut env = HashMap::new();
    env.insert("GITHUB_REF".into(), "refs/tags/v1.0.0".into());
    let ctx = ctx_with_env(&env);

    assert!(evaluate_condition(Some("contains(github.ref, 'tags')"), &ctx).unwrap());
    assert!(!evaluate_condition(Some("contains(github.ref, 'heads')"), &ctx).unwrap());
}

#[test]
fn condition_starts_with() {
    let mut env = HashMap::new();
    env.insert("GITHUB_REF".into(), "refs/heads/main".into());
    let ctx = ctx_with_env(&env);

    assert!(evaluate_condition(Some("startsWith(github.ref, 'refs/heads/')"), &ctx,).unwrap());
}

#[test]
fn condition_ends_with() {
    let mut env = HashMap::new();
    env.insert("GITHUB_REF".into(), "refs/heads/release-v2".into());
    let ctx = ctx_with_env(&env);

    assert!(evaluate_condition(Some("endsWith(github.ref, '-v2')"), &ctx,).unwrap());
}

#[test]
fn condition_parse_error_is_an_error() {
    let ctx = empty_ctx();

    let result = evaluate_condition(Some("??? invalid"), &ctx);

    assert!(result.is_err());
}

#[test]
fn condition_eval_error_is_an_error() {
    let ctx = empty_ctx();

    let result = evaluate_condition(Some("noSuchFunction()"), &ctx);

    let error = result.unwrap_err().to_string();
    assert!(error.contains("noSuchFunction()"), "got: {error}");
}

// ── resolve_expression ──────────────────────────────────────────────

#[test]
fn resolve_github_repository() {
    let mut env = HashMap::new();
    env.insert("GITHUB_REPOSITORY".into(), "owner/repo".into());
    let ctx = ctx_with_env(&env);

    assert_eq!(
        resolve_expression("${{ github.repository }}", &ctx).unwrap(),
        "owner/repo"
    );
}

#[test]
fn resolve_input_with_default() {
    let mut env = HashMap::new();
    env.insert("INPUT_TOOLCHAIN".into(), "stable".into());
    let ctx = ctx_with_env(&env);

    assert_eq!(
        resolve_expression("${{ inputs.toolchain }}", &ctx).unwrap(),
        "stable"
    );
}

#[test]
fn resolve_input_with_hyphen() {
    // GitHub keeps hyphens in INPUT_* names and only turns spaces into underscores,
    // which is what build_action_inputs does — the lookup here has to agree.
    let mut env = HashMap::new();
    env.insert("INPUT_PNPM-DEST".into(), "/tmp/pnpm".into());
    let ctx = ctx_with_env(&env);

    assert_eq!(
        resolve_expression("${{ inputs.pnpm-dest }}", &ctx).unwrap(),
        "/tmp/pnpm"
    );
}

#[test]
fn resolve_input_with_space() {
    let mut env = HashMap::new();
    env.insert("INPUT_MY_INPUT".into(), "value".into());
    let ctx = ctx_with_env(&env);

    assert_eq!(
        resolve_expression("${{ inputs['my input'] }}", &ctx).unwrap(),
        "value"
    );
}

/// A reusable workflow's own inputs arrive in context data, not as INPUT_* env
/// vars — those only exist for an action's inputs.
#[test]
fn resolve_workflow_call_input_from_context_data() {
    let data = serde_json::json!({ "inputs": { "app-directory": "apps/mobile" } });
    let ctx = ctx_with_json(&data);

    assert_eq!(
        resolve_expression("${{ inputs.app-directory }}", &ctx).unwrap(),
        "apps/mobile"
    );
}

#[test]
fn resolve_workflow_call_input_of_other_types() {
    let data = serde_json::json!({ "inputs": { "count": 3, "enabled": true } });
    let ctx = ctx_with_json(&data);

    assert_eq!(
        resolve_expression("${{ inputs.count }}", &ctx).unwrap(),
        "3"
    );
    assert!(evaluate_condition(Some("inputs.enabled"), &ctx).unwrap());
}

/// An action's INPUT_* env var wins: inside a composite the action's own inputs
/// shadow whatever the calling workflow was given.
#[test]
fn action_input_env_beats_context_data() {
    let data = serde_json::json!({ "inputs": { "name": "from-workflow" } });
    let mut env = HashMap::new();
    env.insert("INPUT_NAME".into(), "from-action".into());

    let ctx = ExprContext {
        env: &env,
        context_data: &data,
        ..ctx_with_json(&data)
    };

    assert_eq!(
        resolve_expression("${{ inputs.name }}", &ctx).unwrap(),
        "from-action"
    );
}

/// Explicitly empty is not the same as absent, and must not fall through.
#[test]
fn empty_action_input_does_not_fall_back_to_context_data() {
    let data = serde_json::json!({ "inputs": { "name": "from-workflow" } });
    let mut env = HashMap::new();
    env.insert("INPUT_NAME".into(), String::new());

    let ctx = ExprContext {
        env: &env,
        context_data: &data,
        ..ctx_with_json(&data)
    };

    assert_eq!(resolve_expression("${{ inputs.name }}", &ctx).unwrap(), "");
}

#[test]
fn unknown_input_renders_empty() {
    let data = serde_json::json!({ "inputs": { "other": "x" } });
    let ctx = ctx_with_json(&data);

    assert_eq!(
        resolve_expression("${{ inputs.missing }}", &ctx).unwrap(),
        ""
    );
}

#[test]
fn resolve_plain_string_unchanged() {
    let ctx = empty_ctx();
    assert_eq!(resolve_expression("hello", &ctx).unwrap(), "hello");
}

#[test]
fn resolve_unparsable_expression_is_an_error() {
    let ctx = empty_ctx();

    let result = resolve_expression("${{ ??? }}", &ctx);

    assert!(result.is_err());
}

// ── resolve_template ────────────────────────────────────────────────

#[test]
fn template_simple_input() {
    let mut env = HashMap::new();
    env.insert("INPUT_TOOLCHAIN".into(), "stable".into());
    let ctx = ctx_with_env(&env);

    assert_eq!(
        resolve_template("rustup default ${{ inputs.toolchain }}", &ctx).unwrap(),
        "rustup default stable"
    );
}

#[test]
fn template_multiple_expressions() {
    let mut env = HashMap::new();
    env.insert("GITHUB_REPOSITORY".into(), "owner/repo".into());
    env.insert("GITHUB_SHA".into(), "abc123".into());
    let ctx = ctx_with_env(&env);

    assert_eq!(
        resolve_template("echo ${{ github.repository }} at ${{ github.sha }}", &ctx).unwrap(),
        "echo owner/repo at abc123"
    );
}

#[test]
fn template_env_context() {
    let mut env = HashMap::new();
    env.insert("FOO".into(), "bar".into());
    let ctx = ctx_with_env(&env);

    assert_eq!(
        resolve_template("echo ${{ env.FOO }}", &ctx).unwrap(),
        "echo bar"
    );
}

#[test]
fn template_string_literal() {
    let ctx = empty_ctx();
    assert_eq!(
        resolve_template("x=${{ 'hello' }}", &ctx).unwrap(),
        "x=hello"
    );
}

#[test]
fn template_complex_expression_resolved() {
    let mut env = HashMap::new();
    env.insert("INPUT_TOOLCHAIN".into(), "nightly".into());
    env.insert("INPUT_COMPONENTS".into(), "clippy".into());
    let ctx = ctx_with_env(&env);

    let result = resolve_template(
        "downgrade=${{contains(inputs.toolchain, 'nightly') && inputs.components && ' --allow-downgrade' || ''}}",
        &ctx,
    ).unwrap();
    assert_eq!(result, "downgrade= --allow-downgrade");
}

#[test]
fn template_complex_expression_false_branch() {
    let mut env = HashMap::new();
    env.insert("INPUT_TOOLCHAIN".into(), "stable".into());
    env.insert("INPUT_COMPONENTS".into(), "".into());
    let ctx = ctx_with_env(&env);

    let result = resolve_template(
        "downgrade=${{contains(inputs.toolchain, 'nightly') && ' --allow-downgrade' || ''}}",
        &ctx,
    )
    .unwrap();
    assert_eq!(result, "downgrade=");
}

#[test]
fn template_no_expressions_unchanged() {
    let ctx = empty_ctx();
    assert_eq!(
        resolve_template("echo hello world", &ctx).unwrap(),
        "echo hello world"
    );
}

#[test]
fn template_unclosed_expression() {
    let ctx = empty_ctx();
    assert_eq!(
        resolve_template("echo ${{ oops no close", &ctx).unwrap(),
        "echo ${{ oops no close"
    );
}

// ── secrets ─────────────────────────────────────────────────────────

#[test]
fn secrets_lookup() {
    let env = HashMap::new();
    let mut secrets = HashMap::new();
    secrets.insert("MY_TOKEN".into(), "s3cret".into());

    let empty_steps = HashMap::new();
    let null_json = serde_json::json!({});

    let empty_outcomes = HashMap::new();
    let ctx = ExprContext {
        env: &env,
        secrets: &secrets,
        step_outputs: &empty_steps,
        step_outcomes: &empty_outcomes,
        context_data: &null_json,
        job_failed: false,
        job_cancelled: false,
        action_status: None,
        workspace_path: None,
    };

    assert_eq!(
        resolve_expression("${{ secrets.MY_TOKEN }}", &ctx).unwrap(),
        "s3cret"
    );
}

#[test]
fn secrets_missing_is_null() {
    let ctx = empty_ctx();
    // Missing secret resolves to empty (Null → "")
    assert_eq!(resolve_expression("${{ secrets.NOPE }}", &ctx).unwrap(), "");
}

// ── steps ───────────────────────────────────────────────────────────

#[test]
fn steps_output_lookup() {
    let env = HashMap::new();
    let secrets = HashMap::new();
    let mut step_outputs = HashMap::new();
    step_outputs.insert(
        "build".into(),
        HashMap::from([("version".into(), "1.2.3".into())]),
    );
    let null_json = serde_json::json!({});

    let empty_outcomes = HashMap::new();
    let ctx = ExprContext {
        env: &env,
        secrets: &secrets,
        step_outputs: &step_outputs,
        step_outcomes: &empty_outcomes,
        context_data: &null_json,
        job_failed: false,
        job_cancelled: false,
        action_status: None,
        workspace_path: None,
    };

    assert_eq!(
        resolve_expression("${{ steps.build.outputs.version }}", &ctx).unwrap(),
        "1.2.3"
    );
}

#[test]
fn steps_output_missing() {
    let ctx = empty_ctx();
    assert_eq!(
        resolve_expression("${{ steps.build.outputs.version }}", &ctx).unwrap(),
        ""
    );
}

#[test]
fn steps_outcome_success() {
    let env = HashMap::new();
    let secrets = HashMap::new();
    let step_outputs = HashMap::new();
    let mut step_outcomes = HashMap::new();
    step_outcomes.insert(
        "build".into(),
        StepOutcome {
            outcome: "success".into(),
            conclusion: "success".into(),
        },
    );
    let null_json = serde_json::json!({});

    let ctx = ExprContext {
        env: &env,
        secrets: &secrets,
        step_outputs: &step_outputs,
        step_outcomes: &step_outcomes,
        context_data: &null_json,
        job_failed: false,
        job_cancelled: false,
        action_status: None,
        workspace_path: None,
    };

    assert_eq!(
        resolve_expression("${{ steps.build.outcome }}", &ctx).unwrap(),
        "success"
    );
    assert_eq!(
        resolve_expression("${{ steps.build.conclusion }}", &ctx).unwrap(),
        "success"
    );
}

#[test]
fn steps_outcome_with_continue_on_error() {
    // When continue-on-error absorbs a failure:
    // outcome = "failure" (raw result), conclusion = "success" (after absorption)
    let env = HashMap::new();
    let secrets = HashMap::new();
    let step_outputs = HashMap::new();
    let mut step_outcomes = HashMap::new();
    step_outcomes.insert(
        "flaky".into(),
        StepOutcome {
            outcome: "failure".into(),
            conclusion: "success".into(),
        },
    );
    let null_json = serde_json::json!({});

    let ctx = ExprContext {
        env: &env,
        secrets: &secrets,
        step_outputs: &step_outputs,
        step_outcomes: &step_outcomes,
        context_data: &null_json,
        job_failed: false,
        job_cancelled: false,
        action_status: None,
        workspace_path: None,
    };

    assert_eq!(
        resolve_expression("${{ steps.flaky.outcome }}", &ctx).unwrap(),
        "failure"
    );
    assert_eq!(
        resolve_expression("${{ steps.flaky.conclusion }}", &ctx).unwrap(),
        "success"
    );
    assert!(evaluate_condition(Some("steps.flaky.outcome == 'failure'"), &ctx,).unwrap());
}

#[test]
fn steps_outcome_missing_is_null() {
    let ctx = empty_ctx();
    assert_eq!(
        resolve_expression("${{ steps.nope.outcome }}", &ctx).unwrap(),
        ""
    );
}

// ── needs ───────────────────────────────────────────────────────────

#[test]
fn needs_output_lookup() {
    let env = HashMap::new();
    let secrets = HashMap::new();
    let empty_steps = HashMap::new();
    let context_data = serde_json::json!({
        "needs": {
            "setup": {
                "outputs": { "version": "3.0" },
                "result": "success"
            }
        }
    });

    let empty_outcomes = HashMap::new();
    let ctx = ExprContext {
        env: &env,
        secrets: &secrets,
        step_outputs: &empty_steps,
        step_outcomes: &empty_outcomes,
        context_data: &context_data,
        job_failed: false,
        job_cancelled: false,
        action_status: None,
        workspace_path: None,
    };

    assert_eq!(
        resolve_expression("${{ needs.setup.outputs.version }}", &ctx).unwrap(),
        "3.0"
    );
    assert_eq!(
        resolve_expression("${{ needs.setup.result }}", &ctx).unwrap(),
        "success"
    );
}

#[test]
fn needs_condition_check() {
    let env = HashMap::new();
    let secrets = HashMap::new();
    let empty_steps = HashMap::new();
    let context_data = serde_json::json!({
        "needs": {
            "build": { "result": "success" }
        }
    });

    let empty_outcomes = HashMap::new();
    let ctx = ExprContext {
        env: &env,
        secrets: &secrets,
        step_outputs: &empty_steps,
        step_outcomes: &empty_outcomes,
        context_data: &context_data,
        job_failed: false,
        job_cancelled: false,
        action_status: None,
        workspace_path: None,
    };

    assert!(evaluate_condition(Some("needs.build.result == 'success'"), &ctx,).unwrap());
}

// ── functions ───────────────────────────────────────────────────────

#[test]
fn format_function() {
    let ctx = empty_ctx();
    let result = parse_and_eval("format('Hello {0}, you are {1}!', 'World', 'great')", &ctx)
        .unwrap()
        .to_display();
    assert_eq!(result, "Hello World, you are great!");
}

#[test]
fn contains_case_insensitive() {
    let ctx = empty_ctx();
    assert!(
        parse_and_eval("contains('Hello World', 'hello')", &ctx)
            .unwrap()
            .is_truthy()
    );
}

// ── operators ───────────────────────────────────────────────────────

#[test]
fn number_comparison() {
    let ctx = empty_ctx();
    assert!(parse_and_eval("42 > 10", &ctx).unwrap().is_truthy());
    assert!(parse_and_eval("10 <= 10", &ctx).unwrap().is_truthy());
    assert!(!parse_and_eval("10 > 10", &ctx).unwrap().is_truthy());
}

#[test]
fn inequality() {
    let ctx = empty_ctx();
    assert!(parse_and_eval("'a' != 'b'", &ctx).unwrap().is_truthy());
    assert!(!parse_and_eval("'a' != 'A'", &ctx).unwrap().is_truthy());
}

#[test]
fn boolean_logic() {
    let ctx = empty_ctx();
    assert!(parse_and_eval("true && true", &ctx).unwrap().is_truthy());
    assert!(!parse_and_eval("true && false", &ctx).unwrap().is_truthy());
    assert!(parse_and_eval("false || true", &ctx).unwrap().is_truthy());
    assert!(!parse_and_eval("!true", &ctx).unwrap().is_truthy());
}

#[test]
fn null_is_falsy() {
    let ctx = empty_ctx();
    assert!(!parse_and_eval("null", &ctx).unwrap().is_truthy());
}

#[test]
fn empty_string_is_falsy() {
    let ctx = empty_ctx();
    assert!(!parse_and_eval("''", &ctx).unwrap().is_truthy());
}

#[test]
fn parentheses() {
    let ctx = empty_ctx();
    assert!(
        parse_and_eval("(true || false) && true", &ctx)
            .unwrap()
            .is_truthy()
    );
}

// ── hashFiles ──────────────────────────────────────────────────────

#[test]
fn hash_files_no_args_errors() {
    let ctx = empty_ctx();

    let result = parse_and_eval("hashFiles()", &ctx);

    assert!(result.is_err());
    assert!(result.unwrap_err().contains("requires at least 1 argument"));
}

#[test]
fn hash_files_no_workspace_errors() {
    let ctx = empty_ctx();

    let result = parse_and_eval("hashFiles('*.txt')", &ctx);

    assert!(result.is_err());
    assert!(result.unwrap_err().contains("GITHUB_WORKSPACE"));
}

#[test]
fn hash_files_no_matches_returns_empty() {
    let dir = tempfile::tempdir().unwrap();
    let mut env = HashMap::new();
    env.insert(
        "GITHUB_WORKSPACE".into(),
        dir.path().to_string_lossy().into(),
    );
    let ctx = ctx_with_env(&env);

    let result = parse_and_eval("hashFiles('*.nonexistent')", &ctx).unwrap();

    assert_eq!(result.to_display(), "");
}

#[test]
fn hash_files_single_file() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("hello.txt"), b"hello world").unwrap();

    let mut env = HashMap::new();
    env.insert(
        "GITHUB_WORKSPACE".into(),
        dir.path().to_string_lossy().into(),
    );
    let ctx = ctx_with_env(&env);

    let result = parse_and_eval("hashFiles('hello.txt')", &ctx)
        .unwrap()
        .to_display();

    assert_eq!(result.len(), 64); // SHA-256 hex is 64 chars
    assert_ne!(result, "");

    // Verify against known SHA-256 of "hello world"
    assert_eq!(
        result,
        "b94d27b9934d3e08a52e52d7da7dabfac484efe37a5380ee9088f7ace2efcde9"
    );
}

#[test]
fn hash_files_glob_pattern() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("a.txt"), b"aaa").unwrap();
    std::fs::write(dir.path().join("b.txt"), b"bbb").unwrap();
    std::fs::write(dir.path().join("c.json"), b"ccc").unwrap();

    let mut env = HashMap::new();
    env.insert(
        "GITHUB_WORKSPACE".into(),
        dir.path().to_string_lossy().into(),
    );
    let ctx = ctx_with_env(&env);

    let txt_hash = parse_and_eval("hashFiles('*.txt')", &ctx)
        .unwrap()
        .to_display();
    let json_hash = parse_and_eval("hashFiles('*.json')", &ctx)
        .unwrap()
        .to_display();
    let all_hash = parse_and_eval("hashFiles('*')", &ctx).unwrap().to_display();

    // txt and json patterns match different files → different hashes
    assert_ne!(txt_hash, json_hash);
    // All files together → yet another hash
    assert_ne!(all_hash, txt_hash);
    assert_ne!(all_hash, json_hash);
}

#[test]
fn hash_files_recursive_glob() {
    let dir = tempfile::tempdir().unwrap();
    let sub = dir.path().join("sub");
    std::fs::create_dir(&sub).unwrap();
    std::fs::write(dir.path().join("root.txt"), b"root").unwrap();
    std::fs::write(sub.join("nested.txt"), b"nested").unwrap();

    let mut env = HashMap::new();
    env.insert(
        "GITHUB_WORKSPACE".into(),
        dir.path().to_string_lossy().into(),
    );
    let ctx = ctx_with_env(&env);

    let root_only = parse_and_eval("hashFiles('*.txt')", &ctx)
        .unwrap()
        .to_display();
    let recursive = parse_and_eval("hashFiles('**/*.txt')", &ctx)
        .unwrap()
        .to_display();

    // root_only matches 1 file, recursive matches 2
    assert_ne!(root_only, recursive);
    assert_ne!(recursive, "");
}

#[test]
fn hash_files_multiple_patterns() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("package-lock.json"), b"lock").unwrap();
    std::fs::write(dir.path().join("Gemfile.lock"), b"gem").unwrap();

    let mut env = HashMap::new();
    env.insert(
        "GITHUB_WORKSPACE".into(),
        dir.path().to_string_lossy().into(),
    );
    let ctx = ctx_with_env(&env);

    let combined = parse_and_eval("hashFiles('package-lock.json', 'Gemfile.lock')", &ctx)
        .unwrap()
        .to_display();

    let single = parse_and_eval("hashFiles('package-lock.json')", &ctx)
        .unwrap()
        .to_display();

    assert_ne!(combined, "");
    assert_ne!(combined, single);
}

#[test]
fn hash_files_is_deterministic() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("a.txt"), b"content-a").unwrap();
    std::fs::write(dir.path().join("b.txt"), b"content-b").unwrap();

    let mut env = HashMap::new();
    env.insert(
        "GITHUB_WORKSPACE".into(),
        dir.path().to_string_lossy().into(),
    );
    let ctx = ctx_with_env(&env);

    let hash1 = parse_and_eval("hashFiles('*.txt')", &ctx)
        .unwrap()
        .to_display();
    let hash2 = parse_and_eval("hashFiles('*.txt')", &ctx)
        .unwrap()
        .to_display();

    assert_eq!(hash1, hash2);
}

#[test]
fn hash_files_content_change_changes_hash() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("data.txt");
    std::fs::write(&path, b"version1").unwrap();

    let mut env = HashMap::new();
    env.insert(
        "GITHUB_WORKSPACE".into(),
        dir.path().to_string_lossy().into(),
    );
    let ctx = ctx_with_env(&env);

    let hash1 = parse_and_eval("hashFiles('data.txt')", &ctx)
        .unwrap()
        .to_display();

    std::fs::write(&path, b"version2").unwrap();
    let hash2 = parse_and_eval("hashFiles('data.txt')", &ctx)
        .unwrap()
        .to_display();

    assert_ne!(hash1, hash2);
}

#[test]
fn hash_files_ignores_directories() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir(dir.path().join("subdir")).unwrap();
    std::fs::write(dir.path().join("file.txt"), b"data").unwrap();

    let mut env = HashMap::new();
    env.insert(
        "GITHUB_WORKSPACE".into(),
        dir.path().to_string_lossy().into(),
    );
    let ctx = ctx_with_env(&env);

    let result = parse_and_eval("hashFiles('*')", &ctx).unwrap().to_display();

    // Only file.txt should be hashed — the directory is skipped
    let file_only = parse_and_eval("hashFiles('file.txt')", &ctx)
        .unwrap()
        .to_display();
    assert_eq!(result, file_only);
}

#[test]
fn hash_files_deduplicates_across_patterns() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("data.txt"), b"data").unwrap();

    let mut env = HashMap::new();
    env.insert(
        "GITHUB_WORKSPACE".into(),
        dir.path().to_string_lossy().into(),
    );
    let ctx = ctx_with_env(&env);

    // Same file matched by two patterns should only be hashed once
    let once = parse_and_eval("hashFiles('data.txt')", &ctx)
        .unwrap()
        .to_display();
    let twice = parse_and_eval("hashFiles('data.txt', '*.txt')", &ctx)
        .unwrap()
        .to_display();

    assert_eq!(once, twice);
}

#[test]
fn hash_files_in_template() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("lock.json"), b"deps").unwrap();

    let mut env = HashMap::new();
    env.insert(
        "GITHUB_WORKSPACE".into(),
        dir.path().to_string_lossy().into(),
    );
    env.insert("RUNNER_OS".into(), "Linux".into());
    let ctx = ctx_with_env(&env);

    let result =
        resolve_template("key=${{ runner.os }}-${{ hashFiles('lock.json') }}", &ctx).unwrap();

    assert!(result.starts_with("key=Linux-"));
    assert_eq!(result.len(), "key=Linux-".len() + 64);
}

#[test]
fn hash_files_expression_arg() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("lock.json"), b"deps").unwrap();

    let mut env = HashMap::new();
    env.insert(
        "GITHUB_WORKSPACE".into(),
        dir.path().to_string_lossy().into(),
    );
    let ctx = ctx_with_env(&env);

    // hashFiles with a format() call as argument
    let result = parse_and_eval("hashFiles(format('{0}.json', 'lock'))", &ctx)
        .unwrap()
        .to_display();

    let direct = parse_and_eval("hashFiles('lock.json')", &ctx)
        .unwrap()
        .to_display();

    assert_eq!(result, direct);
}

#[test]
fn resolve_template_with_format_wrapping_hashfiles() {
    // GitHub wraps scripts containing ${{ }} into a format() call where braces
    // like {64} become {{64}} and single quotes become ''. The closing }} of
    // ${{ }} must not be confused with }} inside the expression string.
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("Cargo.toml"), b"[package]").unwrap();

    let mut env = HashMap::new();
    env.insert(
        "GITHUB_WORKSPACE".into(),
        dir.path().to_string_lossy().into(),
    );
    let ctx = ctx_with_env(&env);

    // This is what GitHub actually sends for:
    //   run: echo "${{ hashFiles('Cargo.toml') }}" | grep -qE '^[0-9a-f]{64}$'
    let template =
        "${{ format('echo \"{0}\" | grep -qE ''^[0-9a-f]{{64}}$''', hashFiles('Cargo.toml')) }}";
    let result = resolve_template(template, &ctx).unwrap();

    assert!(
        result.contains("| grep -qE"),
        "should contain the grep command, got: {result}"
    );
    assert!(
        !result.contains("${{"),
        "should not contain unresolved expression markers, got: {result}"
    );
}

#[test]
fn find_closing_braces_skips_braces_inside_strings() {
    use super::find_closing_braces;

    // Simple case: no strings
    assert_eq!(find_closing_braces("abc }}"), Some(4));

    // }} inside single-quoted string should be skipped
    assert_eq!(find_closing_braces("'}}' }}"), Some(5));

    // Escaped quote '' inside string
    assert_eq!(find_closing_braces("'a''b}}c' }}"), Some(10));

    // No closing braces
    assert_eq!(find_closing_braces("abc"), None);

    // The exact pattern from GitHub's format wrapping
    assert_eq!(
        find_closing_braces(" format('echo ''^[0-9a-f]{{64}}$''', hashFiles('x')) }}"),
        Some(53)
    );
}

// ── Wildcard ────────────────────────────────────────────────────────

fn ctx_with_json(data: &serde_json::Value) -> ExprContext<'_> {
    static EMPTY_MAP: std::sync::LazyLock<HashMap<String, String>> =
        std::sync::LazyLock::new(HashMap::new);
    static EMPTY_STEPS: std::sync::LazyLock<HashMap<String, HashMap<String, String>>> =
        std::sync::LazyLock::new(HashMap::new);
    static EMPTY_OUTCOMES: std::sync::LazyLock<HashMap<String, StepOutcome>> =
        std::sync::LazyLock::new(HashMap::new);

    ExprContext {
        env: &EMPTY_MAP,
        secrets: &EMPTY_MAP,
        step_outputs: &EMPTY_STEPS,
        step_outcomes: &EMPTY_OUTCOMES,
        context_data: data,
        job_failed: false,
        job_cancelled: false,
        action_status: None,
        workspace_path: None,
    }
}

#[test]
fn wildcard_needs_star_result() {
    let data = serde_json::json!({
        "needs": {
            "build": { "result": "success" },
            "test": { "result": "failure" },
            "lint": { "result": "success" }
        }
    });
    let ctx = ctx_with_json(&data);

    let result = parse_and_eval("needs.*.result", &ctx).unwrap();
    match &result {
        Value::Array(items) => {
            let mut strs: Vec<String> = items.iter().map(|v| v.to_display()).collect();
            strs.sort();
            assert_eq!(strs, vec!["failure", "success", "success"]);
        }
        _ => panic!("expected Array, got {result:?}"),
    }
}

#[test]
fn wildcard_needs_star_outputs_key() {
    let data = serde_json::json!({
        "needs": {
            "setup": { "outputs": { "version": "1.0" } },
            "config": { "outputs": { "version": "2.0" } }
        }
    });
    let ctx = ctx_with_json(&data);

    let result = parse_and_eval("needs.*.outputs.version", &ctx).unwrap();
    match &result {
        Value::Array(items) => {
            let mut strs: Vec<String> = items.iter().map(|v| v.to_display()).collect();
            strs.sort();
            assert_eq!(strs, vec!["1.0", "2.0"]);
        }
        _ => panic!("expected Array, got {result:?}"),
    }
}

// ── contains on arrays ──────────────────────────────────────────────

#[test]
fn contains_array_with_failure() {
    let data = serde_json::json!({
        "needs": {
            "build": { "result": "success" },
            "test": { "result": "failure" }
        }
    });
    let ctx = ctx_with_json(&data);

    assert!(
        parse_and_eval("contains(needs.*.result, 'failure')", &ctx)
            .unwrap()
            .is_truthy()
    );
}

#[test]
fn contains_array_without_failure() {
    let data = serde_json::json!({
        "needs": {
            "build": { "result": "success" },
            "test": { "result": "success" }
        }
    });
    let ctx = ctx_with_json(&data);

    assert!(
        !parse_and_eval("contains(needs.*.result, 'failure')", &ctx)
            .unwrap()
            .is_truthy()
    );
}

#[test]
fn contains_array_case_insensitive() {
    let data = serde_json::json!({
        "needs": {
            "build": { "result": "Success" }
        }
    });
    let ctx = ctx_with_json(&data);

    assert!(
        parse_and_eval("contains(needs.*.result, 'success')", &ctx)
            .unwrap()
            .is_truthy()
    );
}

// ── Bracket notation ────────────────────────────────────────────────

#[test]
fn bracket_notation_needs() {
    let data = serde_json::json!({
        "needs": {
            "my-job": { "result": "success" }
        }
    });
    let ctx = ctx_with_json(&data);

    assert_eq!(
        parse_and_eval("needs['my-job'].result", &ctx)
            .unwrap()
            .to_display(),
        "success"
    );
}

#[test]
fn bracket_notation_steps() {
    let env = HashMap::new();
    let secrets = HashMap::new();
    let mut step_outputs = HashMap::new();
    step_outputs.insert(
        "my-step".into(),
        HashMap::from([("key".into(), "value123".into())]),
    );
    let null_json = serde_json::json!({});
    let empty_outcomes = HashMap::new();

    let ctx = ExprContext {
        env: &env,
        secrets: &secrets,
        step_outputs: &step_outputs,
        step_outcomes: &empty_outcomes,
        context_data: &null_json,
        job_failed: false,
        job_cancelled: false,
        action_status: None,
        workspace_path: None,
    };

    assert_eq!(
        resolve_expression("${{ steps['my-step'].outputs.key }}", &ctx).unwrap(),
        "value123"
    );
}

#[test]
fn bracket_notation_matrix() {
    let data = serde_json::json!({
        "matrix": {
            "os": "ubuntu-latest"
        }
    });
    let ctx = ctx_with_json(&data);

    assert_eq!(
        parse_and_eval("matrix['os']", &ctx).unwrap().to_display(),
        "ubuntu-latest"
    );
}

#[test]
fn bracket_notation_numeric_index() {
    let data = serde_json::json!({
        "matrix": {
            "include": ["a", "b", "c"]
        }
    });
    let ctx = ctx_with_json(&data);

    assert_eq!(
        parse_and_eval("matrix.include[0]", &ctx)
            .unwrap()
            .to_display(),
        "a"
    );
    assert_eq!(
        parse_and_eval("matrix.include[2]", &ctx)
            .unwrap()
            .to_display(),
        "c"
    );
}

// ── Case-insensitive functions ──────────────────────────────────────

#[test]
fn function_tojson_lowercase() {
    let ctx = empty_ctx();
    let result = parse_and_eval("toJson('hello')", &ctx)
        .unwrap()
        .to_display();
    assert_eq!(result, "\"hello\"");
}

#[test]
fn function_contains_uppercase() {
    let ctx = empty_ctx();
    assert!(
        parse_and_eval("CONTAINS('Hello World', 'hello')", &ctx)
            .unwrap()
            .is_truthy()
    );
}

#[test]
fn function_startswith_mixed_case() {
    let ctx = empty_ctx();
    assert!(
        parse_and_eval("startswith('Hello', 'hel')", &ctx)
            .unwrap()
            .is_truthy()
    );
}

#[test]
fn function_endswith_mixed_case() {
    let ctx = empty_ctx();
    assert!(
        parse_and_eval("EndsWith('Hello', 'llo')", &ctx)
            .unwrap()
            .is_truthy()
    );
}

// ── toJSON on objects/arrays ────────────────────────────────────────

#[test]
fn tojson_object() {
    let data = serde_json::json!({
        "needs": {
            "build": { "result": "success" }
        }
    });
    let ctx = ctx_with_json(&data);

    let result = parse_and_eval("toJSON(needs.build)", &ctx)
        .unwrap()
        .to_display();
    let parsed: serde_json::Value = serde_json::from_str(&result).unwrap();
    assert_eq!(parsed["result"], "success");
}

#[test]
fn tojson_array() {
    let data = serde_json::json!({
        "needs": {
            "a": { "result": "success" },
            "b": { "result": "failure" }
        }
    });
    let ctx = ctx_with_json(&data);

    let result = parse_and_eval("toJSON(needs.*.result)", &ctx)
        .unwrap()
        .to_display();
    let parsed: serde_json::Value = serde_json::from_str(&result).unwrap();
    assert!(parsed.is_array());
}

#[test]
fn tojson_writes_whole_numbers_without_fraction() {
    let ctx = empty_ctx();

    assert_eq!(
        parse_and_eval("toJSON(fromJSON('[3, 1.5]'))", &ctx)
            .unwrap()
            .to_display()
            .replace([' ', '\n'], ""),
        "[3,1.5]"
    );
}

// ── join on arrays ──────────────────────────────────────────────────

#[test]
fn join_array_value() {
    let data = serde_json::json!({
        "needs": {
            "a": { "result": "success" },
            "b": { "result": "failure" }
        }
    });
    let ctx = ctx_with_json(&data);

    let result = parse_and_eval("join(needs.*.result, ', ')", &ctx)
        .unwrap()
        .to_display();
    // Order depends on JSON map iteration
    assert!(result.contains("success"));
    assert!(result.contains("failure"));
    assert!(result.contains(", "));
}

#[test]
fn join_array_default_separator() {
    let data = serde_json::json!({
        "needs": {
            "a": { "result": "x" },
            "b": { "result": "y" }
        }
    });
    let ctx = ctx_with_json(&data);

    let result = parse_and_eval("join(needs.*.result)", &ctx)
        .unwrap()
        .to_display();
    assert!(result.contains(","));
}

// ── Hex / scientific numbers ────────────────────────────────────────

#[test]
fn hex_number_literal() {
    let ctx = empty_ctx();
    assert!(parse_and_eval("0xFF == 255", &ctx).unwrap().is_truthy());
}

#[test]
fn hex_number_uppercase() {
    let ctx = empty_ctx();
    assert!(parse_and_eval("0XA0 == 160", &ctx).unwrap().is_truthy());
}

#[test]
fn scientific_notation() {
    let ctx = empty_ctx();
    assert!(parse_and_eval("1e3 == 1000", &ctx).unwrap().is_truthy());
}

#[test]
fn scientific_notation_negative_exponent() {
    let ctx = empty_ctx();
    // 5e-1 = 0.5
    assert!(parse_and_eval("5e-1 == 0.5", &ctx).unwrap().is_truthy());
}

#[test]
fn scientific_notation_positive_sign() {
    let ctx = empty_ctx();
    assert!(parse_and_eval("1E+2 == 100", &ctx).unwrap().is_truthy());
}

// ── vars context ────────────────────────────────────────────────────

#[test]
fn vars_lookup() {
    let data = serde_json::json!({
        "vars": {
            "MY_VAR": "hello"
        }
    });
    let ctx = ctx_with_json(&data);

    assert_eq!(
        parse_and_eval("vars.MY_VAR", &ctx).unwrap().to_display(),
        "hello"
    );
}

#[test]
fn vars_missing_is_null() {
    let ctx = empty_ctx();
    assert_eq!(parse_and_eval("vars.NOPE", &ctx).unwrap().to_display(), "");
}

#[test]
fn vars_bracket_notation() {
    let data = serde_json::json!({
        "vars": {
            "my-var": "world"
        }
    });
    let ctx = ctx_with_json(&data);

    assert_eq!(
        parse_and_eval("vars['my-var']", &ctx).unwrap().to_display(),
        "world"
    );
}

fn tojson_of(expression: &str, ctx: &ExprContext) -> serde_json::Value {
    let text = parse_and_eval(expression, ctx).unwrap().to_display();
    serde_json::from_str(&text).unwrap()
}

#[test]
fn bare_vars_is_every_variable() {
    let data = serde_json::json!({ "vars": { "REGION": "eu", "STAGE": "prod" } });
    let ctx = ctx_with_json(&data);

    let vars = tojson_of("toJSON(vars)", &ctx);

    assert_eq!(vars, serde_json::json!({ "REGION": "eu", "STAGE": "prod" }));
}

#[test]
fn bare_vars_without_variables_is_empty_object() {
    let ctx = empty_ctx();

    assert_eq!(tojson_of("toJSON(vars)", &ctx), serde_json::json!({}));
}

#[test]
fn vars_lookup_ignores_case() {
    let data = serde_json::json!({ "vars": { "MY_VAR": "hello" } });
    let ctx = ctx_with_json(&data);

    assert_eq!(
        parse_and_eval("vars.my_var", &ctx).unwrap().to_display(),
        "hello"
    );
}

#[test]
fn bare_env_is_every_variable() {
    let env = HashMap::from([
        ("B".to_string(), "2".to_string()),
        ("A".to_string(), "1".to_string()),
    ]);
    let ctx = ctx_with_env(&env);

    let text = parse_and_eval("toJSON(env)", &ctx).unwrap().to_display();

    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&text).unwrap(),
        serde_json::json!({ "A": "1", "B": "2" })
    );
    assert!(text.find("\"A\"") < text.find("\"B\""), "keys are sorted");
}

#[test]
fn env_key_below_a_string_is_null() {
    let env = HashMap::from([("A".to_string(), "1".to_string())]);
    let ctx = ctx_with_env(&env);

    assert_eq!(parse_and_eval("env.A.B", &ctx).unwrap(), Value::Null);
}

#[test]
fn bare_secrets_is_every_secret() {
    let secrets = HashMap::from([("GITHUB_TOKEN".to_string(), "t0k".to_string())]);
    let ctx = ExprContext {
        secrets: &secrets,
        ..empty_ctx()
    };

    assert_eq!(
        tojson_of("toJSON(secrets)", &ctx),
        serde_json::json!({ "GITHUB_TOKEN": "t0k" })
    );
    assert_eq!(
        parse_and_eval("secrets.GITHUB_TOKEN", &ctx)
            .unwrap()
            .to_display(),
        "t0k"
    );
}

#[test]
fn bare_inputs_is_every_workflow_input() {
    let data = serde_json::json!({ "inputs": { "app-directory": "apps/mobile", "count": 3 } });
    let ctx = ctx_with_json(&data);

    assert_eq!(
        tojson_of("toJSON(inputs)", &ctx),
        serde_json::json!({ "app-directory": "apps/mobile", "count": 3 })
    );
}

#[test]
fn bare_inputs_lets_action_inputs_shadow_workflow_inputs() {
    let data = serde_json::json!({ "inputs": { "name": "from-workflow", "other": "x" } });
    let env = HashMap::from([
        ("INPUT_NAME".to_string(), "from-action".to_string()),
        ("INPUT_TOKEN".to_string(), "abc".to_string()),
        ("PATH".to_string(), "/bin".to_string()),
    ]);
    let ctx = ExprContext {
        env: &env,
        ..ctx_with_json(&data)
    };

    assert_eq!(
        tojson_of("toJSON(inputs)", &ctx),
        serde_json::json!({ "name": "from-action", "other": "x", "token": "abc" })
    );
}

// ── Value::Array / Object truthiness ────────────────────────────────

#[test]
fn array_is_truthy() {
    let data = serde_json::json!({
        "needs": {
            "a": { "result": "success" }
        }
    });
    let ctx = ctx_with_json(&data);

    assert!(parse_and_eval("needs.*.result", &ctx).unwrap().is_truthy());
}

#[test]
fn empty_array_is_truthy() {
    // Even an empty array is truthy in GitHub Actions
    let val = Value::Array(vec![]);
    assert!(val.is_truthy());
}

// ── Full workflow expression patterns ───────────────────────────────

#[test]
fn workflow_pattern_any_job_failed() {
    let data = serde_json::json!({
        "needs": {
            "build": { "result": "success" },
            "test": { "result": "failure" },
            "lint": { "result": "success" }
        }
    });
    let ctx = ctx_with_json(&data);

    assert!(
        parse_and_eval("contains(needs.*.result, 'failure')", &ctx)
            .unwrap()
            .is_truthy()
    );
}

#[test]
fn workflow_pattern_all_jobs_succeeded() {
    let data = serde_json::json!({
        "needs": {
            "build": { "result": "success" },
            "test": { "result": "success" }
        }
    });
    let ctx = ctx_with_json(&data);

    assert!(
        parse_and_eval("!contains(needs.*.result, 'failure')", &ctx)
            .unwrap()
            .is_truthy()
    );
}

#[test]
fn workflow_pattern_needs_bracket_and_wildcard() {
    let data = serde_json::json!({
        "needs": {
            "my-job": {
                "result": "success",
                "outputs": { "version": "3.0" }
            }
        }
    });
    let ctx = ctx_with_json(&data);

    assert_eq!(
        parse_and_eval("needs['my-job'].result", &ctx)
            .unwrap()
            .to_display(),
        "success"
    );
    assert_eq!(
        parse_and_eval("needs['my-job'].outputs.version", &ctx)
            .unwrap()
            .to_display(),
        "3.0"
    );
}

#[test]
fn workflow_pattern_condition_with_wildcard() {
    let data = serde_json::json!({
        "needs": {
            "build": { "result": "success" },
            "test": { "result": "failure" }
        }
    });

    let env = HashMap::new();
    let secrets = HashMap::new();
    let step_outputs = HashMap::new();
    let empty_outcomes = HashMap::new();
    let ctx = ExprContext {
        env: &env,
        secrets: &secrets,
        step_outputs: &step_outputs,
        step_outcomes: &empty_outcomes,
        context_data: &data,
        job_failed: false,
        job_cancelled: false,
        action_status: None,
        workspace_path: None,
    };

    assert!(
        evaluate_condition(
            Some("always() && contains(needs.*.result, 'failure')"),
            &ctx,
        )
        .unwrap()
    );
}

// ── job context ─────────────────────────────────────────────────────

#[test]
fn job_status_lookup() {
    let data = serde_json::json!({
        "job": {
            "status": "success"
        }
    });
    let ctx = ctx_with_json(&data);

    assert_eq!(
        parse_and_eval("job.status", &ctx).unwrap().to_display(),
        "success"
    );
}

#[test]
fn job_status_failure() {
    let data = serde_json::json!({
        "job": {
            "status": "failure"
        }
    });
    let ctx = ctx_with_json(&data);

    assert!(evaluate_condition(Some("job.status == 'failure'"), &ctx,).unwrap());
}

#[test]
fn job_container_id() {
    let data = serde_json::json!({
        "job": {
            "status": "success",
            "container": {
                "id": "abc123def456",
                "network": "chimera-net"
            }
        }
    });
    let ctx = ctx_with_json(&data);

    assert_eq!(
        parse_and_eval("job.container.id", &ctx)
            .unwrap()
            .to_display(),
        "abc123def456"
    );
    assert_eq!(
        parse_and_eval("job.container.network", &ctx)
            .unwrap()
            .to_display(),
        "chimera-net"
    );
}

#[test]
fn job_services_port() {
    let data = serde_json::json!({
        "job": {
            "status": "success",
            "services": {
                "redis": {
                    "id": "redis-container-id",
                    "network": "chimera-net",
                    "ports": {
                        "6379": "6379"
                    }
                }
            }
        }
    });
    let ctx = ctx_with_json(&data);

    assert_eq!(
        parse_and_eval("job.services.redis.id", &ctx)
            .unwrap()
            .to_display(),
        "redis-container-id"
    );
    assert_eq!(
        parse_and_eval("job.services.redis.ports['6379']", &ctx)
            .unwrap()
            .to_display(),
        "6379"
    );
}

#[test]
fn job_services_port_numeric_bracket() {
    let data = serde_json::json!({
        "job": {
            "status": "success",
            "services": {
                "postgres": {
                    "id": "pg-id",
                    "ports": { "5432": "5432" }
                }
            }
        }
    });
    let ctx = ctx_with_json(&data);

    // Numeric bracket access should also work as JSON keys are strings
    assert_eq!(
        resolve_expression("${{ job.services.postgres.ports['5432'] }}", &ctx).unwrap(),
        "5432"
    );
}

#[test]
fn hash_files_ignores_files_outside_the_workspace() {
    let root = tempfile::tempdir().unwrap();
    let workspace = root.path().join("workspace");
    std::fs::create_dir(&workspace).unwrap();
    std::fs::write(root.path().join("outside.txt"), b"secret").unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink(root.path().join("outside.txt"), workspace.join("link.txt"))
        .unwrap();

    let mut env = HashMap::new();
    env.insert(
        "GITHUB_WORKSPACE".into(),
        workspace.to_string_lossy().into(),
    );
    let ctx = ctx_with_env(&env);

    let via_parent = parse_and_eval("hashFiles('../outside.txt')", &ctx)
        .unwrap()
        .to_display();
    let via_symlink = parse_and_eval("hashFiles('link.txt')", &ctx)
        .unwrap()
        .to_display();

    assert_eq!(via_parent, "");
    assert_eq!(via_symlink, "");
}

#[test]
fn resolve_template_map_resolves_each_value_once() {
    let env = HashMap::from([
        ("BASE".to_string(), "dist".to_string()),
        ("RAW".to_string(), "${{ env.BASE }}".to_string()),
    ]);
    let values = HashMap::from([
        ("path".to_string(), "${{ env.BASE }}/out".to_string()),
        ("raw".to_string(), "${{ env.RAW }}".to_string()),
    ]);

    let resolved = resolve_template_map(&values, &ctx_with_env(&env)).unwrap();

    assert_eq!(resolved["path"], "dist/out");
    assert_eq!(resolved["raw"], "${{ env.BASE }}");
}

// ── property access on computed values ─────────────────────────────

fn ctx_with_output<'a>(
    step_outputs: &'a HashMap<String, HashMap<String, String>>,
) -> ExprContext<'a> {
    ExprContext {
        step_outputs,
        ..empty_ctx()
    }
}

fn org_outputs(config: &str) -> HashMap<String, HashMap<String, String>> {
    HashMap::from([(
        "org".to_string(),
        HashMap::from([("config".to_string(), config.to_string())]),
    )])
}

const ORG_CONFIG: &str = r#"{
    "firebase": { "apiKey": "key-123", "projectId": "proj" },
    "regions": ["eu", "us"],
    "apps": [
        { "name": "web", "port": 80 },
        { "name": "api", "port": 8080 },
        { "label": "no-name" }
    ]
}"#;

#[test]
fn dot_access_after_fromjson() {
    let outputs = org_outputs(ORG_CONFIG);
    let ctx = ctx_with_output(&outputs);

    let resolved = resolve_template(
        "${{ fromJSON(steps.org.outputs.config).firebase.apiKey }}",
        &ctx,
    );

    assert_eq!(resolved.unwrap(), "key-123");
}

#[test]
fn bracket_access_after_fromjson() {
    let outputs = org_outputs(ORG_CONFIG);
    let ctx = ctx_with_output(&outputs);

    let resolved = resolve_template(
        "${{ fromJSON(steps.org.outputs.config)['firebase'].projectId }}",
        &ctx,
    );

    assert_eq!(resolved.unwrap(), "proj");
}

#[test]
fn index_access_after_fromjson() {
    let outputs = org_outputs(ORG_CONFIG);
    let ctx = ctx_with_output(&outputs);

    let resolved = resolve_template("${{ fromJSON(steps.org.outputs.config).regions[1] }}", &ctx);

    assert_eq!(resolved.unwrap(), "us");
}

#[test]
fn wildcard_after_fromjson_keeps_only_items_with_the_key() {
    let outputs = org_outputs(ORG_CONFIG);
    let ctx = ctx_with_output(&outputs);

    let result = parse_and_eval("fromJSON(steps.org.outputs.config).apps.*.name", &ctx).unwrap();

    assert_eq!(result.to_display(), r#"["web","api"]"#);
}

#[test]
fn wildcard_after_wildcard_flattens() {
    let ctx = empty_ctx();

    let result = parse_and_eval("fromJSON('[[1, 2], [3]]').*.*", &ctx).unwrap();

    assert_eq!(result.to_display(), "[1,2,3]");
}

#[test]
fn keys_after_fromjson_are_case_insensitive() {
    let outputs = org_outputs(ORG_CONFIG);
    let ctx = ctx_with_output(&outputs);

    let resolved = resolve_template(
        "${{ fromJSON(steps.org.outputs.config).FIREBASE.apikey }}",
        &ctx,
    );

    assert_eq!(resolved.unwrap(), "key-123");
}

#[test]
fn missing_key_after_fromjson_is_null() {
    let outputs = org_outputs(ORG_CONFIG);
    let ctx = ctx_with_output(&outputs);

    let result = parse_and_eval("fromJSON(steps.org.outputs.config).nope.deeper", &ctx).unwrap();

    assert_eq!(result, Value::Null);
}

#[test]
fn out_of_range_index_after_fromjson_is_null() {
    let outputs = org_outputs(ORG_CONFIG);
    let ctx = ctx_with_output(&outputs);

    let result = parse_and_eval("fromJSON(steps.org.outputs.config).regions[5]", &ctx).unwrap();

    assert_eq!(result, Value::Null);
}

#[test]
fn nested_call_on_member_access() {
    let outputs = org_outputs(ORG_CONFIG);
    let ctx = ctx_with_output(&outputs);

    let resolved = resolve_template(
        "${{ toJSON(fromJSON(steps.org.outputs.config).firebase) }}",
        &ctx,
    )
    .unwrap();

    let parsed: serde_json::Value = serde_json::from_str(&resolved).unwrap();
    assert_eq!(
        parsed,
        serde_json::json!({ "apiKey": "key-123", "projectId": "proj" })
    );
}

#[test]
fn member_access_inside_a_comparison() {
    let outputs = org_outputs(ORG_CONFIG);
    let ctx = ctx_with_output(&outputs);

    let holds = evaluate_condition(
        Some("fromJSON(steps.org.outputs.config).apps[1].port == 8080"),
        &ctx,
    );

    assert!(holds.unwrap());
}

#[test]
fn member_access_on_a_parenthesized_expression() {
    let outputs = org_outputs(ORG_CONFIG);
    let ctx = ctx_with_output(&outputs);

    let resolved = resolve_template(
        "${{ (fromJSON(steps.org.outputs.config)).firebase.apiKey }}",
        &ctx,
    );

    assert_eq!(resolved.unwrap(), "key-123");
}

#[test]
fn member_access_with_an_expression_key() {
    let outputs = org_outputs(ORG_CONFIG);
    let mut env = HashMap::new();
    env.insert("SECTION".into(), "firebase".into());
    let ctx = ExprContext {
        env: &env,
        ..ctx_with_output(&outputs)
    };

    let resolved = resolve_template(
        "${{ fromJSON(steps.org.outputs.config)[env.SECTION].apiKey }}",
        &ctx,
    );

    assert_eq!(resolved.unwrap(), "key-123");
}

#[test]
fn context_keys_are_case_insensitive() {
    let data = serde_json::json!({ "needs": { "setup": { "outputs": { "Version": "1.0" } } } });
    let ctx = ctx_with_json(&data);

    let result = parse_and_eval("needs.setup.outputs.version", &ctx).unwrap();

    assert_eq!(result.to_display(), "1.0");
}

#[test]
fn trailing_dot_after_call_is_an_error() {
    let ctx = empty_ctx();

    let result = parse_and_eval("fromJSON('{}').", &ctx);

    assert!(result.is_err());
}

#[test]
fn fromjson_of_invalid_json_is_an_error() {
    let ctx = empty_ctx();

    let result = resolve_template("${{ fromJSON('not json') }}", &ctx);

    assert!(result.is_err());
}

#[test]
fn fromjson_of_missing_output_is_an_error() {
    let outputs = HashMap::new();
    let ctx = ctx_with_output(&outputs);

    let result = resolve_template(
        "${{ fromJSON(steps.org.outputs.config).firebase.apiKey }}",
        &ctx,
    );

    assert!(result.is_err());
}

// ── failed expressions ─────────────────────────────────────────────

#[test]
fn template_with_a_failed_expression_is_an_error() {
    let ctx = empty_ctx();

    let result = resolve_template("before ${{ fromJSON(x).a. }} after", &ctx);

    let error = result.unwrap_err().to_string();
    assert!(error.contains("fromJSON(x).a."), "got: {error}");
}

#[test]
fn template_map_with_a_failed_value_is_an_error() {
    let ctx = empty_ctx();
    let values = HashMap::from([
        ("ok".to_string(), "fine".to_string()),
        ("bad".to_string(), "${{ ??? }}".to_string()),
    ]);

    let result = resolve_template_map(&values, &ctx);

    assert!(result.is_err());
}
