use std::fs;

#[test]
fn architecture_docs_delegate_volatile_workspace_facts_to_cargo_manifest() {
    let crate_structure = fs::read_to_string("docs/architecture/crate-structure.md").unwrap();
    let repo_structure = fs::read_to_string("docs/architecture/repo-structure.md").unwrap();
    assert!(crate_structure.contains("[`Cargo.toml`](../../Cargo.toml)"));
    assert!(!crate_structure.contains("currently 7."));
    for stale_fact in ["23-crate", "23 crates", "~60 scripts", "pins 1.96.0"] {
        assert!(
            !repo_structure.contains(stale_fact),
            "repository structure must not duplicate volatile fact {stale_fact:?}"
        );
    }
}

#[test]
fn recipe_guide_matches_local_and_external_qdrant_recipes() {
    let guide = fs::read_to_string("docs/development/repo/recipes.md").unwrap();
    assert!(guide.contains(
        "| `just services-up` | Start self-contained local infrastructure (Qdrant, TEI, Chrome) |"
    ));
    assert!(
        guide
            .contains("| `just services-up-external-qdrant` | Start TEI + Chrome with external Qdrant; requires `AXON_EXTERNAL_QDRANT_URL` |")
    );
    assert!(!guide.contains("services-up deliberately skips axon-qdrant"));
    assert!(!guide.contains("just services-up # start local infra (TEI + Chrome; NOT Qdrant)"));
}

#[test]
fn retrieval_full_document_port_has_no_concrete_qdrant_dependency() {
    let boundary = fs::read_to_string("crates/axon-retrieval/src/retrieve.rs").unwrap();
    assert!(!boundary.contains("QdrantVectorStore"));
    assert!(!boundary.contains("axon_vectors"));
}
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
#[cfg(unix)]
use std::process::Output;
use std::time::{SystemTime, UNIX_EPOCH};

struct TestTempDir(PathBuf);

impl TestTempDir {
    fn new(label: &str) -> Self {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system clock follows the Unix epoch")
            .as_nanos();
        let path =
            std::env::temp_dir().join(format!("axon-{label}-{}-{nonce}", std::process::id()));
        fs::create_dir(&path).expect("create temporary test directory");
        Self(path)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TestTempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn repo_root() -> PathBuf {
    std::env::var_os("CARGO_MANIFEST_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| std::env::current_dir().expect("resolve repository root"))
}

#[test]
fn release_checkout_sparse_paths_are_valid_when_checkout_blocks_define_sparse_checkout() {
    let workflow = include_str!("../.github/workflows/release.yml");
    let blocks = checkout_sparse_blocks(workflow);
    assert_eq!(
        blocks.len(),
        1,
        "only the web-assets job may use sparse checkout"
    );
    let paths = parse_sparse_checkout_paths(&blocks[0]);
    for required in ["apps/web", "assets"] {
        assert!(paths.iter().any(|path| path == required));
    }
    for job_name in ["axon-linux", "axon-windows"] {
        let job = workflow_job_block(workflow, job_name);
        assert!(job.contains("uses: actions/checkout@93cb6efe18208431cddfb8368fd83d5badbf9bfd"));
        assert!(
            !job.contains("sparse-checkout:"),
            "{job_name} compiles the full workspace and must use a full checkout"
        );
    }
}

#[test]
fn native_release_requires_signed_linux_artifact_before_publication() {
    let workflow = include_str!("../.github/workflows/release.yml");
    let signing = workflow_job_block(workflow, "sign-linux");
    let publish = workflow_job_block(workflow, "publish");

    assert!(
        signing.contains("SIGNING_KEY is required"),
        "native Linux releases must fail closed when signing material is missing"
    );
    assert!(
        signing.contains("dist/axon-linux-x86_64.tar.gz.minisig"),
        "the isolated signing job must produce the detached signature"
    );
    assert!(
        publish.contains("dist/axon-linux-x86_64.tar.gz.minisig"),
        "publication must require and upload the detached signature"
    );
    assert!(
        !publish.contains("Attach signature to release (when present)"),
        "publication must not treat release authenticity as optional"
    );
}

#[test]
fn windows_build_runs_secure_artifact_cleanup_journal_tests() {
    let workflow = include_str!("../.github/workflows/ci.yml");
    let windows = workflow_job_block(workflow, "windows-build");
    assert!(windows.contains("Test Windows secure artifact cleanup journal"));
    assert!(windows.contains(
        "cargo test --release --locked -p axon-services artifact_cleanup_journal --no-fail-fast"
    ));
    assert!(windows.contains("Test Windows Qdrant bulk-load journal"));
    assert!(windows.contains(
        "cargo test --release --locked -p axon-vectors qdrant::bulk_load::tests --no-fail-fast"
    ));
}

#[test]
fn workspace_nextest_is_the_single_owner_of_cli_and_git_test_coverage() {
    let workflow = include_str!("../.github/workflows/ci.yml");
    let test_job = active_workflow_content(workflow_job_block(workflow, "test"));

    assert!(test_job.contains("cargo nextest run --workspace --locked --features test-helpers"));
    for retired in [
        "cargo test ignored cli infra tests",
        "cargo test github integration (clone + cleanup regression)",
        "cargo test --locked cli_",
        "github_integration_ --ignored",
    ] {
        assert!(
            !test_job.contains(retired),
            "retired zero-test selector must not masquerade as coverage: {retired}"
        );
    }

    let git_tests = include_str!("../crates/axon-adapters/src/git/acquire_tests.rs");
    assert!(
        !git_tests.contains("#[ignore"),
        "canonical Git tests must run in the workspace nextest lane"
    );
    for canonical in [
        "clone_argv_is_shallow_no_prompt_terminated",
        "clone_argv_terminates_flag_shaped_urls",
        "clone_argv_pins_validated_dns_and_disables_redirects",
        "clone_git_repo_rejects_ssrf_target",
        "clone_success_returns_owned_checkout_and_drop_removes_it",
        "clone_failure_removes_partial_checkout",
        "clone_cancellation_kills_process_group_and_removes_partial_checkout",
        "clone_timeout_reaps_process_group_before_removing_partial_checkout",
    ] {
        assert!(
            git_tests.contains(canonical),
            "workspace nextest must retain canonical Git coverage {canonical}"
        );
    }

    let cli_matrix = include_str!("cross_surface_operation_matrix.rs");
    let cli_harness = include_str!("live_command_harness.rs");
    assert!(!cli_matrix.contains("#[ignore"));
    assert!(!cli_harness.contains("#[ignore"));
    assert!(cli_matrix.contains("fn cli_rest_mcp_presence_matches_fixture_for_every_operation"));
    assert!(cli_matrix.contains("fn fixture_cli_command_presence_matches_cli_flag"));
    assert!(cli_harness.contains("fn registry_mode_exercises_every_advertised_command_and_option"));
    assert!(
        cli_harness
            .contains("fn canonical_binary_rejects_invalid_values_and_conflicts_without_help")
    );
}

#[test]
fn live_homelab_validates_configuration_before_building_or_discovery() {
    let workflow = active_workflow_content(include_str!("../.github/workflows/e2e-live.yml"));
    for variable in ["TS_WIF_CLIENT_ID", "TS_WIF_AUDIENCE"] {
        let binding = format!("{variable}: ${{{{ vars.{variable} }}}}");
        assert!(
            workflow.contains(&binding),
            "live E2E WIF identifier is not projected into the validator environment: {variable}"
        );
    }
    assert!(
        !workflow.contains("vars.AXON_E2E_"),
        "private gateway identities must not be stored as unmasked Actions variables"
    );
    for env_name in [
        "AXON_E2E_QDRANT_GATEWAY_URL",
        "AXON_E2E_QDRANT_PEER",
        "AXON_E2E_QDRANT_TOKEN",
        "AXON_E2E_TEI_GATEWAY_URL",
        "AXON_E2E_TEI_PEER",
        "AXON_E2E_TEI_TOKEN",
        "AXON_E2E_CHROME_GATEWAY_URL",
        "AXON_E2E_CHROME_PEER",
        "AXON_E2E_CHROME_TOKEN",
        "AXON_E2E_LLM_GATEWAY_URL",
        "AXON_E2E_LLM_PEER",
        "AXON_E2E_LLM_TOKEN",
        "AXON_E2E_EXPECTED_PEERS",
    ] {
        let binding = format!("{env_name}: ${{{{ secrets.{env_name} }}}}");
        assert!(
            workflow.contains(&binding),
            "live E2E protected value is not projected into the consumer environment: {env_name}"
        );
    }
    let validate = workflow
        .find("python3 scripts/e2e/validate-live-config.py")
        .expect("live E2E must validate configuration");
    let recovery = workflow
        .find("python3 scripts/e2e/cleanup-owned-runs.py --manifest-root")
        .expect("live E2E must preserve stale ownership recovery");
    let build = workflow
        .find("cargo build --locked --bin axon")
        .expect("live E2E must build the tested binary");
    let attestation = workflow
        .find("python3 scripts/e2e/attest-wif.py")
        .expect("live E2E must preserve WIF attestation");

    assert!(validate < recovery);
    assert!(validate < build);
    assert!(build < attestation);
}

#[test]
fn live_homelab_scopes_gateway_management_tokens_to_python_consumers() {
    let workflow = include_str!("../.github/workflows/e2e-live.yml");
    let live = workflow_job_block(workflow, "live");
    let job_configuration = live
        .split_once("    steps:\n")
        .expect("live E2E job defines steps")
        .0;
    let credential_env_names = [
        "AXON_E2E_QDRANT_TOKEN",
        "AXON_E2E_TEI_TOKEN",
        "AXON_E2E_CHROME_TOKEN",
        "AXON_E2E_LLM_TOKEN",
    ];

    for env_name in credential_env_names {
        assert!(
            !job_configuration.contains(env_name),
            "gateway management token must not be inherited through the live job environment: {env_name}"
        );
    }

    for step_name in [
        "Checkout exact tested commit",
        "Build exact tested commit before private-network access",
        "Join as dedicated ephemeral CI identity with WIF",
        "Retain sanitized evidence",
    ] {
        let step = workflow_step_block(live, step_name);
        for env_name in credential_env_names {
            assert!(
                !step.contains(&format!("secrets.{env_name}")),
                "gateway management token {env_name} must not reach {step_name}"
            );
        }
    }

    for step_name in [
        "Validate live E2E configuration before build",
        "Recover stale owned runs before mutation",
        "Verify exact peers and enforcing authenticated gateways",
        "Run lease-owned live catalog packs from tested binary",
        "Outer ownership-checked teardown",
    ] {
        let step = workflow_step_block(live, step_name);
        for env_name in credential_env_names {
            let binding = format!("{env_name}: ${{{{ secrets.{env_name} }}}}");
            assert!(
                step.contains(&binding),
                "{step_name} must receive scoped gateway credential {env_name}"
            );
        }
    }
}

#[test]
fn focused_watch_recipe_cannot_silently_select_zero_tests() {
    let justfile = include_str!("../Justfile");
    assert!(justfile.contains(
        "cargo nextest run --locked -p axon-jobs -p axon-services -p axon-cli -p axon-web --no-tests=fail -E 'test(/watch/)'"
    ));
    for retired in [
        "jobs::watch",
        "cli::commands::watch",
        "parse_watch",
        "web::server::handlers::rest::tests::watch_",
        "test-infra:\n",
        "worker_e2e",
    ] {
        assert!(
            !justfile.contains(retired),
            "retired or phantom focused-test selector remains: {retired}"
        );
    }
}

#[test]
fn native_release_embeds_the_required_signature_verification_key() {
    let workflow = include_str!("../.github/workflows/release.yml");
    let integrity = include_str!("../crates/axon-cli/src/commands/update/integrity.rs");
    assert!(
        workflow.contains("AXON_UPDATE_MINISIGN_PUBKEY: ${{ vars.AXON_UPDATE_MINISIGN_PUBKEY }}"),
        "release builds must receive the reviewed public verification key"
    );
    assert!(
        workflow.contains("AXON_UPDATE_MINISIGN_PUBKEY is required for release publication"),
        "release publication must fail closed without a public verification key"
    );
    assert!(
        integrity.contains("option_env!(\"AXON_UPDATE_MINISIGN_PUBKEY\")"),
        "the updater must embed its release verification key"
    );
    assert!(
        workflow.contains("minisign -V -P \"$AXON_UPDATE_MINISIGN_PUBKEY\""),
        "release CI must verify the generated signature with the updater public key"
    );
    assert!(
        !integrity.contains("No public key configured — signature verification disabled"),
        "the updater must never silently disable signature verification"
    );
}

#[test]
fn native_release_publishes_versioned_installer_assets_with_integrity_metadata() {
    let workflow = include_str!("../.github/workflows/release.yml");
    for asset in [
        "install.sh",
        "install.sh.sha256",
        "install.sh.minisig",
        "install.ps1",
        "install.ps1.sha256",
        "install.ps1.minisig",
    ] {
        assert!(
            workflow.contains(asset),
            "release omits installer asset {asset}"
        );
    }
}

#[test]
fn native_release_cleans_signing_key_on_every_exit_path() {
    let workflow = include_str!("../.github/workflows/release.yml");
    let signing = workflow_job_block(workflow, "sign-linux");
    let sign = signing
        .split("- name: Verify, sign, and re-verify Linux artifact")
        .nth(1)
        .expect("Linux release has a signing step");
    let umask = sign
        .find("umask 077")
        .expect("key files use a private umask");
    let allocate = sign
        .find("SIGNING_KEY_FILE=$(mktemp)")
        .expect("signing key gets a unique secure temporary path");
    let trap = sign
        .find("trap 'shred -u \"$SIGNING_KEY_FILE\"' EXIT")
        .expect("signing key cleanup is registered for every exit path");
    let create = sign
        .find("printf '%s' \"$SIGNING_KEY\" > \"$SIGNING_KEY_FILE\"")
        .expect("signing key is materialized");
    let verify = sign
        .find("minisign -V -P \"$AXON_UPDATE_MINISIGN_PUBKEY\"")
        .expect("generated signature is verified");

    assert!(umask < allocate && allocate < trap && trap < create && create < verify);
}

#[test]
fn setup_secrets_are_never_accepted_or_forwarded_as_process_arguments() {
    let setup_args = include_str!("../crates/axon-core/src/config/cli/setup_args.rs");
    let dispatch =
        include_str!("../crates/axon-core/src/config/parse/build_config/command_dispatch.rs");
    let setup = include_str!("../crates/axon-cli/src/commands/setup.rs");
    for forbidden in [
        "--mcp-token",
        "--google-client-secret",
        "--tavily-api-key",
        "--github-token",
        "--reddit-client-secret",
    ] {
        assert!(
            !setup_args.contains(forbidden),
            "{forbidden} leaks via argv"
        );
        assert!(
            !dispatch.contains(forbidden),
            "{forbidden} is forwarded via argv"
        );
        assert!(
            !setup.contains(forbidden),
            "{forbidden} is parsed from argv"
        );
    }
}

fn checkout_sparse_blocks(workflow: &str) -> Vec<Vec<&str>> {
    let lines: Vec<&str> = workflow.lines().collect();
    let mut blocks = Vec::new();
    for (idx, line) in lines.iter().enumerate() {
        if !line.contains("uses: actions/checkout@") {
            continue;
        }
        let mut block = Vec::new();
        for candidate in lines.iter().skip(idx) {
            if candidate.trim_start().starts_with("- uses:") && !block.is_empty() {
                break;
            }
            if candidate.trim_start().starts_with("- name:") && !block.is_empty() {
                break;
            }
            block.push(*candidate);
        }
        if block.iter().any(|line| line.contains("sparse-checkout: |")) {
            blocks.push(block);
        }
    }
    blocks
}

fn parse_sparse_checkout_paths(block: &[&str]) -> Vec<String> {
    let mut paths = Vec::new();
    let mut in_sparse_checkout = false;
    let mut sparse_indent = None;
    for line in block {
        let trimmed = line.trim();
        if trimmed == "sparse-checkout: |" {
            in_sparse_checkout = true;
            sparse_indent = None;
            continue;
        }
        if !in_sparse_checkout {
            continue;
        }
        if trimmed.starts_with("sparse-checkout-cone-mode:") {
            break;
        }
        if trimmed.is_empty() {
            continue;
        }
        let indent = leading_spaces(line);
        let expected = *sparse_indent.get_or_insert(indent);
        if indent == expected {
            paths.push(trimmed.to_string());
        }
    }
    paths
}

fn leading_spaces(line: &str) -> usize {
    line.chars().take_while(|ch| *ch == ' ').count()
}

#[test]
fn ci_uses_guard_for_named_cargo_test_filters() {
    let workflow = include_str!("../.github/workflows/ci.yml");
    let forbidden =
        "cargo test --locked server_mode_post_bodies_match_canonical_rest_contract_fields --lib";
    assert!(
        !workflow.contains(forbidden),
        "CI must not run stale cargo test filters that match zero tests"
    );
}

#[test]
fn rest_api_contracts_reuse_workspace_nextest_instead_of_recompiling() {
    let workflow = include_str!("../.github/workflows/ci.yml");
    let openapi_step = workflow
        .split("      - name: OpenAPI drift contract")
        .nth(1)
        .and_then(|tail| {
            tail.split("      - name: Changed-file monolith policy")
                .next()
        })
        .expect("OpenAPI drift contract step");

    assert!(
        !openapi_step.contains("cargo test"),
        "the serial contract gate must not compile the parity integration target"
    );
    assert!(openapi_step.contains("./target/debug/xtask check-openapi-drift"));
    assert!(
        workflow.contains("cargo nextest run --workspace --locked --features test-helpers"),
        "workspace nextest must retain the parity integration-test coverage"
    );
}

#[test]
fn ci_runs_release_version_gate_before_merge() {
    let workflow = include_str!("../.github/workflows/ci.yml");
    let contracts = workflow_job_block(workflow, "rust-contracts");
    assert!(
        contracts.contains(
            "./target/debug/xtask check-release-versions --base origin/main --head HEAD --mode pr"
        ),
        "CI must run the multi-component release version gate on pull requests"
    );
    assert!(
        contracts.contains("fetch-depth: 0"),
        "release version gate needs tags and history"
    );
    for path in [
        "release/components.toml",
        "apps/android",
        "apps/chrome-extension",
        "apps/palette-tauri",
        "apps/web/openapi/axon.json",
        "migrations",
    ] {
        assert!(
            sparse_checkout_covers(contracts, path),
            "rust-contracts checkout must include {path}"
        );
    }
}

#[test]
fn ci_xtask_compiling_jobs_checkout_release_manifest() {
    let workflow = include_str!("../.github/workflows/ci.yml");
    for job_name in ["clippy", "test", "windows-check"] {
        let job = workflow_job_block(workflow, job_name);
        if job.contains("cargo check --workspace --all-targets")
            || job.contains("cargo clippy --workspace --all-targets")
            || job.contains("cargo nextest run --workspace")
            || job.contains("cargo test -p xtask")
            || job.contains("cargo check -p xtask")
        {
            for path in [
                "release/components.toml",
                "apps/android",
                "apps/chrome-extension",
                "apps/palette-tauri",
                "apps/web/openapi/axon.json",
                "migrations",
                "assets",
            ] {
                assert!(
                    sparse_checkout_covers(job, path),
                    "{job_name} compiles xtask tests and must checkout {path}"
                );
            }
        }
    }
}

#[test]
fn windows_xtask_check_avoids_duplicate_repository_scans() {
    let workflow = include_str!("../.github/workflows/ci.yml");
    let job = workflow_job_block(workflow, "windows-check");

    assert!(
        job.contains("timeout-minutes: 40"),
        "windows-check must have a bounded timeout because Windows runners can hang on repo scans"
    );
    assert!(
        job.contains("cargo build -p xtask --locked")
            && job.contains("cargo test -p xtask --locked")
            && job.contains("./target/debug/xtask.exe check-mcp-http"),
        "windows-check should keep the Windows-specific xtask compile/test coverage"
    );
    assert!(
        // Form-agnostic: catches both `cargo xtask check-no-mod-rs` and a direct
        // `./target/debug/xtask.exe check-no-mod-rs`.
        !job.contains("check-no-mod-rs"),
        "check-no-mod-rs already runs in rust-contracts and has hung on Windows"
    );
}

#[test]
fn rest_api_parity_checkout_covers_openapi_drift_inputs() {
    let workflow = include_str!("../.github/workflows/ci.yml");
    let job = workflow_job_block(workflow, "rust-contracts");

    assert!(
        job.contains("./target/debug/xtask check-openapi-drift"),
        "rust-contracts must run the generated OpenAPI drift guard"
    );

    for path in ["apps/web", "apps/palette-tauri", "apps/android"] {
        assert!(
            sparse_checkout_covers(job, path),
            "rust-contracts runs check-openapi-drift and must checkout {path}"
        );
    }
}

#[test]
fn ci_runs_android_generated_openapi_client_tests() {
    let workflow = include_str!("../.github/workflows/ci.yml");
    let job = workflow_job_block(workflow, "android");

    assert!(
        sparse_checkout_covers(job, "apps/android"),
        "android OpenAPI client verification must checkout apps/android"
    );
    assert!(
        sparse_checkout_covers(job, "apps/web/openapi"),
        "android OpenAPI client verification must checkout the generated OpenAPI spec"
    );
    assert!(
        job.contains(":app:verifyOpenApiGeneratedClient"),
        "CI must run the Android generated OpenAPI client verification task"
    );
    assert!(
        workflow.contains(
            "AURORA_REF: ${{ vars.AURORA_REF || '8748eb6434b3bbe4c75f25bfff71950b7efc051b' }}"
        ) && job.contains("repository: ${{ env.AURORA_REPO }}")
            && job.contains("ref: ${{ env.AURORA_REF }}")
            && job.contains("AXON_AURORA_ANDROID_PATH"),
        "android OpenAPI client verification must pin and provide the Aurora composite build path"
    );
}

#[test]
fn android_ci_setup_does_not_install_unused_emulator_packages() {
    let workflow = include_str!("../.github/workflows/ci.yml");
    let setup = workflow
        .split("      - name: Set up Android SDK")
        .nth(1)
        .and_then(|rest| rest.split("      - name: Run Android unit tests").next())
        .expect("android SDK setup block exists");

    assert!(
        setup.contains(
            "uses: android-actions/setup-android@9fc6c4e9069bf8d3d10b2204b1fb8f6ef7065407"
        ),
        "android job must set up SDK licenses/tooling before Gradle runs"
    );
    assert!(
        setup.contains("packages: \"\""),
        "android job should not install default tools/emulator packages for unit/lint/APK builds"
    );
    assert!(
        !setup.contains("connected")
            && !setup.contains("sdkmanager emulator")
            && !setup.contains("avdmanager"),
        "android job should not require emulator setup unless connected tests are added"
    );
}

#[test]
fn android_packaging_workflows_own_the_ci_heap_override() {
    let properties = include_str!("../apps/android/gradle.properties");
    let ci = workflow_job_block(include_str!("../.github/workflows/ci.yml"), "android");
    let release = include_str!("../.github/workflows/android-release.yml");
    let heap_override =
        r#"-Dorg.gradle.jvmargs="-Xmx3072m -XX:MaxMetaspaceSize=512m -Dfile.encoding=UTF-8""#;

    assert!(
        properties.lines().any(|line| {
            line.starts_with("org.gradle.jvmargs=")
                && line.contains("-Xmx2048m")
                && line.contains("-XX:MaxMetaspaceSize=512m")
        }),
        "the release-owned Android project must retain its bounded 2 GiB local default"
    );
    assert!(
        properties
            .lines()
            .any(|line| line.trim() == "org.gradle.workers.max=2"),
        "Android CI must keep Gradle worker concurrency bounded on shared runners"
    );
    assert_eq!(
        ci.matches(heap_override).count(),
        2,
        "debug and release APK packaging in CI must each use the 3 GiB runner override"
    );
    assert_eq!(
        release.matches(heap_override).count(),
        1,
        "the Android artifact workflow must use the same 3 GiB runner override"
    );
}

#[test]
fn lefthook_pre_push_uses_path_aware_router() {
    let lefthook = include_str!("../lefthook.yml");
    let pre_push = lefthook
        .split("pre-push:")
        .nth(1)
        .expect("pre-push section exists");

    assert!(
        pre_push.contains("cargo xtask pre-push"),
        "pre-push should delegate to the path-aware router"
    );
    for always_on_heavy_command in [
        "npm --prefix apps/web run build",
        "cargo xtask check-openapi-drift",
        "cargo clippy --workspace --all-targets",
        "cargo nextest run --workspace",
    ] {
        assert!(
            !pre_push.contains(always_on_heavy_command),
            "{always_on_heavy_command} must be selected by cargo xtask pre-push, not always run by lefthook"
        );
    }
}

#[test]
fn lefthook_cargo_descendants_clear_repository_local_git_environment() {
    let commands = lefthook_command_runs(include_str!("../lefthook.yml"));
    let sanitizer = "scripts/clear-git-local-env.sh";
    let mut cargo_descendant_count = 0;

    for (stage, name, run) in &commands {
        if run.contains("cargo ") || run.contains("target/debug/xtask") {
            cargo_descendant_count += 1;
            assert!(
                run.contains(sanitizer),
                "{stage}.{name} can launch Cargo or xtask descendants and must clear Git's \n\
                 repository-local hook environment first; run block: {run}"
            );
        }

        if run.contains("--staged") {
            assert!(
                !run.contains(sanitizer),
                "{stage}.{name} reads the hook's staged index and must retain Git's local \n\
                 environment; run block: {run}"
            );
        }
    }

    assert_eq!(
        cargo_descendant_count, 5,
        "the hook contract should cover pre-commit secret/xtask/rustfmt and both pre-push xtask trees"
    );
    for staged_name in ["compose-ports", "monolith"] {
        assert!(
            commands
                .iter()
                .any(|(_, name, run)| name == staged_name && run.contains("--staged")),
            "expected staged-index hook command {staged_name}"
        );
    }
}

#[cfg(unix)]
#[test]
fn git_environment_sanitizer_protects_linked_worktree_common_config() {
    let temp = TestTempDir::new("git-environment-sanitizer");
    let primary = temp.path().join("primary");
    let linked = temp.path().join("linked");
    let foreign = temp.path().join("foreign");
    let empty_hooks = temp.path().join("empty-hooks");

    fs::create_dir(&primary).expect("create primary worktree directory");
    fs::create_dir(&empty_hooks).expect("create empty Git hooks directory");
    assert_git_success(&primary, &["init", "-q"]);
    let empty_hooks_arg = empty_hooks.to_string_lossy().into_owned();
    assert_git_success(
        &primary,
        &["config", "core.hooksPath", empty_hooks_arg.as_str()],
    );
    assert_git_success(&primary, &["config", "commit.gpgsign", "false"]);
    assert_git_success(&primary, &["config", "user.name", "Axon Hook Test"]);
    assert_git_success(
        &primary,
        &["config", "user.email", "axon-hook-test@example.invalid"],
    );
    assert_git_success(&primary, &["commit", "--allow-empty", "-qm", "initial"]);

    let linked_arg = linked.to_string_lossy().into_owned();
    assert_git_success(
        &primary,
        &["worktree", "add", "-qb", "linked", linked_arg.as_str()],
    );

    let git_dir = git_stdout(&linked, &["rev-parse", "--absolute-git-dir"]);
    let git_common_dir = git_stdout(&linked, &["rev-parse", "--git-common-dir"]);
    let git_work_tree = git_stdout(&linked, &["rev-parse", "--show-toplevel"]);
    let git_dir = Path::new(git_dir.trim());
    let common_config = Path::new(git_common_dir.trim()).join("config");
    let before = fs::read(&common_config).expect("read common config before foreign git init");

    let sanitizer = repo_root().join("scripts/clear-git-local-env.sh");
    let mode = fs::metadata(&sanitizer)
        .expect("Git environment sanitizer exists")
        .permissions()
        .mode();
    assert_ne!(
        mode & 0o111,
        0,
        "Git environment sanitizer must remain executable"
    );

    let status = Command::new(&sanitizer)
        .args(["git", "init", "-q"])
        .arg(&foreign)
        .current_dir(&linked)
        .env("GIT_DIR", git_dir)
        .env("GIT_WORK_TREE", git_work_tree.trim())
        .env("GIT_INDEX_FILE", git_dir.join("index"))
        .status()
        .expect("run foreign git init through sanitizer");
    assert!(
        status.success(),
        "sanitized foreign git init failed: {status}"
    );

    assert!(
        foreign.join(".git").is_dir(),
        "sanitized git init must initialize the requested foreign repository"
    );
    assert_eq!(
        fs::read(&common_config).expect("read common config after foreign git init"),
        before,
        "foreign git init inherited linked-worktree hook variables and mutated common config"
    );
}

#[test]
fn auto_tag_uses_validated_xtask_release_plan() {
    let workflow = include_str!("../.github/workflows/auto-tag.yml");
    let ci = include_str!("../.github/workflows/ci.yml");
    let plan = workflow_job_block(workflow, "plan");
    let release = workflow_job_block(workflow, "release");
    assert!(
        ci.contains("./target/debug/xtask check-release-versions --head HEAD --mode main --json > auto-tag-release-plan.json"),
        "CI must generate the auto-tag plan with its already-built xtask binary"
    );
    assert!(
        ci.contains("name: axon-auto-tag-release-plan-${{ github.sha }}")
            && ci.contains("retention-days: 1")
            && plan.contains("run-id: ${{ github.event.workflow_run.id }}")
            && plan.contains(
                "name: axon-auto-tag-release-plan-${{ github.event.workflow_run.head_sha }}"
            ),
        "auto-tag must consume the short-lived release-plan artifact from the exact CI run"
    );
    assert!(
        workflow.contains("workflow_run:")
            && workflow.contains("workflows: [CI]")
            && workflow.contains("types: [completed]")
            && plan.contains("github.event.workflow_run.conclusion == 'success'")
            && plan.contains("github.event.workflow_run.event == 'push'")
            && plan.contains("github.event.workflow_run.head_branch == 'main'"),
        "auto-tag must be driven by successful main-push CI completion"
    );
    assert!(
        plan.contains("Check whether CI produced a release plan")
            && plan.contains("steps.probe.outputs.has_plan == 'true'")
            && plan.contains(r#"matrix: ${{ steps.plan.outputs.matrix || '{"include":[]}' }}"#),
        "successful CI runs without native shipping changes must yield an empty matrix instead of downloading a missing artifact"
    );
    assert!(
        !workflow.contains("cargo xtask check-release-versions --head HEAD --mode main --json")
            && !workflow.contains("uses: ./.github/actions/setup-rust-kache"),
        "auto-tag must not rebuild xtask after CI already built it"
    );
    assert!(
        plan.contains(
            "if ! jq -e 'type == \"array\" and all(.[]; ((.release_driver | type) == \"string\") and (.release_driver == \"axon-native\" or .release_driver == \"release-please\"))' release-plan.json"
        ) && plan.contains("exit 1"),
        "auto-tag must fail closed unless every release-plan item declares a known release driver"
    );
    assert!(
        plan.contains(
            "matrix=$(jq -c '{include: [.[] | select(.changed == true and .release_driver == \"axon-native\")]}' release-plan.json)"
        ),
        "auto-tag matrix must include only changed axon-native components"
    );
    assert_eq!(
        plan.matches("matrix=$(jq -c").count(),
        1,
        "auto-tag must have exactly one matrix assignment so a broader selector cannot bypass ownership"
    );
    assert!(
        !plan.contains("select(.changed == true)]"),
        "the former changed-only selector would reintroduce release-please-owned components"
    );
    assert!(
        release.contains(r#"needs.plan.outputs.matrix != '{"include":[]}'"#),
        "auto-tag must skip releases for an empty matrix"
    );
    assert!(
        plan.contains("runs-on: ubuntu-24.04") && release.contains("runs-on: ubuntu-24.04"),
        "auto-tag planning and tagging must not consume self-hosted runners"
    );
    assert!(
        release.contains("needs: plan"),
        "the release matrix must wait for the completed-CI plan"
    );
    assert!(
        release.contains("fromJson(needs.plan.outputs.matrix)"),
        "auto-tag must expand the xtask plan as a matrix"
    );
    assert!(
        release.contains("matrix.candidate_tag") && release.contains("matrix.release_workflow"),
        "auto-tag must consume tags and workflows from the xtask release plan"
    );
    assert!(
        release.contains("Create and push tag")
            && release.contains("ref: ${{ needs.plan.outputs.target_sha }}")
            && release.contains("EXPECTED_SHA: ${{ needs.plan.outputs.target_sha }}")
            && release.contains("expected_sha=\"$EXPECTED_SHA\"")
            && !workflow.contains("gh run list")
            && !workflow.contains("sleep 20"),
        "auto-tag must bind the release to completed CI without polling"
    );
    let tag_step = release.find("Create and push tag").expect("tag step");
    let github_release_step = release
        .find("Ensure GitHub Release exists")
        .expect("GitHub Release step");
    let dispatch_step = release
        .find("Dispatch release workflow")
        .expect("release dispatch step");
    assert!(
        tag_step < github_release_step && github_release_step < dispatch_step,
        "auto-tag must create the tag, then the GitHub Release, then dispatch the artifact workflow"
    );
    for required in [
        "gh release view \"$tag\" --repo \"$repo\"",
        "gh release create \"$tag\"",
        "--verify-tag",
        "--generate-notes",
        "--repo \"${{ github.repository }}\"",
        "--ref \"${{ matrix.candidate_tag }}\"",
    ] {
        assert!(
            release.contains(required),
            "auto-tag release flow must include {required}"
        );
    }
}

#[test]
fn auto_tag_creates_github_release_before_explicit_artifact_dispatch() {
    let workflow = include_str!("../.github/workflows/auto-tag.yml");
    let release = workflow_job_block(workflow, "release");

    let tag_step = release
        .find("- name: Create and push tag")
        .expect("auto-tag creates the component tag");
    let github_release_step = release
        .find("- name: Ensure GitHub Release exists")
        .expect("auto-tag idempotently creates the GitHub Release");
    let dispatch_step = release
        .find("- name: Dispatch release workflow")
        .expect("auto-tag dispatches the artifact workflow");
    assert!(
        tag_step < github_release_step && github_release_step < dispatch_step,
        "auto-tag must push the tag, ensure its GitHub Release, then dispatch artifacts"
    );

    let github_release = &release[github_release_step..dispatch_step];
    let view = github_release
        .find("if gh release view \"$tag\" --repo \"$repo\"")
        .expect("GitHub Release existence check uses the explicit repository");
    let create = github_release
        .find("gh release create \"$tag\" --verify-tag --generate-notes --repo \"$repo\"")
        .expect("missing GitHub Release is created from the verified tag");
    assert!(
        view < create,
        "GitHub Release creation must be guarded by the idempotent existence check"
    );

    let dispatch = &release[dispatch_step..];
    assert!(
        dispatch.contains("gh workflow run \"${{ matrix.release_workflow }}\"")
            && dispatch.contains("--repo \"${{ github.repository }}\"")
            && dispatch.contains("--ref \"${{ matrix.candidate_tag }}\"")
            && dispatch.contains("-f publish=true"),
        "artifact dispatch must name the workflow, repository, tag ref, and publish input explicitly"
    );
}

#[test]
fn auto_tag_partial_success_rerun_accepts_the_existing_tag_at_the_same_commit() {
    let workflow = include_str!("../.github/workflows/auto-tag.yml");
    let release = workflow_job_block(workflow, "release");
    let script = workflow_step_script(
        release,
        "Create and push tag",
        "Ensure GitHub Release exists",
    );

    let tag = "v99.99.99-test";
    let script = script.replace("${{ matrix.candidate_tag }}", tag).replace(
        "${{ needs.plan.outputs.target_sha }}",
        "$(git rev-parse HEAD)",
    );
    let harness = format!(
        r#"
root="$(mktemp -d)"
trap 'rm -rf "$root"' EXIT
git init --bare "$root/remote.git"
git init "$root/checkout"
cd "$root/checkout"
git config user.name "Axon Test"
git config user.email "axon-test@example.invalid"
echo retry-fixture > README.md
git add README.md
git commit -m "retry fixture"
git remote add origin "$root/remote.git"
git push origin HEAD:main
git tag -a {tag} -m "Release fixture"
git push origin {tag}
CANDIDATE_TAG={tag} EXPECTED_SHA="$(git rev-parse HEAD)" bash -euo pipefail -c "$AUTO_TAG_SCRIPT"
test "$(git rev-parse {tag}^{{commit}})" = "$(git rev-parse HEAD)"
"#
    );
    let mut command = command_without_git_local_env("bash");
    let output = command
        .args(["-euo", "pipefail", "-c", &harness])
        .env("AUTO_TAG_SCRIPT", script)
        .env("SHIPPING_PATHS_JSON", r#"["shipping"]"#)
        .output()
        .expect("run auto-tag tag step");

    assert!(
        output.status.success(),
        "a rerun after the tag was pushed must continue to GitHub Release creation and dispatch; stdout={} stderr={}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn auto_tag_partial_success_rerun_accepts_the_existing_tag_after_main_advances() {
    let workflow = include_str!("../.github/workflows/auto-tag.yml");
    let release = workflow_job_block(workflow, "release");
    let script = workflow_step_script(
        release,
        "Create and push tag",
        "Ensure GitHub Release exists",
    );

    let tag = "v99.99.97-recovery";
    let script = script.replace("${{ matrix.candidate_tag }}", tag).replace(
        "${{ needs.plan.outputs.target_sha }}",
        "$(git rev-parse HEAD)",
    );
    let harness = format!(
        r#"
root="$(mktemp -d)"
trap 'rm -rf "$root"' EXIT
git init --bare "$root/remote.git"
git init "$root/checkout"
cd "$root/checkout"
git config user.name "Axon Test"
git config user.email "axon-test@example.invalid"
echo candidate > README.md
git add README.md
git commit -m "candidate"
candidate_sha="$(git rev-parse HEAD)"
git remote add origin "$root/remote.git"
git push origin HEAD:main
git tag -a {tag} -m "Release fixture"
git push origin {tag}
echo advanced > README.md
git add README.md
git commit -m "advance main"
git push origin HEAD:main
git switch --detach "$candidate_sha"
CANDIDATE_TAG={tag} EXPECTED_SHA="$candidate_sha" bash -euo pipefail -c "$AUTO_TAG_SCRIPT"
test "$(git rev-parse {tag}^{{commit}})" = "$candidate_sha"
test "$(git ls-remote --heads origin refs/heads/main | awk 'NR == 1 {{ print $1 }}')" != "$candidate_sha"
"#
    );
    let mut command = command_without_git_local_env("bash");
    let output = command
        .args(["-euo", "pipefail", "-c", &harness])
        .env("AUTO_TAG_SCRIPT", script)
        .env("SHIPPING_PATHS_JSON", r#"["shipping"]"#)
        .output()
        .expect("run auto-tag recovery step after main advances");

    assert!(
        output.status.success(),
        "a rerun must recover GitHub Release creation and dispatch after its tag was pushed, even when main advanced; stdout={} stderr={}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}

/// Runs the tag step for a commit whose version is already tagged elsewhere.
/// `history` must set `tagged_sha` and leave the tested commit checked out.
#[cfg(unix)]
fn run_auto_tag_with_an_older_tag(tag: &str, history: &str) -> Output {
    let workflow = include_str!("../.github/workflows/auto-tag.yml");
    let release = workflow_job_block(workflow, "release");
    let script = workflow_step_script(
        release,
        "Create and push tag",
        "Ensure GitHub Release exists",
    );
    let harness = format!(
        r#"
root="$(mktemp -d)"
trap 'rm -rf "$root"' EXIT
git init --bare "$root/remote.git"
git init "$root/checkout"
cd "$root/checkout"
git config user.name "Axon Test"
git config user.email "axon-test@example.invalid"
git remote add origin "$root/remote.git"
mkdir shipping
echo one > shipping/app
git add .
git commit -m "first"
{history}
git push origin HEAD:refs/heads/main
git tag -a {tag} "$tagged_sha" -m "Release fixture"
git push origin {tag}
export GITHUB_OUTPUT="$root/output"
touch "$GITHUB_OUTPUT"
status=0
CANDIDATE_TAG={tag} EXPECTED_SHA="$(git rev-parse HEAD)" bash -euo pipefail -c "$AUTO_TAG_SCRIPT" || status=$?
test "$(git ls-remote --tags origin "refs/tags/{tag}^{{}}" | awk 'NR == 1 {{ print $1 }}')" = "$tagged_sha"
echo "step-output:$(cat "$GITHUB_OUTPUT")"
exit "$status"
"#
    );
    command_without_git_local_env("bash")
        .args(["-euo", "pipefail", "-c", &harness])
        .env("AUTO_TAG_SCRIPT", script)
        .env("SHIPPING_PATHS_JSON", r#"["shipping"]"#)
        .output()
        .expect("run auto-tag tag step with an older tag")
}

#[cfg(unix)]
#[test]
fn auto_tag_ends_well_when_an_older_main_commit_already_has_the_tag() {
    let output = run_auto_tag_with_an_older_tag(
        "v99.99.94-older",
        r#"
tagged_sha="$(git rev-parse HEAD)"
echo docs > README.md
git add .
git commit -m "docs only"
"#,
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        output.status.success(),
        "a version already tagged on an older main commit leaves nothing to do; stdout={stdout} stderr={}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(stdout.contains("::notice::v99.99.94-older is already tagged"));
    assert!(stdout.contains("step-output:already_tagged=true"));

    let workflow = include_str!("../.github/workflows/auto-tag.yml");
    let release = workflow_job_block(workflow, "release");
    for step in ["Ensure GitHub Release exists", "Dispatch release workflow"] {
        assert!(
            release.contains(&format!(
                "- name: {step}\n        if: ${{{{ steps.tag.outputs.already_tagged != 'true' }}}}\n"
            )),
            "{step} must not run again for a version that is already tagged"
        );
    }
}

#[cfg(unix)]
#[test]
fn auto_tag_warns_when_an_already_tagged_version_was_never_released() {
    let workflow = include_str!("../.github/workflows/auto-tag.yml");
    let release = workflow_job_block(workflow, "release");
    let (_, step) = release
        .split_once("- name: Warn when an already tagged version was never released\n")
        .expect("auto-tag reports a tag without a release");
    assert!(step.contains("if: ${{ steps.tag.outputs.already_tagged == 'true' }}"));
    let script = step
        .split_once("run: |\n")
        .expect("the warning step runs a script")
        .1
        .lines()
        .map(|line| line.strip_prefix("          ").unwrap_or(line))
        .collect::<Vec<_>>()
        .join("\n");

    let fixture = TestTempDir::new("auto-tag-warning");
    let gh = fixture.path().join("gh");
    fs::write(
        &gh,
        r#"#!/usr/bin/env bash
case "$2" in
  */releases/tags/*) reply="$FAKE_RELEASE" ;;
  *) reply="$FAKE_RUNS" ;;
esac
echo "$reply"
[[ "$reply" != gh:* ]]
"#,
    )
    .expect("write fake gh");
    fs::set_permissions(&gh, fs::Permissions::from_mode(0o755)).expect("make fake gh executable");
    let path = format!(
        "{}:{}",
        fixture.path().display(),
        std::env::var("PATH").unwrap()
    );

    let not_found = "gh: Not Found (HTTP 404)";
    let outage = "gh: Server Error (HTTP 500)";
    for (release_reply, runs_reply, expected) in [
        ("42", "1", &[][..]),
        (
            not_found,
            "0",
            &[
                "v9 is tagged but has no GitHub release",
                "v9 is tagged but has no run of release.yml",
            ][..],
        ),
        (
            "42",
            "0",
            &["v9 is tagged but has no run of release.yml"][..],
        ),
        (
            outage,
            "1",
            &["could not check whether v9 has a GitHub release"][..],
        ),
    ] {
        let output = Command::new("bash")
            .args(["-euo", "pipefail", "-c", &script])
            .env("PATH", &path)
            .env("FAKE_RELEASE", release_reply)
            .env("FAKE_RUNS", runs_reply)
            .env("REPO", "owner/repo")
            .env("TAG", "v9")
            .env("RELEASE_WORKFLOW", "release.yml")
            .output()
            .expect("run auto-tag warning step");
        let stdout = String::from_utf8_lossy(&output.stdout);
        assert!(
            output.status.success(),
            "the warning must not fail the job: {stdout}"
        );
        assert_eq!(
            stdout.matches("::warning::").count(),
            expected.len(),
            "{stdout}"
        );
        for warning in expected {
            assert!(stdout.contains(warning), "missing {warning:?} in {stdout}");
        }
    }
}

#[cfg(unix)]
#[test]
fn auto_tag_rejects_a_tag_outside_main_history() {
    let output = run_auto_tag_with_an_older_tag(
        "v99.99.93-stray",
        r#"
base="$(git rev-parse HEAD)"
git switch -c stray
echo stray > stray.txt
git add .
git commit -m "never merged"
tagged_sha="$(git rev-parse HEAD)"
git switch --detach "$base"
echo docs > README.md
git add .
git commit -m "docs only"
"#,
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        !output.status.success() && stderr.contains("v99.99.93-stray resolves to"),
        "a tag outside main's history must stop the release; stdout={stdout} stderr={stderr}"
    );
    assert!(!stdout.contains("already_tagged=true"));
}

#[cfg(unix)]
#[test]
fn auto_tag_rejects_an_older_tag_when_shipping_paths_changed_since() {
    let output = run_auto_tag_with_an_older_tag(
        "v99.99.92-unbumped",
        r#"
tagged_sha="$(git rev-parse HEAD)"
echo two > shipping/app
git add .
git commit -m "shipping change without a version bump"
"#,
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        !output.status.success() && stderr.contains("v99.99.92-unbumped resolves to"),
        "an unreleased shipping change must not be hidden; stdout={stdout} stderr={stderr}"
    );
    assert!(!stdout.contains("already_tagged=true"));
}

#[test]
fn auto_tag_tags_the_exact_tested_commit_after_main_advances() {
    let workflow = include_str!("../.github/workflows/auto-tag.yml");
    let release = workflow_job_block(workflow, "release");
    let script = workflow_step_script(
        release,
        "Create and push tag",
        "Ensure GitHub Release exists",
    );

    let tag = "v99.99.98-superseded";
    let script = script.replace("${{ matrix.candidate_tag }}", tag).replace(
        "${{ needs.plan.outputs.target_sha }}",
        "$(git rev-parse HEAD)",
    );
    let harness = format!(
        r#"
root="$(mktemp -d)"
trap 'rm -rf "$root"' EXIT
git init --bare "$root/remote.git"
git init "$root/checkout"
cd "$root/checkout"
git config user.name "Axon Test"
git config user.email "axon-test@example.invalid"
echo candidate > README.md
git add README.md
git commit -m "candidate"
candidate_sha="$(git rev-parse HEAD)"
git remote add origin "$root/remote.git"
git push origin HEAD:main
echo advanced > README.md
git add README.md
git commit -m "advance main"
git push origin HEAD:main
git switch --detach "$candidate_sha"
CANDIDATE_TAG={tag} EXPECTED_SHA="$candidate_sha" bash -euo pipefail -c "$AUTO_TAG_SCRIPT"
test "$(git ls-remote --tags origin "refs/tags/{tag}^{{}}" | awk 'NR == 1 {{ print $1 }}')" = "$candidate_sha"
"#
    );
    let mut command = command_without_git_local_env("bash");
    let output = command
        .args(["-euo", "pipefail", "-c", &harness])
        .env("AUTO_TAG_SCRIPT", script)
        .env("SHIPPING_PATHS_JSON", r#"["shipping"]"#)
        .output()
        .expect("run auto-tag tag step against advanced remote main");

    assert!(
        output.status.success(),
        "a completed green CI run must tag its exact tested commit after a linear main advance; stdout={} stderr={}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn auto_tag_rejects_main_advance_that_changes_component_shipping_paths() {
    let workflow = include_str!("../.github/workflows/auto-tag.yml");
    let release = workflow_job_block(workflow, "release");
    let script = workflow_step_script(
        release,
        "Create and push tag",
        "Ensure GitHub Release exists",
    );

    let tag = "v99.99.95-stale-component";
    let script = script.replace("${{ matrix.candidate_tag }}", tag).replace(
        "${{ needs.plan.outputs.target_sha }}",
        "$(git rev-parse HEAD)",
    );
    let harness = format!(
        r#"
root="$(mktemp -d)"
trap 'rm -rf "$root"' EXIT
git init --bare "$root/remote.git"
git init "$root/checkout"
cd "$root/checkout"
git config user.name "Axon Test"
git config user.email "axon-test@example.invalid"
mkdir shipping
echo candidate > shipping/component
git add shipping/component
git commit -m "candidate"
candidate_sha="$(git rev-parse HEAD)"
git remote add origin "$root/remote.git"
git push origin HEAD:main
echo advanced > shipping/component
git add shipping/component
git commit -m "advance component"
git push origin HEAD:main
git switch --detach "$candidate_sha"
if CANDIDATE_TAG={tag} EXPECTED_SHA="$candidate_sha" bash -euo pipefail -c "$AUTO_TAG_SCRIPT"; then
  echo "stale component plan unexpectedly created a tag" >&2
  exit 1
fi
if git ls-remote --exit-code --tags origin "refs/tags/{tag}" >/dev/null 2>&1; then
  echo "stale component tag unexpectedly exists" >&2
  exit 1
fi
"#
    );
    let mut command = command_without_git_local_env("bash");
    let output = command
        .args(["-euo", "pipefail", "-c", &harness])
        .env("AUTO_TAG_SCRIPT", script)
        .env("SHIPPING_PATHS_JSON", r#"["shipping"]"#)
        .output()
        .expect("run auto-tag tag step after component changes");

    assert!(
        output.status.success(),
        "auto-tag must reject a stale release plan when component paths changed; stdout={} stderr={}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn auto_tag_rejects_a_tested_commit_removed_from_main() {
    let workflow = include_str!("../.github/workflows/auto-tag.yml");
    let release = workflow_job_block(workflow, "release");
    let script = workflow_step_script(
        release,
        "Create and push tag",
        "Ensure GitHub Release exists",
    );

    let tag = "v99.99.96-rewritten";
    let script = script.replace("${{ matrix.candidate_tag }}", tag).replace(
        "${{ needs.plan.outputs.target_sha }}",
        "$(git rev-parse HEAD)",
    );
    let harness = format!(
        r#"
root="$(mktemp -d)"
trap 'rm -rf "$root"' EXIT
git init --bare "$root/remote.git"
git init "$root/checkout"
cd "$root/checkout"
git config user.name "Axon Test"
git config user.email "axon-test@example.invalid"
echo candidate > README.md
git add README.md
git commit -m "candidate"
candidate_sha="$(git rev-parse HEAD)"
git remote add origin "$root/remote.git"
git push origin HEAD:main
git switch --orphan replacement
echo replacement > README.md
git add README.md
git commit -m "replace main"
git push --force origin HEAD:main
git switch --detach "$candidate_sha"
if CANDIDATE_TAG={tag} EXPECTED_SHA="$candidate_sha" bash -euo pipefail -c "$AUTO_TAG_SCRIPT"; then
  echo "commit removed from main unexpectedly passed the tag guard" >&2
  exit 1
fi
if git ls-remote --exit-code --tags origin "refs/tags/{tag}" >/dev/null 2>&1; then
  echo "commit removed from main created remote tag {tag}" >&2
  exit 1
fi
"#
    );
    let mut command = command_without_git_local_env("bash");
    let output = command
        .args(["-euo", "pipefail", "-c", &harness])
        .env("AUTO_TAG_SCRIPT", script)
        .env("SHIPPING_PATHS_JSON", r#"["shipping"]"#)
        .output()
        .expect("run auto-tag tag step against rewritten remote main");

    assert!(
        output.status.success(),
        "a tested commit removed from main must fail closed before tag creation; stdout={} stderr={}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn release_please_fixups_validate_and_forward_pr_branch_refs() {
    let workflow = include_str!("../.github/workflows/release-please.yml");
    let fixups = workflow_job_block(workflow, "release-pr-fixups");
    assert_eq!(
        fixups
            .matches("cargo build --locked -p xtask-release")
            .count(),
        1
    );
    assert!(!fixups.contains("cargo xtask"));

    for (variable, field) in [
        ("branch", "headBranchName"),
        ("base_branch", "baseBranchName"),
    ] {
        let extraction =
            format!(r#"{variable}="$(jq -er '.{field} | select(length > 0)' <<<"$pr")""#);
        assert!(
            fixups.contains(&extraction),
            "release PR fixups must fail closed when {field} is missing or empty"
        );
    }

    assert!(
        fixups.contains("git checkout \"$branch\""),
        "fixup planning must run from the reported release PR branch"
    );
    let (_, after_plan_start) = fixups
        .split_once("./target/debug/xtask-release release-please-fixup-plan")
        .expect("release PR fixup planner invocation exists");
    let (plan_args, _) = after_plan_start
        .split_once("./target/debug/xtask-release check-release-versions")
        .expect("release version check follows fixup planning");
    assert!(
        plan_args.contains("--base \"origin/$base_branch\"") && plan_args.contains("--head HEAD"),
        "the fixup planner itself must compare the release branch with its reported base branch"
    );
    let fixup_position = fixups
        .find("./target/debug/xtask-release release-please-fixups")
        .expect("release PR fixup invocation exists");
    let commit_position = fixups
        .find("git commit -m \"chore: apply release-please fixups\"")
        .expect("generated fixups are committed");
    let check_position = fixups
        .find("./target/debug/xtask-release check-release-versions")
        .expect("release version check exists");
    let push_position = fixups
        .find("git push origin HEAD:\"$branch\"")
        .expect("validated fixups are pushed");
    assert!(
        fixup_position < commit_position
            && commit_position < check_position
            && check_position < push_position,
        "release PR fixups must be applied, committed, checked at HEAD, then pushed"
    );
}

#[test]
fn release_please_runs_after_every_successful_main_ci_completion() {
    let workflow = include_str!("../.github/workflows/release-please.yml");
    let release = workflow_job_block(workflow, "release-please");

    assert!(!workflow.contains("release-please changes"));
    assert!(!workflow.contains("scripts/ci/changed_paths.py"));
    assert!(!workflow.contains("git rev-parse HEAD^"));
    assert!(!release.contains("needs: changes"));
    assert!(release.contains("github.event.workflow_run.conclusion == 'success'"));
}

#[test]
fn ci_keeps_expensive_artifacts_off_ordinary_pull_requests() {
    let workflow = include_str!("../.github/workflows/ci.yml");
    let changes = workflow_job_block(workflow, "changes");
    let binary_smoke_build = workflow_job_block(workflow, "binary-smoke-build");
    let mcp_smoke = workflow_job_block(workflow, "mcp-smoke");
    let windows_check = workflow_job_block(workflow, "windows-check");
    let windows_build = workflow_job_block(workflow, "windows-build");
    assert!(binary_smoke_build.contains("needs.changes.outputs.run_binary_smoke_build"));
    assert!(changes.contains("RUN_BINARY_SMOKE_BUILD:"));
    assert!(changes.contains("steps.classify.outputs.mcp == 'true'"));
    assert!(changes.contains("steps.classify.outputs.release == 'true'"));
    assert!(!binary_smoke_build.contains("cargo build --release"));
    assert!(mcp_smoke.contains("needs.changes.outputs.run_mcp_smoke"));
    assert!(windows_check.contains("needs.changes.outputs.run_windows_check"));
    assert!(windows_build.contains("needs.changes.outputs.run_windows_build"));
    assert!(changes.contains("RUN_MCP_SMOKE:") && changes.contains("'ci:full'"));
    assert!(changes.contains("github.event_name == 'push'"));
    assert!(changes.contains("github.ref == 'refs/heads/main'"));
    assert!(changes.contains("steps.classify.outputs.auto_tag == 'true'"));
    assert!(windows_build.contains("runs-on: windows-latest"));
    assert!(windows_build.contains("cargo build --release --locked --bin axon"));
    assert!(windows_build.contains("path: target/release/axon.exe"));
}

#[test]
fn pull_request_binary_build_never_receives_shared_cache_secrets() {
    let workflow = include_str!("../.github/workflows/ci.yml");
    let build = workflow_job_block(workflow, "binary-smoke-build");
    let (_, pr_and_after) = build
        .split_once("name: Set up Rust with local-only Kache for pull requests")
        .expect("pull requests have a local-only Kache setup step");
    let (pr_step, trusted_and_after) = pr_and_after
        .split_once("name: Set up Rust with shared Kache for trusted pushes")
        .expect("trusted pushes have a separate shared-cache setup step");
    let trusted_step = trusted_and_after
        .split_once("- uses: actions/download-artifact@")
        .expect("cache setup precedes artifact download")
        .0;

    assert!(pr_step.contains("github.event_name == 'pull_request'"));
    assert!(!pr_step.contains("KACHE_S3_ACCESS_KEY"));
    assert!(!pr_step.contains("KACHE_S3_SECRET_KEY"));
    assert!(trusted_step.contains("github.event_name != 'pull_request'"));
    assert!(trusted_step.contains("KACHE_S3_ACCESS_KEY"));
    assert!(trusted_step.contains("KACHE_S3_SECRET_KEY"));
}

#[test]
fn binary_smoke_survives_skipped_ancestors_after_its_build_succeeds() {
    let workflow = include_str!("../.github/workflows/ci.yml");
    let binary_smoke = workflow_job_block(workflow, "binary-smoke");

    assert!(binary_smoke.contains("always()"));
    assert!(binary_smoke.contains("needs.binary-smoke-build.result == 'success'"));
    assert!(binary_smoke.contains("USE_PREBUILT_AXON: \"1\""));
    assert!(binary_smoke.contains("AXON_BIN: ${{ github.workspace }}/target/debug/axon"));
    assert!(!binary_smoke.contains("setup-rust-kache"));
    assert!(
        binary_smoke.contains("runs-on: ubuntu-24.04")
            && !binary_smoke.contains("runs-on: ci-pool-ops"),
        "PR-controlled binaries and scripts must execute on an ephemeral hosted runner"
    );
}

#[test]
fn mcp_smoke_survives_skipped_ancestors_after_its_build_succeeds() {
    let workflow = include_str!("../.github/workflows/ci.yml");
    let mcp_smoke = workflow_job_block(workflow, "mcp-smoke");

    assert!(mcp_smoke.lines().any(|line| {
        line.trim()
            == "if: ${{ always() && needs.binary-smoke-build.result == 'success' && needs.changes.outputs.run_mcp_smoke == 'true' }}"
    }));
    assert!(mcp_smoke.contains("needs.binary-smoke-build.result == 'success'"));
    assert!(mcp_smoke.contains("needs.changes.outputs.run_mcp_smoke == 'true'"));
}

#[test]
fn security_survives_the_scheduled_skip_of_rust_contracts() {
    let workflow = include_str!("../.github/workflows/ci.yml");
    let security = workflow_job_block(workflow, "security");

    // The weekly cron routes run_security=true while rust-contracts is
    // intentionally skipped; without always() the skipped ancestor cascades,
    // security never runs, and ci-gate fails every scheduled run.
    assert!(security.contains("needs: [changes, rust-contracts]"));
    assert!(security.lines().any(|line| {
        line.trim()
            == "if: ${{ always() && needs.changes.outputs.run_security == 'true' && (needs.rust-contracts.result == 'success' || needs.rust-contracts.result == 'skipped') }}"
    }));
}

#[test]
fn kache_migration_inputs_have_cargo_rerun_triggers() {
    for crate_name in [
        "axon-graph",
        "axon-jobs",
        "axon-ledger",
        "axon-memory",
        "axon-observe",
    ] {
        let crate_dir = repo_root().join("crates").join(crate_name);
        let kache = fs::read_to_string(crate_dir.join("kache.toml"))
            .unwrap_or_else(|error| panic!("failed to read {crate_name}/kache.toml: {error}"));
        let build = fs::read_to_string(crate_dir.join("build.rs"))
            .unwrap_or_else(|error| panic!("failed to read {crate_name}/build.rs: {error}"));

        assert!(kache.contains("src/migrations/**/*.sql"));
        assert!(
            build.contains("cargo:rerun-if-changed=src/migrations"),
            "{crate_name} must make Cargo revisit migration inputs before Kache re-keys them"
        );
    }
}

#[test]
fn mcp_oauth_smoke_builds_before_server_readiness_polling() {
    let script = include_str!("../scripts/test-mcp-oauth-protection.sh");
    let build = script
        .find("cargo build --quiet --bin axon")
        .expect("OAuth smoke prebuilds the Axon binary");
    let launch = script
        .find(r#""${AXON_BIN}" mcp --transport http"#)
        .expect("OAuth smoke launches the prebuilt binary");
    let readiness = script
        .rfind("\nwait_for_server\n")
        .expect("OAuth smoke starts readiness polling");

    assert!(build < launch && launch < readiness);
    assert!(script.contains("CARGO_TARGET_DIR"));
    assert!(script.contains("USE_PREBUILT_AXON"));
    assert!(script.contains("Prebuilt Axon binary is missing or not executable"));
    assert!(!script.contains("cargo run --quiet --bin axon"));
}

#[test]
fn ci_builds_web_assets_once_for_binary_artifact_jobs() {
    let workflow = include_str!("../.github/workflows/ci.yml");
    let web = workflow_job_block(workflow, "web-panel");
    let binary_smoke_build = workflow_job_block(workflow, "binary-smoke-build");
    let windows = workflow_job_block(workflow, "windows-build");

    assert!(web.contains("npm --prefix apps/web run build"));
    assert!(web.contains("name: axon-web-assets"));
    for (name, job) in [
        ("binary-smoke-build", binary_smoke_build),
        ("windows-build", windows),
    ] {
        assert!(
            job.contains("uses: actions/download-artifact@")
                && job.contains("name: axon-web-assets"),
            "{name} must reuse the web-panel artifact"
        );
        assert!(
            !job.contains("npm ci --prefix apps/web"),
            "{name} must not reinstall web dependencies"
        );
    }
    assert!(
        binary_smoke_build
            .contains("needs.web-panel.result == 'success' || needs.web-panel.result == 'skipped'"),
        "smoke builds must accept an intentionally skipped unchanged web app"
    );
    assert!(
        binary_smoke_build.contains("if: ${{ needs.web-panel.result == 'success' }}")
            && binary_smoke_build.contains("if: ${{ needs.web-panel.result == 'skipped' }}")
            && binary_smoke_build.contains("AXON_ALLOW_FALLBACK_WEB_ASSETS=1"),
        "smoke builds must use fallback web assets without rebuilding the unchanged panel"
    );
}

#[test]
fn ci_disables_setup_node_archive_cache_on_self_hosted_node_jobs() {
    let workflow = include_str!("../.github/workflows/ci.yml");

    assert_eq!(
        workflow.matches("package-manager-cache: false").count(),
        2,
        "rust-contracts and web-panel should disable setup-node archive caching"
    );
    assert!(
        !workflow.contains("Isolate npm cache") && !workflow.contains("Clean up npm cache"),
        "persistent self-hosted runners should keep npm's local cache warm across jobs"
    );

    for job_name in ["rust-contracts", "web-panel"] {
        let job = workflow_job_block(workflow, job_name);
        assert!(
            job.contains("package-manager-cache: false"),
            "{job_name} must opt out of setup-node's expensive cache archive step"
        );
        assert!(
            !job.lines().any(|line| {
                let line = line.trim();
                line == "cache: npm" || line.starts_with("cache-dependency-path:")
            }),
            "{job_name} must not ask setup-node to archive npm cache contents"
        );
    }
}

#[test]
fn rust_setup_installs_sqlite_for_cross_process_regressions() {
    let setup = include_str!("../.github/actions/setup-rust-kache/action.yml");
    assert!(
        setup.contains("command -v sqlite3 >/dev/null 2>&1 || need_install=true"),
        "the shared Rust setup must detect a missing sqlite3 CLI"
    );
    assert!(
        setup.contains(
            r#"packages="build-essential pkg-config ripgrep sqlite3 libssl-dev libdbus-1-dev""#
        ),
        "the shared Rust setup must install sqlite3 for cross-process WAL and stress tests"
    );
}

#[test]
fn linux_smoke_artifact_uses_a_pinned_compatible_runtime() {
    let workflow = include_str!("../.github/workflows/ci.yml");
    let binary_smoke_build = workflow_job_block(workflow, "binary-smoke-build");
    let mcp_smoke = workflow_job_block(workflow, "mcp-smoke");

    assert!(
        binary_smoke_build.contains("runs-on: ubuntu-24.04"),
        "the reusable Linux smoke binary must be built on the oldest supported smoke runtime"
    );
    assert!(
        mcp_smoke.contains("runs-on: ubuntu-24.04"),
        "the MCP consumer must run on the same pinned Ubuntu runtime as the binary producer"
    );
    assert!(
        binary_smoke_build.contains("name: axon-linux-smoke")
            && mcp_smoke.contains("name: axon-linux-smoke"),
        "the producer and MCP consumer must share the same smoke artifact"
    );
}

#[test]
/// taplo used to be installed as `cargo:taplo-cli` through mise, which compiled
/// it from source on every run and therefore needed a Rust toolchain staged
/// first. It is now a pinned prebuilt binary, so the job must carry neither —
/// installing Rust here again would restore the cost this replaced.
fn toml_fmt_uses_a_pinned_prebuilt_taplo() {
    let workflow = include_str!("../.github/workflows/ci.yml");
    let toml_fmt = workflow_job_block(workflow, "toml-fmt");

    assert!(
        !toml_fmt.contains("dtolnay/rust-toolchain") && !toml_fmt.contains("setup-rust-kache"),
        "toml-fmt must not stage a Rust toolchain: taplo is a prebuilt binary"
    );
    assert!(
        !toml_fmt.contains("uses: jdx/mise-action"),
        "taplo must not be compiled from source via the mise cargo backend"
    );
    assert!(
        toml_fmt.contains("sha256="),
        "the taplo download must be checksum-pinned"
    );
    assert!(
        toml_fmt.contains("taplo") && toml_fmt.contains("version=\"0.10.0\""),
        "the taplo release must be version-pinned"
    );
}

#[test]
fn rust_ci_uses_the_repository_toolchain_pin() {
    let toolchain = include_str!("../rust-toolchain.toml");
    let channel = toolchain
        .lines()
        .find_map(|line| line.trim().strip_prefix("channel = \""))
        .and_then(|value| value.strip_suffix('"'))
        .expect("rust-toolchain.toml channel");
    let setup = include_str!("../.github/actions/setup-rust-kache/action.yml");
    assert!(
        setup.contains(&format!("default: \"{channel}\"")),
        "the shared Rust action must default to rust-toolchain.toml's channel"
    );
    for workflow in [
        include_str!("../.github/workflows/ci.yml"),
        include_str!("../.github/workflows/release.yml"),
        include_str!("../.github/workflows/palette-release.yml"),
    ] {
        for line in workflow
            .lines()
            .filter(|line| line.trim_start().starts_with("toolchain:"))
        {
            assert!(
                line.contains(channel),
                "explicit CI toolchain must match {channel}: {line}"
            );
        }
    }
}

#[test]
fn arm_release_build_does_not_use_the_x86_64_cache_program() {
    let workflow = include_str!("../.github/workflows/release.yml");
    let arm = workflow_job_block(workflow, "axon-linux-arm64");
    assert!(arm.contains("runs-on: ubuntu-24.04-arm"));
    assert!(
        arm.contains("enable-cache: \"false\""),
        "setup-rust-kache installs an x86_64 program, which can't start on ARM"
    );
}

#[test]
fn release_builds_embed_the_key_that_axon_update_needs() {
    let workflow = include_str!("../.github/workflows/release.yml");
    for job in ["axon-linux", "axon-linux-arm64", "axon-windows"] {
        let block = workflow_job_block(workflow, job);
        let build = block
            .split("run: cargo build --release --locked --bin axon")
            .nth(1)
            .and_then(|rest| rest.split("- name:").next())
            .expect("release build step");
        assert!(
            build.contains("AXON_UPDATE_MINISIGN_PUBKEY: ${{ vars.AXON_UPDATE_MINISIGN_PUBKEY }}"),
            "{job}: `axon update` refuses every download when no key is built in"
        );
    }
}

/// The first signed build of 7.5.11 ran for 40 minutes before minisign 0.11
/// refused a key of a newer kind.
#[test]
fn release_checks_the_public_key_before_it_builds() {
    let workflow = include_str!("../.github/workflows/release.yml");
    let resolve = workflow_job_block(workflow, "resolve-release");
    assert!(resolve.contains("=~ ^RW[A-Za-z0-9+/]{54}$ ]]"));
    for job in ["axon-linux", "axon-linux-arm64", "axon-windows"] {
        assert!(
            workflow_job_block(workflow, job).contains("resolve-release"),
            "{job} must wait for the key check"
        );
    }
}

#[test]
fn windows_installer_test_does_not_leak_the_expected_failure() {
    let script = include_str!("../scripts/test-install-windows.ps1");
    assert!(
        script.trim_end().ends_with("\nexit 0"),
        "the installer is meant to fail inside this test, and pwsh passes its exit code on"
    );
}

#[test]
fn kache_wrapper_uses_a_verified_absolute_path() {
    let setup = include_str!("../.github/actions/setup-rust-kache/action.yml");
    assert!(
        setup.contains(r#"kache_bin="$(command -v kache)""#)
            && setup.contains(r#"kache_bin="$(readlink -f "$kache_bin")""#),
        "the shared Rust setup must resolve the installed wrapper to an absolute path"
    );
    assert!(
        setup.contains(r#"echo "RUSTC_WRAPPER=$kache_bin""#)
            && setup.contains(r#"echo "CARGO_BUILD_RUSTC_WRAPPER=$kache_bin""#),
        "Cargo wrapper variables must use the verified executable path"
    );
    assert!(
        !setup.contains(r#"echo "RUSTC_WRAPPER=kache""#)
            && !setup.contains(r#"echo "CARGO_BUILD_RUSTC_WRAPPER=kache""#),
        "the shared Rust setup must not rely on repeated PATH lookup for the wrapper"
    );
}

#[test]
fn kache_daemon_probe_is_pipefail_safe() {
    let setup = include_str!("../.github/actions/setup-rust-kache/action.yml");
    assert!(
        setup.contains("status=\"$(kache daemon status 2>&1)\""),
        "the daemon probe must capture the complete status output before matching"
    );
    assert!(
        !setup.contains("kache daemon status 2>&1 | grep -q"),
        "grep -q must not SIGPIPE the status command under pipefail"
    );
}

#[test]
fn pull_request_workflows_never_use_persistent_runner_pools() {
    for (name, workflow) in [
        ("ci", include_str!("../.github/workflows/ci.yml")),
        (
            "compose-smoke",
            include_str!("../.github/workflows/compose-smoke.yml"),
        ),
    ] {
        assert!(
            workflow.contains("pull_request:"),
            "{name} must remain a PR workflow"
        );
        assert!(
            !workflow.lines().any(|line| {
                let line = line.trim();
                line.starts_with("runs-on:")
                    && (line.contains("ci-pool-") || line.contains("self-hosted"))
            }),
            "PR-reachable workflow {name} must use disposable hosted runners"
        );
    }
}

#[test]
fn release_resolves_a_canonical_tag_before_build_and_isolates_signing() {
    let workflow = include_str!("../.github/workflows/release.yml");
    let resolve = workflow_job_block(workflow, "resolve-release");
    let linux = workflow_job_block(workflow, "axon-linux");
    let signing = workflow_job_block(workflow, "sign-linux");
    let resolve = active_workflow_content(resolve);
    let linux = active_workflow_content(linux);
    let signing = active_workflow_content(signing);

    assert!(resolve.contains("^v[0-9]+\\.[0-9]+\\.[0-9]+$"));
    assert!(resolve.contains("refs/tags/$tag"));
    assert!(resolve.contains("[[ \"$commit\" == \"$EVENT_SHA\" ]]"));
    assert!(!linux.contains("needs.resolve-release.outputs.commit"));
    assert!(!linux.contains("SIGNING_KEY"));
    assert!(!signing.contains("actions/checkout@"));
    assert!(signing.contains("environment: release-signing"));
    assert!(signing.contains("SIGNING_KEY: ${{ secrets.SIGNING_KEY }}"));
    assert!(!resolve.contains("if: false") && !signing.contains("if: false"));
}

#[test]
fn workflow_actions_are_immutably_pinned() {
    for path in [
        ".github/workflows/ci.yml",
        ".github/workflows/codeql.yml",
        ".github/workflows/docker-image.yml",
        ".github/workflows/release.yml",
        ".github/workflows/release-please.yml",
        ".github/actions/setup-rust-kache/action.yml",
    ] {
        let workflow = fs::read_to_string(path).expect("read workflow");
        for line in workflow
            .lines()
            .filter(|line| line.trim_start().starts_with("uses:"))
        {
            let reference = line
                .split('#')
                .next()
                .unwrap_or(line)
                .trim()
                .strip_prefix("uses:")
                .expect("uses prefix")
                .trim();
            if reference.starts_with("./") {
                continue;
            }
            let revision = reference.rsplit_once('@').map(|(_, rev)| rev).unwrap_or("");
            assert!(
                revision.len() == 40 && revision.bytes().all(|byte| byte.is_ascii_hexdigit()),
                "{} has mutable action reference {reference}",
                path
            );
        }
    }
}

#[test]
fn ci_has_lightweight_plugin_docs_and_candidate_secret_gates() {
    let workflow = include_str!("../.github/workflows/ci.yml");
    let contracts = workflow_job_block(workflow, "lightweight-contracts");
    assert!(!contracts.contains("cargo install"));
    assert!(!contracts.contains("just "));
    assert!(contracts.contains("python3 scripts/validate_plugin.py"));
    assert!(contracts.contains("scripts/test-axon-env.sh"));
    assert!(contracts.contains("python3 scripts/test_operational_docs.py"));
    assert!(contracts.contains("check-doc-contracts"));
    assert!(contracts.contains("check-secrets --tree"));
    assert!(!contracts.contains("cargo test --workspace"));
}

#[test]
fn operational_test_entrypoints_are_cataloged_and_required_tests_are_dispatched() {
    let justfile = include_str!("../Justfile");
    let workflow = include_str!("../.github/workflows/ci.yml");
    for path in [
        "scripts/test-axon-env.sh",
        "scripts/test-bench-source-pipeline.sh",
        "scripts/test-chrome-extension-agent-os.sh",
        "scripts/test-evaluate-retrieval.sh",
        "scripts/test-install-behavior.sh",
        "scripts/test-mcp-tasks-wire.py",
        "scripts/test-mlx-metrics.py",
        "scripts/test_mcp_doc_renderer.py",
        "scripts/test_qdrant_quality.py",
        "scripts/test_qdrant_tune.py",
        "scripts/test_tei_tune.py",
    ] {
        assert!(
            justfile.contains(&format!("# test-catalog: {path} ")),
            "uncataloged {path}"
        );
    }
    let contracts = workflow_job_block(workflow, "lightweight-contracts");
    assert!(!contracts.contains("just operational-test-contracts"));
    for required in [
        "scripts/test-axon-env.sh",
        "scripts/test-bench-source-pipeline.sh",
        "scripts/test-install-behavior.sh",
        "python3 scripts/test_mcp_doc_renderer.py",
        "python3 scripts/test_operational_docs.py",
    ] {
        assert!(
            contracts.contains(required),
            "CI does not dispatch {required}"
        );
    }
}

#[test]
fn ci_has_changed_path_classifier_and_stable_gate() {
    let workflow = include_str!("../.github/workflows/ci.yml");
    assert!(
        workflow.contains("changes:"),
        "CI must define a changes job"
    );
    assert!(
        workflow.contains("scripts/ci/changed_paths.py"),
        "CI must use the tested changed path classifier"
    );
    assert!(workflow.contains("ci-gate:"), "CI must expose ci-gate");
    assert!(
        !workflow.contains("production-gate:"),
        "production-gate should be replaced by ci-gate so branch protection has one clear required check"
    );
}

#[test]
fn windows_platform_smoke_executes_secure_directory_identity_tests() {
    let workflow = include_str!("../.github/workflows/e2e-platform-smoke.yml");
    let remaining = workflow
        .split_once("- name: Test Windows secure directory identity")
        .expect("native Windows identity tests must run, not only compile")
        .1;
    let step = remaining
        .split_once("- name:")
        .map_or(remaining, |(step, _)| step);
    assert!(step.contains("runner.os == 'Windows'"));
    assert!(step.contains("RUST_MIN_STACK: 8388608"));
    assert!(step.contains("cargo test -p axon-services --lib --locked non_unix::tests"));
}

#[test]
fn performance_guides_use_current_configuration_and_execution_contracts() {
    let guide = include_str!("../docs/operations/performance.md");
    for stale in [
        "`workers.",
        "[workers.",
        "`scrape.max-sitemaps`",
        "`search.collection`",
        "`qdrant.",
    ] {
        assert!(!guide.contains(stale), "obsolete performance knob {stale}");
    }
    for canonical in [
        "pipeline.unified-worker-concurrency",
        "pipeline.max-active-source-jobs",
        "pipeline.embed-doc-timeout-secs",
        "server.default-collection",
        "providers.vector.payload-index-parallelism",
        "[crawl.adaptive-concurrency]",
    ] {
        assert!(
            guide.contains(canonical),
            "missing canonical knob {canonical}"
        );
    }
    let boundaries = include_str!("../docs/guides/pipeline-performance-boundaries.md");
    assert!(!boundaries.contains("`--local`"));
    assert!(boundaries.contains("isolated data directory"));
}

#[test]
fn repository_contract_keeps_pinned_validation_on_available_hosted_runners() {
    let workflow = include_str!("../.github/workflows/repository-contract.yml");
    assert_eq!(workflow.matches("runs-on: ubuntu-latest").count(), 2);
    assert!(!workflow.contains("runs-on: ci-pool-ops"));
    assert!(workflow.contains("repository: dinglebear-ai/workflows"));
    assert!(workflow.contains("ref: d1a41a7af9c41189e0f1062234364f5814bda99d"));
    assert!(workflow.contains("python3 target/scripts/check_repository_contract.py"));
    assert!(workflow.contains("--implementation workflow-library/scripts/fleet_contract.py"));
    assert!(
        workflow.contains(
            "python3 -m unittest discover -s target/tests -p test_repository_contract.py"
        )
    );
    assert!(workflow.contains("--repo target"));
    assert!(workflow.contains("--profile rust"));
    assert_eq!(workflow.matches("persist-credentials: false").count(), 2);
    assert!(!workflow.contains("secrets: inherit"));
    assert!(workflow.contains("RESULT: ${{ needs.contract.result }}"));
    assert!(workflow.contains("if [[ \"$RESULT\" != \"success\" ]]"));
}

#[test]
fn non_required_automation_does_not_repeat_on_unrelated_events() {
    let sessions = include_str!("../.github/workflows/session-log-automerge.yml");
    assert!(sessions.contains("paths:\n      - docs/sessions/**"));

    let contract = include_str!("../.github/workflows/repository-contract.yml");
    let triggers = contract
        .split_once("on:\n")
        .expect("repository contract triggers")
        .1
        .split_once("\n\nconcurrency:")
        .expect("repository contract concurrency boundary")
        .0;
    assert!(triggers.contains("pull_request:"));
    assert!(triggers.contains("workflow_dispatch:"));
    assert!(!triggers.contains("push:"));
}

#[test]
fn main_push_triggers_skip_non_code_changes_before_allocating_runners() {
    let ci = include_str!("../.github/workflows/ci.yml");
    assert!(ci.contains("- \"!**/*.md\""));
    assert!(ci.contains("- \"README.md\""));
    assert!(ci.contains("- \"CHANGELOG.md\""));
    assert!(ci.contains("- \"!docs/**\""));
    assert!(ci.contains("- \"docs/reference/**\""));
    assert!(ci.contains("- \"!docs/sessions/**\""));
    assert!(ci.contains("- \"!.agents/**\""));
    assert!(ci.contains("- \"!plugins/**\""));

    let codeql = include_str!("../.github/workflows/codeql.yml");
    for pattern in [
        "**/*.js",
        "**/*.ts",
        "**/*.py",
        "**/*.rs",
        "**/*.kt",
        ".github/workflows/**",
    ] {
        assert!(
            codeql.contains(&format!("- \"{pattern}\"")),
            "CodeQL push paths must include {pattern}"
        );
    }
    assert!(!codeql.contains("- \"docs/**\""));
}

#[test]
fn ci_gate_covers_expensive_and_contract_jobs() {
    let workflow = include_str!("../.github/workflows/ci.yml");
    let gate = workflow_job_block(workflow, "ci-gate");
    for job in [
        "rust-contracts",
        "ci-contracts",
        "aurora-primitive-inventory",
        "android",
        "toml-fmt",
        "lefthook-pre-commit-speed",
        "palette-tauri",
        "palette-tauri-android",
        "windows-check",
        "windows-build",
        "web-panel",
        "chrome-extension",
        "clippy",
        "test",
        "security",
        "mcp-smoke",
        "live-rag-pr",
        "binary-smoke-build",
        "binary-smoke",
    ] {
        assert!(
            gate.contains(&format!("- {job}")),
            "ci-gate must need {job}"
        );
        assert!(
            gate.contains(&format!("require_success_or_intentional_skip {job}")),
            "ci-gate must verify {job}"
        );
    }
    assert!(gate.contains("require_success changes"));
    assert!(
        !gate.contains("success|skipped"),
        "ci-gate must not accept an unexplained skipped required job"
    );
}

#[test]
fn ci_jobs_and_gate_consume_the_same_route_outputs() {
    let workflow = include_str!("../.github/workflows/ci.yml");
    let changes = workflow_job_block(workflow, "changes");
    let gate = workflow_job_block(workflow, "ci-gate");
    let routes = [
        ("rust-contracts", "run_rust_contracts"),
        ("ci-contracts", "run_ci_contracts"),
        ("aurora-primitive-inventory", "run_aurora_inventory"),
        ("android", "run_android"),
        ("toml-fmt", "run_toml_fmt"),
        ("lefthook-pre-commit-speed", "run_lefthook_speed"),
        ("palette-tauri", "run_palette"),
        ("palette-tauri-android", "run_palette"),
        ("windows-check", "run_windows_check"),
        ("windows-build", "run_windows_build"),
        ("web-panel", "run_web"),
        ("chrome-extension", "run_chrome"),
        ("clippy", "run_clippy"),
        ("test", "run_test"),
        ("security", "run_security"),
        ("mcp-smoke", "run_mcp_smoke"),
        ("live-rag-pr", "run_live_rag"),
        ("binary-smoke-build", "run_binary_smoke_build"),
        ("binary-smoke", "run_binary_smoke"),
    ];

    for (job_name, route) in routes {
        let job = workflow_job_block(workflow, job_name);
        let route_reference = format!("needs.changes.outputs.{route}");
        assert!(
            job.contains(&route_reference),
            "{job_name} must consume {route}"
        );
        assert!(
            gate.contains(&format!(
                "require_success_or_intentional_skip {job_name} \"${{{{ needs.{job_name}.result }}}}\" \"${{{{ needs.changes.outputs.{route} }}}}\""
            )),
            "ci-gate must consume the same {route} decision as {job_name}"
        );
        assert!(
            changes.contains(&format!("{route}: ${{{{ steps.routes.outputs.{route} }}}}")),
            "changes must export {route} from the shared route step"
        );
    }
}

#[test]
fn live_rag_uses_a_dynamic_tei_host_port() {
    let workflow = include_str!("../.github/workflows/ci.yml");
    let live_rag = workflow_job_block(workflow, "live-rag-pr");
    assert!(live_rag.contains("needs: [changes]"));
    assert!(live_rag.contains("needs.changes.outputs.run_live_rag == 'true'"));
    assert!(!workflow.contains("  rag-changes:"));
    assert!(live_rag.contains("-p 127.0.0.1::80"));
    assert!(live_rag.contains("docker port axon-tei 80/tcp"));
    assert!(live_rag.contains("echo \"TEI_URL=http://127.0.0.1:$tei_port\""));
    assert!(
        !live_rag.contains("-p 52000:80"),
        "hosted runners must not assume the production TEI port is free"
    );
}

#[test]
fn ci_runs_docs_and_chrome_contract_checks() {
    let workflow = include_str!("../.github/workflows/ci.yml");
    let contracts = workflow_job_block(workflow, "rust-contracts");
    let gate = workflow_job_block(workflow, "ci-gate");
    assert!(contracts.contains("generated-contracts check"));
    assert!(!contracts.contains("schemas generate --check"));
    assert!(!contracts.contains("docs generate --check"));
    assert!(contracts.contains("needs.changes.outputs.run_rust_contracts == 'true'"));
    assert!(
        !contracts.contains("needs.changes.outputs.docs == 'true'"),
        "prose-only docs must not compile rust-contracts"
    );

    let chrome = workflow_job_block(workflow, "chrome-extension");
    assert!(chrome.contains("needs.changes.outputs.run_chrome == 'true'"));
    assert!(chrome.contains("npm test --prefix apps/chrome-extension"));

    assert!(
        !contracts.contains("needs.changes.outputs.chrome == 'true'"),
        "Chrome-only source changes must not compile the Rust contract workspace"
    );
    assert!(gate.contains("require_success_or_intentional_skip chrome-extension"));

    let changes = workflow_job_block(workflow, "changes");
    assert!(changes.contains("steps.classify.outputs.version_files == 'true'"));
}

#[test]
fn generated_contracts_refresh_before_commit_and_ci_stays_read_only() {
    let workflow = include_str!("../.github/workflows/ci.yml");
    let contracts = workflow_job_block(workflow, "rust-contracts");
    let lefthook = include_str!("../lefthook.yml");
    let refresher = include_str!("../scripts/refresh_generated_contracts_staged.py");

    assert!(
        contracts.contains("python3 scripts/refresh_generated_contracts_staged.py --self-test"),
        "CI must exercise the staged-path classifier without mutating the checkout"
    );
    assert!(contracts.contains("generated-contracts check"));
    assert!(
        !contracts.contains("contents: write") && !contracts.contains("git push"),
        "CI must remain a read-only generated-contract drift backstop"
    );
    assert!(
        lefthook.contains("pre-commit:\n  parallel: false")
            && lefthook.contains("generated-contracts:")
            && lefthook.contains("python3 scripts/refresh_generated_contracts_staged.py"),
        "pre-commit must refresh generated contracts serially before the commit is created"
    );
    for invariant in [
        r#""generated-contracts","#,
        r#"return ["git", f"--git-dir={git_dir}", f"--work-tree={ROOT}"]"#,
        r#"git_prefix(), "add", "-A""#,
        "generated-contract refresh is not idempotent",
        "generated-contract refresh changed paths outside the generated-output allowlist",
    ] {
        assert!(
            refresher.contains(invariant),
            "generated-contract refresher must preserve invariant: {invariant}"
        );
    }
}

#[test]
fn ci_app_and_web_jobs_use_narrow_impact_categories() {
    let workflow = include_str!("../.github/workflows/ci.yml");
    let aurora = workflow_job_block(workflow, "aurora-primitive-inventory");
    assert!(aurora.contains("needs.changes.outputs.run_aurora_inventory == 'true'"));
    assert!(!aurora.contains("needs.changes.outputs.docs == 'true'"));

    let web = workflow_job_block(workflow, "web-panel");
    assert!(web.contains("needs.changes.outputs.run_web == 'true'"));
    assert!(
        !web.contains("needs.changes.outputs.release == 'true'"),
        "a manifest/release-contract change must not rebuild the web panel"
    );
}

#[test]
fn required_codeql_is_not_variable_gated() {
    // The Claude Code Review workflow was removed (org move broke its app token);
    // only codeql remains among the always-run required contract workflows.
    let codeql = include_str!("../.github/workflows/codeql.yml");
    assert!(!codeql.contains("AXON_ENABLE_HEAVY_CI"));
    assert!(!codeql.contains("TEMP(refactor)"));
    assert!(codeql.contains("require_success analyze"));
    assert!(!codeql.contains("success|skipped"));
    assert!(
        !codeql.contains("runs-on: [self-hosted, unraid]"),
        "CodeQL must not consume the self-hosted Rust runner pool"
    );
}

#[test]
fn compose_and_docker_workflows_use_changed_path_classifier() {
    let compose = include_str!("../.github/workflows/compose-smoke.yml");
    let docker = include_str!("../.github/workflows/docker-image.yml");
    assert!(compose.contains("scripts/ci/changed_paths.py"));
    assert!(compose.contains("AXON_CHANGED_PATHS"));
    assert!(compose.contains("github.event.pull_request.base.sha"));
    assert!(compose.contains("git show \"${{ github.event.pull_request.base.sha }}:$classifier\""));
    assert!(compose.contains("python3 \"$AXON_CHANGED_PATHS\""));
    assert!(compose.contains("needs.changes.outputs.compose == 'true'"));
    // image-build-smoke runs a full in-container cargo build, so it is gated on
    // the narrow `docker_build` output (real image inputs only) rather than the
    // broad `docker` output, which any rust/web change would have set.
    assert!(compose.contains("needs.changes.outputs.docker_build == 'true'"));
    assert!(compose.contains("compose-smoke-gate:"));
    assert!(compose.contains("require_success_or_intentional_skip compose-config"));
    assert!(compose.contains("require_success_or_intentional_skip image-build-smoke"));
    assert!(docker.contains("scripts/ci/changed_paths.py"));
    assert!(docker.contains("AXON_CHANGED_PATHS"));
    assert!(docker.contains("python3 \"$AXON_CHANGED_PATHS\""));
    assert!(docker.contains("needs.changes.outputs.docker == 'true'"));
    assert!(docker.contains("startsWith(github.ref, 'refs/tags/v')"));
}

#[test]
fn codeql_workflow_routes_language_matrix_by_changed_paths() {
    let workflow = include_str!("../.github/workflows/codeql.yml");
    assert!(workflow.contains("scripts/ci/changed_paths.py"));
    assert!(workflow.contains("AXON_CHANGED_PATHS"));
    assert!(workflow.contains("github.event.pull_request.base.sha"));
    assert!(
        workflow.contains("git show \"${{ github.event.pull_request.base.sha }}:$classifier\"")
    );
    assert!(workflow.contains("args.output.write_text"));
    assert!(workflow.contains("python3 \"$AXON_CHANGED_PATHS\""));
    assert!(
        !workflow.contains("source changed-paths.out"),
        "CodeQL must not source classifier output as shell"
    );
    assert!(workflow.contains("codeql_actions"));
    assert!(workflow.contains("codeql_javascript_typescript"));
    assert!(workflow.contains("codeql_python"));
    assert!(workflow.contains("codeql_rust"));
    assert!(workflow.contains("codeql_java_kotlin"));
    assert!(workflow.contains("fromJson(needs.changes.outputs.matrix)"));
    assert!(workflow.contains("has_work: ${{ steps.matrix.outputs.has_work }}"));
    assert!(workflow.contains("if: ${{ needs.changes.outputs.has_work == 'true' }}"));
    assert!(workflow.contains("codeql-gate:"));
    assert!(workflow.contains("analyze=skipped (no changed CodeQL language)"));
}

#[test]
fn codeql_pull_requests_scan_every_default_branch_configuration() {
    let workflow = include_str!("../.github/workflows/codeql.yml");
    assert!(workflow.contains("FULL_PR_SCAN: ${{ github.event_name == 'pull_request' }}"));
    assert_eq!(
        workflow.matches("$full_pr == \"true\" or").count(),
        5,
        "every configured CodeQL language must run on pull requests so GitHub's native completeness check can compare the PR with main"
    );
}

#[test]
fn timing_report_supports_before_after_sha_comparison() {
    let workflow = include_str!("../.github/workflows/ci-timing-report.yml");
    let script = include_str!("../scripts/ci/report_workflow_timings.py");
    assert!(workflow.contains("baseline_sha:"));
    assert!(workflow.contains("candidate_sha:"));
    assert!(workflow.contains("$GITHUB_STEP_SUMMARY"));
    assert!(workflow.contains("retention-days: 90"));
    assert!(script.contains("Runner time is the sum of non-skipped job durations"));
    assert!(script.contains("--sha"));
    assert!(script.contains("--recent"));
    assert!(script.contains(".github/workflows/"));
    assert!(script.contains("workflow.get(\"state\") == \"active\""));
    assert!(script.contains("not run"));
    assert!(script.contains("| 0 | — | — | — |"));
}

#[test]
fn release_builds_web_assets_once_for_both_native_targets() {
    let workflow = include_str!("../.github/workflows/release.yml");
    let web = workflow_job_block(workflow, "web-assets");
    assert_eq!(workflow.matches("npm ci && npm run build").count(), 1);
    assert!(web.contains("name: axon-release-web-assets"));
    for job_name in ["axon-linux", "axon-windows"] {
        let job = workflow_job_block(workflow, job_name);
        assert!(job.contains("needs: [resolve-release, web-assets]"));
        assert!(job.contains("name: axon-release-web-assets"));
        assert!(!job.contains("npm ci"));
    }
}

#[test]
fn release_web_assets_do_not_cache_code_from_a_resolved_commit() {
    let workflow = include_str!("../.github/workflows/release.yml");
    let web = workflow_job_block(workflow, "web-assets");

    assert!(web.contains("uses: actions/setup-node@"));
    assert!(
        !web.contains("cache: npm") && !web.contains("cache-dependency-path:"),
        "release builds execute a resolved commit and must not populate a shared npm cache"
    );
}

#[test]
fn release_capability_smokes_provide_required_provider_endpoints() {
    let workflow = include_str!("../.github/workflows/release.yml");
    for job_name in ["axon-linux", "axon-windows"] {
        let job = workflow_job_block(workflow, job_name);
        let smoke = job
            .split("- name: Verify release acquisition capabilities")
            .nth(1)
            .expect("release job has a capability smoke")
            .split("- name: Package")
            .next()
            .expect("capability smoke precedes packaging");
        assert!(
            smoke.contains("TEI_URL: http://127.0.0.1:1"),
            "{job_name} capability smoke must satisfy Config without a live TEI service"
        );
        assert!(
            smoke.contains("QDRANT_URL: http://127.0.0.1:1"),
            "{job_name} capability smoke must satisfy Config without a live Qdrant service"
        );
    }
}

#[test]
fn release_dispatch_builds_and_publishes_the_exact_existing_tag() {
    let workflow = include_str!("../.github/workflows/release.yml");
    let producer = include_str!("../.github/workflows/release-please.yml");
    assert!(workflow.contains("release_tag:"));
    assert_eq!(workflow.matches("ref: main").count(), 1);
    assert!(workflow.contains("EVENT_SHA: ${{ github.sha }}"));
    assert!(workflow.contains("[[ \"$commit\" == \"$EVENT_SHA\" ]]"));
    assert!(workflow.contains("git merge-base --is-ancestor \"$commit\" origin/main"));
    assert!(producer.contains("gh workflow run \"$workflow\" --ref \"$tag\" -f publish=true"));
    assert!(workflow.contains("$EVENT_REF\" == refs/tags/v*"));
    assert!(workflow.contains("tag=\"$EVENT_TAG\""));
    assert!(workflow.contains("^v[0-9]+\\.[0-9]+\\.[0-9]+$"));
    assert_eq!(
        workflow
            .matches("tag=\"${{ needs.resolve-release.outputs.tag }}\"")
            .count(),
        1,
        "the atomic release upload must target the requested release"
    );
}

#[test]
fn release_artifact_actions_are_immutable_and_renovate_managed() {
    let workflows = [
        include_str!("../.github/workflows/release.yml"),
        include_str!("../.github/workflows/palette-release.yml"),
        include_str!("../.github/workflows/auto-tag.yml"),
    ];
    for workflow in workflows {
        assert!(!workflow.contains("actions/upload-artifact@v5"));
        assert!(!workflow.contains("actions/download-artifact@v5"));
        for line in workflow.lines().filter(|line| {
            line.contains("actions/upload-artifact@") || line.contains("actions/download-artifact@")
        }) {
            let revision = line
                .split_once('@')
                .expect("artifact action revision")
                .1
                .split_whitespace()
                .next()
                .expect("artifact action SHA");
            assert_eq!(
                revision.len(),
                40,
                "artifact action must use a full commit SHA: {line}"
            );
            assert!(revision.bytes().all(|byte| byte.is_ascii_hexdigit()));
        }
    }

    let renovate = include_str!("../renovate.json");
    assert!(renovate.contains(r#""matchManagers": ["github-actions"]"#));
    assert!(renovate.contains(r#""pinDigests": true"#));
}

#[test]
fn palette_android_ci_builds_arm64_apk_with_pinned_mobile_toolchain() {
    let ci = workflow_job_block(
        include_str!("../.github/workflows/ci.yml"),
        "palette-tauri-android",
    );
    // GitHub-hosted while the ci-runner-farm standalone migration is in
    // flight (see the matching comment in ci.yml); restore the
    // `runs-on: ci-pool-system` assertion when the job moves back.
    assert!(ci.contains("runs-on: ubuntu-latest"));
    assert!(ci.contains("targets: aarch64-linux-android"));
    assert!(ci.contains("java-version: \"21\""));
    assert!(ci.contains(r#""ndk;28.2.13676358""#));
    assert!(ci.contains("tauri android init --ci --skip-targets-install"));
    assert!(ci.contains("tauri android build --debug --target aarch64 --apk --ci"));
    assert!(ci.contains("app-universal-debug.apk"));
}

#[test]
fn palette_release_builds_and_signs_android_apk_and_aab() {
    let release = include_str!("../.github/workflows/palette-release.yml");
    let android = workflow_job_block(release, "palette-android");
    assert!(android.contains(
        "aarch64-linux-android,armv7-linux-androideabi,i686-linux-android,x86_64-linux-android"
    ));
    assert!(android.contains(r#""ndk;28.2.13676358""#));
    assert!(android.contains("tauri android init"));
    assert!(android.contains("--apk --aab --ci --config src-tauri/tauri.ci.conf.json"));
    assert!(android.contains("ANDROID_KEYSTORE_BASE64"));
    assert!(android.contains("apksigner"));
    assert!(android.contains("jarsigner"));
    assert!(android.contains("Palette Android publishing requires Android keystore secrets"));
    assert!(android.contains("-unsigned.apk"));
    assert!(android.contains("-unsigned.aab"));

    let publish = workflow_job_block(release, "publish");
    assert!(publish.contains("needs: [version, palette-linux, palette-windows, palette-android]"));
    assert!(publish.contains("axon-palette-android-$version.apk"));
    assert!(publish.contains("axon-palette-android-$version.aab"));
}

#[test]
fn palette_builds_frontend_once_per_ci_or_release_run() {
    let ci = workflow_job_block(include_str!("../.github/workflows/ci.yml"), "palette-tauri");
    assert_eq!(
        ci.matches("run: pnpm --dir apps/palette-tauri vite:build")
            .count(),
        1
    );
    assert!(ci.contains("--config src-tauri/tauri.ci.conf.json"));

    let release = include_str!("../.github/workflows/palette-release.yml");
    let frontend = workflow_job_block(release, "frontend");
    assert_eq!(
        release
            .matches("run: pnpm --dir apps/palette-tauri vite:build")
            .count(),
        1
    );
    assert!(frontend.contains("name: axon-palette-frontend"));
    for job_name in ["palette-linux", "palette-windows", "palette-android"] {
        let job = workflow_job_block(release, job_name);
        assert!(job.contains("needs: [version, frontend]"));
        assert!(job.contains("name: axon-palette-frontend"));
        assert!(job.contains("--config src-tauri/tauri.ci.conf.json"));
    }

    let overlay = include_str!("../apps/palette-tauri/src-tauri/tauri.ci.conf.json");
    assert!(overlay.contains(r#""beforeBuildCommand": null"#));
}

#[test]
fn ci_workflow_runs_changed_path_classifier_from_trusted_base_when_available() {
    let workflow = include_str!("../.github/workflows/ci.yml");
    assert!(workflow.contains("AXON_CHANGED_PATHS"));
    assert!(workflow.contains("github.event.pull_request.base.sha"));
    assert!(
        workflow.contains("git show \"${{ github.event.pull_request.base.sha }}:$classifier\"")
    );
    assert!(workflow.contains("python3 \"$AXON_CHANGED_PATHS\""));
    assert!(
        !workflow.contains("python3 scripts/ci/changed_paths.py"),
        "CI should call the prepared trusted classifier path"
    );
}

fn lefthook_command_runs(yaml: &str) -> Vec<(String, String, String)> {
    let lines = yaml.lines().collect::<Vec<_>>();
    let mut commands = Vec::new();
    let mut stage = String::new();
    let mut index = 0;

    while index < lines.len() {
        let line = lines[index];
        if !line.starts_with(' ') && line.ends_with(':') {
            stage = line.trim_end_matches(':').to_owned();
            index += 1;
            continue;
        }

        let trimmed = line.trim();
        if line.starts_with("    ")
            && !line.starts_with("      ")
            && trimmed.ends_with(':')
            && trimmed != "commands:"
        {
            let name = trimmed.trim_end_matches(':').to_owned();
            let mut run = String::new();
            index += 1;
            while index < lines.len() {
                let candidate = lines[index];
                let candidate_trimmed = candidate.trim();
                if !candidate.starts_with(' ')
                    || (candidate.starts_with("    ")
                        && !candidate.starts_with("      ")
                        && candidate_trimmed.ends_with(':'))
                {
                    break;
                }

                if let Some(inline) = candidate.strip_prefix("      run:") {
                    let inline = inline.trim();
                    if !inline.is_empty() && inline != ">" && inline != "|" {
                        run.push_str(inline);
                    }
                    index += 1;
                    while index < lines.len() && lines[index].starts_with("        ") {
                        if !run.is_empty() {
                            run.push(' ');
                        }
                        run.push_str(lines[index].trim());
                        index += 1;
                    }
                    continue;
                }
                index += 1;
            }
            commands.push((stage.clone(), name, run));
            continue;
        }
        index += 1;
    }

    commands
}

#[cfg(unix)]
fn git_output(cwd: &Path, args: &[&str]) -> Output {
    command_without_git_local_env("git")
        .current_dir(cwd)
        .args(args)
        .output()
        .unwrap_or_else(|error| panic!("failed to run git {args:?}: {error}"))
}

#[cfg(unix)]
fn assert_git_success(cwd: &Path, args: &[&str]) {
    let output = git_output(cwd, args);
    assert!(
        output.status.success(),
        "git {args:?} failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[cfg(unix)]
fn git_stdout(cwd: &Path, args: &[&str]) -> String {
    let output = git_output(cwd, args);
    assert!(
        output.status.success(),
        "git {args:?} failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).expect("Git output is UTF-8")
}

fn workflow_job_block<'a>(workflow: &'a str, job_name: &str) -> &'a str {
    let marker = format!("\n  {job_name}:\n");
    let start = workflow
        .find(&marker)
        .unwrap_or_else(|| panic!("missing workflow job {job_name}"));
    let rest = &workflow[start + marker.len()..];
    let end = rest
        .lines()
        .scan(0, |offset, line| {
            let line_start = *offset;
            *offset += line.len() + 1;
            Some((line_start, line))
        })
        .find_map(|(offset, line)| {
            if line.starts_with("  ") && !line.starts_with("    ") {
                Some(offset)
            } else {
                None
            }
        })
        .unwrap_or(rest.len());
    &rest[..end]
}

fn workflow_step_block<'a>(job: &'a str, step_name: &str) -> &'a str {
    let marker = format!("      - name: {step_name}\n");
    let start = job
        .find(&marker)
        .unwrap_or_else(|| panic!("missing workflow step {step_name}"));
    let rest = &job[start + marker.len()..];
    let end = rest.find("\n      - ").unwrap_or(rest.len());
    &rest[..end]
}

fn active_workflow_content(block: &str) -> String {
    block
        .lines()
        .filter(|line| !line.trim_start().starts_with('#'))
        .collect::<Vec<_>>()
        .join("\n")
}

fn workflow_step_script(job: &str, step_name: &str, next_step_name: &str) -> String {
    let step_marker = format!("      - name: {step_name}\n");
    let next_marker = format!("      - name: {next_step_name}\n");
    let step = job
        .split_once(&step_marker)
        .unwrap_or_else(|| panic!("missing workflow step {step_name}"))
        .1
        .split_once(&next_marker)
        .unwrap_or_else(|| panic!("missing workflow step {next_step_name}"))
        .0;
    let script = step
        .split_once("        run: |\n")
        .unwrap_or_else(|| panic!("workflow step {step_name} has no shell script"))
        .1;
    script
        .lines()
        .map(|line| line.strip_prefix("          ").unwrap_or(line))
        .collect::<Vec<_>>()
        .join("\n")
}

fn command_without_git_local_env(program: &str) -> Command {
    let local_env = Command::new("git")
        .args(["rev-parse", "--local-env-vars"])
        .output()
        .expect("list repository-local Git environment variables");
    assert!(
        local_env.status.success(),
        "git rev-parse --local-env-vars failed: {}",
        String::from_utf8_lossy(&local_env.stderr)
    );

    let mut command = Command::new(program);
    for variable in String::from_utf8_lossy(&local_env.stdout)
        .lines()
        .filter(|variable| !variable.is_empty())
    {
        command.env_remove(variable);
    }
    command
}

fn sparse_checkout_covers(block: &str, path: &str) -> bool {
    // Self-hosted CI does full checkouts (sparse-checkout was removed because it
    // poisoned the shared per-runner workdir). A job with no `sparse-checkout:`
    // block checks out the entire tree, so it inherently covers every path.
    if !block.contains("sparse-checkout:") {
        return true;
    }
    block.lines().map(str::trim).any(|entry| {
        entry == path
            || path
                .strip_prefix(entry)
                .is_some_and(|suffix| suffix.starts_with('/'))
    })
}
