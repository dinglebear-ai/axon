//! Adapter declarations consumed by the router.

use axon_api::{
    AdapterRef, ChunkHint, CredentialKind, CredentialRequirement, ExecutionAffinity, ParserHint,
    ProviderRequirement, SafetyClass, SourceKind, SourceScope,
};

#[derive(Debug, Clone, PartialEq)]
pub struct AdapterDefinition {
    pub adapter: AdapterRef,
    pub source_kind: SourceKind,
    pub default_scope: SourceScope,
    pub supported_scopes: Vec<SourceScope>,
    pub safety_class: SafetyClass,
    pub execution_affinity: ExecutionAffinity,
    pub provider_requirements: Vec<ProviderRequirement>,
    pub credential_requirements: Vec<CredentialRequirement>,
    pub option_schema_id: String,
    pub allowed_option_keys: Vec<String>,
    pub chunking_hints: Vec<ChunkHint>,
    pub parser_hints: Vec<ParserHint>,
    pub watch_supported: bool,
    pub refresh_supported: bool,
}

impl AdapterDefinition {
    pub fn new(
        name: impl Into<String>,
        version: impl Into<String>,
        source_kind: SourceKind,
        default_scope: SourceScope,
    ) -> Self {
        let name = name.into();
        Self {
            adapter: AdapterRef {
                name: name.clone(),
                version: version.into(),
            },
            source_kind,
            default_scope,
            supported_scopes: vec![default_scope],
            safety_class: safety_class(source_kind),
            execution_affinity: ExecutionAffinity::Worker,
            provider_requirements: Vec::new(),
            credential_requirements: Vec::new(),
            option_schema_id: format!("adapter:{name}:options:v1"),
            allowed_option_keys: Vec::new(),
            chunking_hints: Vec::new(),
            parser_hints: Vec::new(),
            watch_supported: matches!(source_kind, SourceKind::Local | SourceKind::Web),
            refresh_supported: true,
        }
    }

    pub fn with_scope(mut self, scope: SourceScope) -> Self {
        if !self.supported_scopes.contains(&scope) {
            self.supported_scopes.push(scope);
        }
        self
    }

    pub fn with_safety_class(mut self, safety_class: SafetyClass) -> Self {
        self.safety_class = safety_class;
        self
    }

    pub fn with_credential(mut self, credential_kind: CredentialKind, reason: &str) -> Self {
        self.credential_requirements.push(CredentialRequirement {
            credential_kind,
            secret_ref: None,
            required: true,
            reason: reason.to_string(),
        });
        self
    }

    pub fn with_options(mut self, keys: &[&str]) -> Self {
        self.allowed_option_keys = keys.iter().map(|key| key.to_string()).collect();
        self
    }
}

/// Web adapter option keys: the real (non-legacy) set documented in
/// `docs/pipeline-unification/sources/adapter-scopes.md`'s "Web Adapter"
/// table (lines 188-210), plus the legacy `manifest_path`/`markdown_root`/
/// `map_urls` disk-handoff keys still used by the current
/// `axon-services::web_source` bridge. Value parsing/validation for the real
/// options lives in `web_options.rs`; the legacy trio is intentionally left
/// unvalidated there (see that module's docs).
const WEB_ADAPTER_OPTION_KEYS: &[&str] = &[
    "max_pages",
    "max_depth",
    "include_subdomains",
    "respect_robots",
    "delay_ms",
    "render_mode",
    "headers",
    "discover_sitemaps",
    "discover_llms_txt",
    "max_llms_txt_urls",
    "max_sitemaps",
    "sitemap_since_days",
    "url_whitelist",
    "url_blacklist",
    "exclude_hosts",
    "etag_conditional",
    "cache_policy",
    "cache_http_only",
    "normalize",
    "block_assets",
    "chrome_wait_for_selector",
    "root_selector",
    "exclude_selector",
    "chrome_screenshot",
    "path_budgets",
    "format",
    "sitemap_only",
    "output_dir",
    "min_markdown_chars",
    "drop_thin_markdown",
    "warc_path",
    "automation_script",
    "verticals_enabled",
    "vertical_cache_ttl_secs",
    "auto_dispatch_skip",
    "user_agent",
    "manifest_path",
    "markdown_root",
    "map_urls",
];
const SESSION_ADAPTER_OPTION_KEYS: &[&str] = &["project_filter"];
const SKILLS_SH_OPTION_KEYS: &[&str] = &[
    "view",
    "query",
    "owner",
    "page",
    "per_page",
    "max_pages",
    "audit_limit",
];
const CLI_TOOL_OPTION_KEYS: &[&str] = &[
    "execution_mode",
    "tool_action",
    "execute",
    "command_allowlist",
    "tool_allowlist",
    "env_allowlist",
    "timeout_ms",
    "output_cap_bytes",
    "side_effect_class",
];
const MCP_TOOL_OPTION_KEYS: &[&str] = &[
    "execution_mode",
    "tool_action",
    "call",
    "mcp_allowlist",
    "tool_allowlist",
    "mcp_caller_command",
    "mcp_caller_allowlist",
    "env_allowlist",
    "timeout_ms",
    "output_cap_bytes",
];

fn safety_class(source_kind: SourceKind) -> SafetyClass {
    match source_kind {
        SourceKind::Local | SourceKind::Session => SafetyClass::LocalFilesystem,
        SourceKind::CliTool | SourceKind::McpTool => SafetyClass::ToolExecution,
        _ => SafetyClass::PublicNetwork,
    }
}

#[derive(Debug, Clone, Default)]
pub struct AdapterRegistry {
    adapters: Vec<AdapterDefinition>,
}

impl AdapterRegistry {
    pub fn from_adapters(mut adapters: Vec<AdapterDefinition>) -> Self {
        for adapter in &mut adapters {
            if let Some(minimum) = minimum_safety_class(adapter.source_kind)
                && safety_rank(adapter.safety_class) < safety_rank(minimum)
            {
                adapter.safety_class = minimum;
            }
            if !adapter.supported_scopes.contains(&adapter.default_scope) {
                adapter.supported_scopes.push(adapter.default_scope);
            }
        }
        adapters.sort_by(|left, right| left.adapter.name.cmp(&right.adapter.name));
        Self { adapters }
    }

    pub fn target_defaults() -> Self {
        Self::from_adapters(vec![
            AdapterDefinition::new("cli", "1", SourceKind::CliTool, SourceScope::Tool)
                .with_scope(SourceScope::Script)
                .with_scope(SourceScope::Api)
                .with_safety_class(SafetyClass::ToolExecution)
                .with_options(CLI_TOOL_OPTION_KEYS),
            AdapterDefinition::new("crates", "1", SourceKind::Registry, SourceScope::Package)
                .with_scope(SourceScope::Version),
            AdapterDefinition::new("docker", "1", SourceKind::Registry, SourceScope::Package)
                .with_scope(SourceScope::Version),
            AdapterDefinition::new("feed", "1", SourceKind::Feed, SourceScope::Feed),
            AdapterDefinition::new("github", "1", SourceKind::Git, SourceScope::Repo)
                .with_options(&["exclude_paths", "include_historical_docs"])
                .with_scope(SourceScope::Branch)
                .with_scope(SourceScope::Issue)
                .with_scope(SourceScope::PullRequest)
                .with_scope(SourceScope::Release),
            AdapterDefinition::new("git", "1", SourceKind::Git, SourceScope::Repo)
                .with_options(&["exclude_paths", "include_historical_docs"])
                .with_scope(SourceScope::Branch),
            AdapterDefinition::new("gitea", "1", SourceKind::Git, SourceScope::Repo)
                .with_options(&["exclude_paths", "include_historical_docs"])
                .with_scope(SourceScope::Branch)
                .with_scope(SourceScope::Issue)
                .with_scope(SourceScope::PullRequest)
                .with_scope(SourceScope::Release),
            AdapterDefinition::new("gitlab", "1", SourceKind::Git, SourceScope::Repo)
                .with_options(&["exclude_paths", "include_historical_docs"])
                .with_scope(SourceScope::Branch)
                .with_scope(SourceScope::Issue)
                .with_scope(SourceScope::MergeRequest)
                .with_scope(SourceScope::Release),
            AdapterDefinition::new("local", "1", SourceKind::Local, SourceScope::Directory)
                .with_scope(SourceScope::File)
                .with_scope(SourceScope::Workspace)
                .with_scope(SourceScope::Repo)
                .with_scope(SourceScope::Map)
                .with_options(&[
                    "exclude_paths",
                    "include_globs",
                    "exclude_globs",
                    "respect_gitignore",
                    "follow_symlinks",
                    "max_file_bytes",
                    "binary_policy",
                    "watch_policy",
                ])
                .with_safety_class(SafetyClass::LocalFilesystem),
            AdapterDefinition::new("memory", "1", SourceKind::Memory, SourceScope::Api)
                .with_safety_class(SafetyClass::AuthenticatedNetwork),
            AdapterDefinition::new("mcp", "1", SourceKind::McpTool, SourceScope::Tool)
                .with_scope(SourceScope::Api)
                .with_safety_class(SafetyClass::ToolExecution)
                .with_options(MCP_TOOL_OPTION_KEYS),
            AdapterDefinition::new("npm", "1", SourceKind::Registry, SourceScope::Package)
                .with_scope(SourceScope::Version),
            AdapterDefinition::new("pypi", "1", SourceKind::Registry, SourceScope::Package)
                .with_scope(SourceScope::Version),
            AdapterDefinition::new("reddit", "1", SourceKind::Reddit, SourceScope::Subreddit)
                .with_scope(SourceScope::Thread)
                .with_scope(SourceScope::Comment)
                .with_safety_class(SafetyClass::AuthenticatedNetwork)
                .with_credential(
                    CredentialKind::ApiKey,
                    "Reddit API credentials are required before acquisition",
                ),
            AdapterDefinition::new("session", "1", SourceKind::Session, SourceScope::Thread)
                .with_options(SESSION_ADAPTER_OPTION_KEYS),
            AdapterDefinition::new("skills_sh", "1", SourceKind::Registry, SourceScope::Api)
                .with_safety_class(SafetyClass::AuthenticatedNetwork)
                .with_credential(
                    CredentialKind::BearerToken,
                    "skills.sh structured API requires a short-lived Vercel OIDC bearer token",
                )
                .with_options(SKILLS_SH_OPTION_KEYS),
            AdapterDefinition::new("upload", "1", SourceKind::Upload, SourceScope::File)
                .with_safety_class(SafetyClass::AuthenticatedNetwork)
                .with_options(&["max_file_bytes"]),
            AdapterDefinition::new("web", "1", SourceKind::Web, SourceScope::Site)
                .with_scope(SourceScope::Page)
                .with_scope(SourceScope::Docs)
                .with_scope(SourceScope::Map)
                .with_options(WEB_ADAPTER_OPTION_KEYS),
            AdapterDefinition::new("youtube", "1", SourceKind::Youtube, SourceScope::Video)
                .with_scope(SourceScope::Playlist)
                .with_scope(SourceScope::Channel),
        ])
    }

    pub fn adapters_for(&self, source_kind: SourceKind) -> Vec<&AdapterDefinition> {
        self.adapters
            .iter()
            .filter(|adapter| adapter.source_kind == source_kind)
            .collect()
    }

    pub fn find(&self, name: &str) -> Option<&AdapterDefinition> {
        self.adapters
            .iter()
            .find(|adapter| adapter.adapter.name == name)
    }

    pub fn definitions(&self) -> &[AdapterDefinition] {
        &self.adapters
    }
}

fn minimum_safety_class(source_kind: SourceKind) -> Option<SafetyClass> {
    match source_kind {
        SourceKind::Local | SourceKind::Session | SourceKind::CliTool | SourceKind::McpTool => {
            Some(safety_class(source_kind))
        }
        _ => None,
    }
}

fn safety_rank(safety_class: SafetyClass) -> u8 {
    match safety_class {
        SafetyClass::PublicNetwork => 0,
        SafetyClass::AuthenticatedNetwork => 1,
        SafetyClass::LocalFilesystem => 2,
        SafetyClass::ToolExecution => 3,
    }
}
