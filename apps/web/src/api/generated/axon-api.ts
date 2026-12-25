/**
 * This file was generated from apps/web/openapi/axon.json.
 * Do not edit by hand; run npm run openapi:generate.
 */

export type components = {
    schemas: {
        "AcceptedJob": {
            "job_id": string;
            "status": string;
            "status_url": string;
        };
        "AccountStatus": {
            "account": unknown;
            "error"?: string | null;
            "login": components['schemas']['LoginStatus'];
            "rate_limits"?: unknown;
        };
        "AdapterOptions": {
            "values": components['schemas']['MetadataMap'];
        };
        "AdapterRef": {
            "name": string;
            "version": string;
        };
        "AgentApprovalToken": {
            "token": string;
            "toolCallId": string;
        };
        "AgentCorrelation": {
            "actor": string;
            "auditIds"?: string[];
            "executionContextId": string;
            "loadoutId": string;
            "loadoutRevision": number;
            "receiptIds"?: string[];
            "requestIds"?: string[];
            "service": string;
            "toolCallCount": number;
            "turnId": string;
        };
        "AgentEvent": {
            "kind": "state";
            "sequence": number;
            "status": components['schemas']['AgentTurnStatus'];
        } | {
            "kind": "model_proposal";
            "proposal": components['schemas']['AgentToolProposal'];
            "sequence": number;
        } | {
            "decision": string;
            "kind": "axon_decision";
            "sequence": number;
        } | {
            "audit_id": string;
            "kind": "labby_execution";
            "receipt_id": string;
            "request_id": string;
            "sequence": number;
            "status": string;
        } | {
            "kind": "tool_result";
            "result": unknown;
            "sequence": number;
            "tool_call_id": string;
        } | {
            "answer": string;
            "kind": "final";
            "sequence": number;
        };
        "AgentResumeRequest": {
            "approvalTokens"?: components['schemas']['AgentApprovalToken'][];
        };
        "AgentToolProposal": {
            "arguments": unknown;
            "contractHash": string;
            "destructive"?: boolean;
            "toolCallId": string;
            "toolId": string;
        };
        "AgentTurnOptions": {
            "approvalTokens"?: components['schemas']['AgentApprovalToken'][];
            "delegationToken": string;
            "maxToolCalls"?: number;
            "timeoutMs"?: number;
            "turnId"?: string | null;
        };
        "AgentTurnResult": {
            "answer"?: string | null;
            "correlation": components['schemas']['AgentCorrelation'];
            "pendingApproval"?: components['schemas']['AgentToolProposal'] | null;
            "status": components['schemas']['AgentTurnStatus'];
            "turnId": string;
        };
        "AgentTurnStatus": "pending" | "proposing" | "awaiting_approval" | "executing" | "continuing" | "succeeded" | "failed" | "cancelled" | "timed_out" | "interrupted" | "cancel_unconfirmed";
        "ApiError": {
            "chunk_id"?: string | null;
            "code": components['schemas']['ErrorCode'];
            "cooldown_until"?: string | null;
            "details": Record<string, unknown>;
            "document_id"?: string | null;
            "job_id"?: string | null;
            "message": string;
            "provider_id"?: string | null;
            "retry_after_ms"?: number | null;
            "retryable": boolean;
            "severity": components['schemas']['ErrorSeverity'];
            "source_id"?: string | null;
            "source_item_key"?: string | null;
            "stage": components['schemas']['ErrorStage'];
            "visibility": components['schemas']['ErrorVisibility'];
        };
        "ApproveOperationResponse": {
            "approval_capability": string;
            "operation_id": number;
        };
        "ArtifactContentDescriptor": {
            "artifact_id": components['schemas']['ArtifactId'];
            "bytes": number[];
            "content_type": string;
            "disposition": string;
        };
        "ArtifactDetail": unknown;
        "ArtifactId": string;
        "ArtifactKind": "raw_content" | "normalized_content" | "manifest" | "report" | "screenshot" | "warc" | "provider_trace";
        "ArtifactListRequest": {
            "cursor"?: string | null;
            "job_id"?: components['schemas']['JobId'] | null;
            "kind"?: components['schemas']['ArtifactKind'] | null;
            "limit"?: number | null;
            "source_id"?: components['schemas']['SourceId'] | null;
        };
        "ArtifactMode": "none" | "on_large_output" | "always";
        "ArtifactRef": {
            "artifact_id": components['schemas']['ArtifactId'];
            "artifact_kind": components['schemas']['ArtifactKind'];
            "content_hash"?: string | null;
            "created_at": components['schemas']['Timestamp'];
            "size_bytes"?: number | null;
            "uri": string;
        };
        "ArtifactSummary": {
            "artifact_id": components['schemas']['ArtifactId'];
            "content_type"?: string | null;
            "created_at": components['schemas']['Timestamp'];
            "job_id"?: components['schemas']['JobId'] | null;
            "kind": components['schemas']['ArtifactKind'];
            "label"?: string | null;
            "size_bytes": number;
            "source_id"?: components['schemas']['SourceId'] | null;
        };
        "AuthorityEvidence": {
            "confidence": number;
            "evidence_kind": string;
            "value": string;
        };
        "AuthorityHint": {
            "authority": components['schemas']['AuthorityLevel'];
            "canonical_uri"?: string | null;
            "evidence": components['schemas']['AuthorityEvidence'][];
        };
        "AuthorityLevel": "official" | "verified" | "user_pinned" | "inferred" | "community" | "mirror" | "conflicting" | "unknown";
        "BatchId": string;
        "BatchItem_QueryResult": {
            "index": number;
            "input"?: string | null;
            "outcome": components['schemas']['BatchOutcome_QueryResult'];
        };
        "BatchItem_SourceResult": {
            "index": number;
            "input"?: string | null;
            "outcome": components['schemas']['BatchOutcome_SourceResult'];
        };
        "BatchOutcome_QueryResult": {
            "data": {
            "results": components['schemas']['QueryHit'][];
            "warnings"?: components['schemas']['SourceWarning'][];
        };
            "status": "completed";
        } | {
            "data": components['schemas']['JobDescriptor'];
            "status": "queued";
        } | {
            "data": components['schemas']['ApiError'];
            "status": "failed";
        } | {
            "status": "canceled";
        };
        "BatchOutcome_SourceResult": {
            "data": {
            "adapter": components['schemas']['AdapterRef'];
            "artifacts"?: components['schemas']['ArtifactRef'][];
            "canonical_uri": string;
            "counts": components['schemas']['SourceCounts'];
            "errors"?: components['schemas']['SourceError'][];
            "graph": components['schemas']['GraphWriteSummary'];
            "inline"?: components['schemas']['InlineSourceResult'] | null;
            "job"?: components['schemas']['JobDescriptor'] | null;
            "job_id": components['schemas']['JobId'];
            "ledger": components['schemas']['LedgerSummary'];
            "scope": components['schemas']['SourceScope'];
            "source_id": components['schemas']['SourceId'];
            "source_kind": components['schemas']['SourceKind'];
            "status": components['schemas']['LifecycleStatus'];
            "warnings": components['schemas']['SourceWarning'][];
            "watch"?: components['schemas']['WatchResult'] | null;
        };
            "status": "completed";
        } | {
            "data": components['schemas']['JobDescriptor'];
            "status": "queued";
        } | {
            "data": components['schemas']['ApiError'];
            "status": "failed";
        } | {
            "status": "canceled";
        };
        "BatchResult_QueryResult": {
            "batch_id": components['schemas']['BatchId'];
            "items": components['schemas']['BatchItem_QueryResult'][];
            "status": components['schemas']['BatchStatus'];
            "summary": components['schemas']['BatchSummary'];
        };
        "BatchResult_SourceResult": {
            "batch_id": components['schemas']['BatchId'];
            "items": components['schemas']['BatchItem_SourceResult'][];
            "status": components['schemas']['BatchStatus'];
            "summary": components['schemas']['BatchSummary'];
        };
        "BatchStatus": "accepted" | "completed" | "completed_degraded" | "canceled";
        "BatchSummary": {
            "canceled": number;
            "completed": number;
            "failed": number;
            "queued": number;
            "total": number;
        };
        "BrandColor": {
            "count": number;
            "hex": string;
            "usage": components['schemas']['ColorUsage'];
        };
        "BrandResult": {
            "colors": components['schemas']['BrandColor'][];
            "favicon_url"?: string | null;
            "fonts": string[];
            "logo_url"?: string | null;
            "logos": components['schemas']['LogoVariant'][];
            "name"?: string | null;
            "og_image"?: string | null;
            "url": string;
        };
        "CancelBody": {
            "login_id": string;
        };
        "CanonicalCitation": {
            "canonical_uri": string;
            "chunk_id": components['schemas']['ChunkId'];
            "document_id": components['schemas']['DocumentId'];
            "generation": components['schemas']['SourceGenerationId'];
            "job_id": components['schemas']['JobId'];
            "redaction": components['schemas']['RedactionMetadata'];
            "source_id": components['schemas']['SourceId'];
            "source_item_key": components['schemas']['SourceItemKey'];
            "source_range": components['schemas']['SourceRange'];
        };
        "ChunkHint": {
            "options": components['schemas']['MetadataMap'];
            "profile": components['schemas']['ChunkProfile'];
            "reason": string;
        };
        "ChunkId": string;
        "ChunkProfile": "code_symbol" | "code_manifest" | "markdown_sections" | "html_article" | "plain_text_windows" | "transcript_segments" | "structured_records" | "api_schema" | "tool_output" | "session_turns" | "atomic_metadata";
        "CleanupDebtId": string;
        "CodeSearchProjectionOptions": {
            "collection"?: string | null;
            "language"?: string | null;
            "limit"?: number;
            "offset"?: number;
            "path_prefix"?: string | null;
            "source"?: string | null;
        };
        "CodeSearchRequest": {
            "inputs": components['schemas']['QueryProjectionInput'][];
            "options"?: components['schemas']['CodeSearchProjectionOptions'];
        };
        "CodexControlSnapshot": {
            "account": unknown;
            "apps": unknown;
            "config": unknown;
            "hooks": unknown;
            "mcp_servers": unknown;
            "method_inventory": unknown;
            "models": unknown;
            "pending_server_requests": components['schemas']['RecordedEvent'][];
            "plugins": unknown;
            "skills": unknown;
            "status": components['schemas']['ControlStatus'];
        };
        "CodexReadBody": {
            "action": components['schemas']['ReadAction'];
            "params"?: unknown;
        };
        "CodexResourceResponse": {
            "resource": string;
            "value": unknown;
        };
        "ColorUsage": "primary" | "secondary" | "background" | "text" | "accent" | "unknown";
        "ContentRef": {
            "kind": "inline_text";
            "text": string;
        } | {
            "bytes_base64": string;
            "kind": "inline_bytes";
            "mime_type": string;
        } | {
            "artifact_id": components['schemas']['ArtifactId'];
            "kind": "artifact";
        } | {
            "integrity"?: string | null;
            "kind": "external";
            "uri": string;
        };
        "ControlOperation": {
            "actor": string;
            "approver"?: string | null;
            "execution_attempt_id"?: string | null;
            "expected_revision"?: string | null;
            "id": number;
            "method": string;
            "phase": components['schemas']['OperationPhase'];
            "post_state_revision"?: string | null;
            "recovery_state"?: string | null;
            "redacted_request": unknown;
            "request_digest": string;
            "response_evidence"?: string | null;
            "scope": string;
        };
        "ControlState": "disabled" | "starting" | "ready" | "degraded" | "incompatible" | "circuit_open" | "stopped";
        "ControlStatus": {
            "binary"?: string | null;
            "detail"?: string | null;
            "home"?: string | null;
            "restart_count": number;
            "state": components['schemas']['ControlState'];
        };
        "CrawlOptions": {
            "collection"?: string | null;
            "execution"?: components['schemas']['ExecutionPolicy'];
            "limits"?: components['schemas']['SourceLimits'];
            "options"?: components['schemas']['AdapterOptions'];
            "output"?: components['schemas']['OutputPolicy'];
            "refresh"?: components['schemas']['SourceRefreshPolicy'];
        };
        "CrawlRequest": {
            "inputs": components['schemas']['SourceProjectionInput'][];
            "options"?: components['schemas']['CrawlOptions'];
        };
        "CreateOperationBody": {
            "action": components['schemas']['MutationAction'];
            "idempotency_key": string;
            "redacted_request": unknown;
        };
        "CredentialKind": "api_key" | "o_auth_token" | "bearer_token" | "basic_auth" | "cookie" | "ssh_key" | "local_config";
        "CredentialRequirement": {
            "credential_kind": components['schemas']['CredentialKind'];
            "reason": string;
            "required": boolean;
            "secret_ref"?: components['schemas']['SecretRef'] | null;
        };
        "DeleteMobileSessionResponse": {
            "ok": boolean;
        };
        "DiffResult": {
            "links_added": components['schemas']['LinkEntry'][];
            "links_removed": components['schemas']['LinkEntry'][];
            "metadata_changes": components['schemas']['MetadataChange'][];
            "status": components['schemas']['DiffStatus'];
            "text_diff"?: string | null;
            "url_a": string;
            "url_b": string;
            "word_count_delta": number;
        };
        "DiffStatus": "same" | "changed";
        "DiscoveredEndpoint": {
            "first_party": boolean;
            "kind": components['schemas']['EndpointKind'];
            "normalized_url"?: string | null;
            "rpc_probe"?: components['schemas']['RpcProbeResult'] | null;
            "source": components['schemas']['EndpointSourceKind'];
            "source_url"?: string | null;
            "value": string;
            "verified"?: components['schemas']['EndpointVerification'] | null;
        };
        "DocumentBackend": "qdrant" | "stored_source" | "live_scrape";
        "DocumentId": string;
        "DomainSourceItem": {
            "title"?: string | null;
            "url": string;
        };
        "DomainSourcesResponse": {
            "count": number;
            "cursor"?: string | null;
            "domain": string;
            "items": components['schemas']['DomainSourceItem'][];
            "limit": number;
            "next_cursor"?: string | null;
            "truncated": boolean;
            "urls": string[];
        };
        "EmbedOptions": {
            "collection"?: string | null;
            "execution"?: components['schemas']['ExecutionPolicy'];
            "limits"?: components['schemas']['SourceLimits'];
            "options"?: components['schemas']['AdapterOptions'];
            "output"?: components['schemas']['OutputPolicy'];
            "refresh"?: components['schemas']['SourceRefreshPolicy'];
            "scope"?: components['schemas']['SourceScope'] | null;
        };
        "EmbedRequest": {
            "inputs": components['schemas']['SourceProjectionInput'][];
            "options"?: components['schemas']['EmbedOptions'];
        };
        "EndpointKind": "relative_path" | "absolute_url" | "graphql" | "websocket";
        "EndpointReport": {
            "bundles_fetched": number;
            "bundles_scanned": number;
            "elapsed_ms": number;
            "endpoints": components['schemas']['DiscoveredEndpoint'][];
            "hosts": string[];
            "mcp_candidates"?: components['schemas']['McpCandidateAttempt'][];
            "scripts_discovered": number;
            "truncated": boolean;
            "url": string;
            "warnings": string[];
        };
        "EndpointSourceKind": "inline_script" | "script_bundle" | "html_attribute" | "network_capture" | "synthesized_mcp";
        "EndpointVerification": {
            "attempted_url": string;
            "content_type"?: string | null;
            "error"?: string | null;
            "final_url"?: string | null;
            "method": string;
            "reachable": boolean;
            "redirect_count": number;
            "status"?: number | null;
        };
        "EndpointsRequest": {
            "capture_network"?: boolean | null;
            "first_party_only"?: boolean | null;
            "include_bundles"?: boolean | null;
            "max_scan_bytes"?: number | null;
            "max_scripts"?: number | null;
            "probe_rpc"?: boolean | null;
            "probe_rpc_subdomains"?: boolean | null;
            "unique_only"?: boolean | null;
            "url": string;
            "verify"?: boolean | null;
        };
        "ErrorBody": {
            "diagnostics"?: Record<string, unknown>;
            "kind": components['schemas']['ErrorKind'];
            "message": string;
        };
        "ErrorCode": string;
        "ErrorEnvelope": {
            "contract_version": string;
            "error": components['schemas']['ApiError'];
            "ok": boolean;
            "request_id": string;
            "trace": components['schemas']['TraceContext'];
        };
        "ErrorKind": "bad_gateway" | "bad_request" | "challenge_detected" | "forbidden" | "internal" | "invalid_path" | "ladder_exhausted" | "not_found" | "output_dir_error" | "path_error" | "path_escape" | "payload_too_large" | "rate_limited" | "read_error" | "structured_data_malformed" | "symlink_not_allowed" | "timeout" | "unauthorized" | "unsupported_media_type" | "upstream_unavailable" | "vertical_auth_invalid" | "vertical_auth_missing" | "vertical_blocked_antibot" | "vertical_rate_limited" | "vertical_target_not_found" | "vertical_target_unavailable" | "vertical_unsupported_url";
        "ErrorSeverity": "info" | "warning" | "degraded" | "failed" | "fatal";
        "ErrorStage": "parsing" | "validation" | "resolving" | "routing" | "authorizing" | "planning" | "leasing" | "discovering" | "diffing" | "fetching" | "rendering" | "enriching" | "normalizing" | "parsing_content" | "graphing" | "preparing" | "batching" | "embedding" | "vectorizing" | "upserting" | "publishing" | "cleaning" | "retrieving" | "synthesizing" | "evaluating" | "observing" | "storage" | "provider" | "transport" | "internal";
        "ErrorVisibility": "public" | "internal" | "sensitive";
        "EventCursor": {
            "boot_id": number;
            "sequence": number;
        };
        "EventKind": {
            "kind": "notification";
            "method": string;
            "params": unknown;
        } | {
            "kind": "server_request";
            "method": string;
            "params": unknown;
            "request_id": number;
        } | {
            "detail": string;
            "kind": "protocol_failure";
        } | {
            "kind": "exited";
        };
        "ExecuteBody": {
            "action": components['schemas']['MutationAction'];
            "capability": string;
            "params": unknown;
        };
        "ExecuteOperationResponse": {
            "result": unknown;
        };
        "ExecutionAffinity": "inline" | "worker" | "scheduler" | "provider_bound";
        "ExecutionMode": "foreground" | "background" | "wait";
        "ExecutionPolicy": {
            "detached": boolean;
            "heartbeat_interval_secs": number;
            "mode": components['schemas']['ExecutionMode'];
            "priority": components['schemas']['JobPriority'];
            "wait_timeout_secs"?: number | null;
        };
        "GraphDirection": "in" | "out" | "both";
        "GraphEdge": {
            "authority": components['schemas']['AuthorityLevel'];
            "confidence": number;
            "edge_id": components['schemas']['GraphEdgeId'];
            "evidence": components['schemas']['GraphEvidence'][];
            "from_node_id": components['schemas']['GraphNodeId'];
            "kind": string;
            "metadata": components['schemas']['MetadataMap'];
            "to_node_id": components['schemas']['GraphNodeId'];
        };
        "GraphEdgeId": string;
        "GraphEvidence": {
            "chunk_id"?: components['schemas']['ChunkId'] | null;
            "confidence": number;
            "document_id"?: components['schemas']['DocumentId'] | null;
            "evidence_id": string;
            "evidence_kind": string;
            "metadata": components['schemas']['MetadataMap'];
            "quote"?: string | null;
            "range"?: components['schemas']['SourceRange'] | null;
            "source_id": components['schemas']['SourceId'];
            "source_item_key": components['schemas']['SourceItemKey'];
        };
        "GraphIdentifier": {
            "canonical_uri"?: string | null;
            "kind": string;
            "metadata": components['schemas']['MetadataMap'];
            "node_id"?: components['schemas']['GraphNodeId'] | null;
            "source_id"?: components['schemas']['SourceId'] | null;
            "source_item_key"?: components['schemas']['SourceItemKey'] | null;
            "value"?: string | null;
        };
        "GraphKindDocument": {
            "authority_levels": components['schemas']['AuthorityLevel'][];
            "edge_kinds": string[];
            "evidence_kinds": string[];
            "node_kinds": string[];
        };
        "GraphNode": {
            "authority": components['schemas']['AuthorityLevel'];
            "canonical_uri": string;
            "confidence": number;
            "created_at"?: components['schemas']['Timestamp'] | null;
            "display_name": string;
            "kind": string;
            "metadata": components['schemas']['MetadataMap'];
            "node_id": components['schemas']['GraphNodeId'];
            "source_ids"?: components['schemas']['SourceId'][];
            "updated_at"?: components['schemas']['Timestamp'] | null;
        };
        "GraphNodeId": string;
        "GraphQueryFilters": {
            "metadata": components['schemas']['MetadataMap'];
            "min_confidence"?: number | null;
            "node_kinds"?: string[];
            "source_ids"?: components['schemas']['SourceId'][];
        };
        "GraphQueryRequest": {
            "cursor"?: string | null;
            "depth": number;
            "direction": components['schemas']['GraphDirection'];
            "edges"?: string[];
            "filters"?: components['schemas']['GraphQueryFilters'] | null;
            "limit": number;
            "start": components['schemas']['GraphIdentifier'];
        };
        "GraphQueryResult": {
            "edges": components['schemas']['GraphEdge'][];
            "evidence": components['schemas']['GraphEvidence'][];
            "next_cursor"?: string | null;
            "nodes": components['schemas']['GraphNode'][];
            "warnings": components['schemas']['SourceWarning'][];
        };
        "GraphRef": {
            "candidate_id"?: string | null;
            "edge_id"?: components['schemas']['GraphEdgeId'] | null;
            "node_id"?: components['schemas']['GraphNodeId'] | null;
        };
        "GraphResolveMatch": {
            "confidence": number;
            "edges"?: components['schemas']['GraphEdge'][];
            "evidence": components['schemas']['GraphEvidence'][];
            "identifier": components['schemas']['GraphIdentifier'];
            "node": components['schemas']['GraphNode'];
        };
        "GraphResolveMiss": {
            "identifier": components['schemas']['GraphIdentifier'];
            "reason": string;
        };
        "GraphResolveRequest": {
            "identifiers": components['schemas']['GraphIdentifier'][];
            "include_edges"?: boolean;
        };
        "GraphResolveResult": {
            "misses": components['schemas']['GraphResolveMiss'][];
            "resolved": components['schemas']['GraphResolveMatch'][];
            "warnings": components['schemas']['SourceWarning'][];
        };
        "GraphWriteSummary": {
            "degraded": boolean;
            "edges_upserted": number;
            "evidence_records": number;
            "nodes_upserted": number;
        };
        "IndexedSourcesResponse": {
            "count": number;
            "limit": number;
            "offset": number;
            "urls": unknown[][];
        };
        "IngestOptions": {
            "collection"?: string | null;
            "execution"?: components['schemas']['ExecutionPolicy'];
            "limits"?: components['schemas']['SourceLimits'];
            "no_embed"?: boolean;
            "options"?: components['schemas']['AdapterOptions'];
            "output"?: components['schemas']['OutputPolicy'];
            "refresh"?: components['schemas']['SourceRefreshPolicy'];
            "scope"?: components['schemas']['SourceScope'] | null;
        };
        "IngestRequest": {
            "inputs": components['schemas']['SourceProjectionInput'][];
            "options"?: components['schemas']['IngestOptions'];
        };
        "InlineSourceResult": {
            "content"?: components['schemas']['ContentRef'] | null;
            "metadata": components['schemas']['MetadataMap'];
            "summary"?: string | null;
        };
        "JobArtifactListResult": {
            "artifacts": components['schemas']['ArtifactRef'][];
            "limit": number;
            "next_cursor"?: string | null;
        };
        "JobCancelRequest": {
            "actor"?: string | null;
            "force_after_ms"?: number | null;
            "reason"?: string | null;
        };
        "JobCancelResult": {
            "canceled_at"?: components['schemas']['Timestamp'] | null;
            "canceled_by"?: string | null;
            "cleanup_debt_ids"?: string[];
            "job_id": components['schemas']['JobId'];
            "last_safe_stage"?: components['schemas']['PipelinePhase'] | null;
            "reason"?: string | null;
            "side_effects"?: string[];
            "status": components['schemas']['LifecycleStatus'];
        };
        "JobCleanupRequest": {
            "dry_run": boolean;
            "kind"?: components['schemas']['JobKind'] | null;
            "limit"?: number | null;
            "older_than"?: components['schemas']['Timestamp'] | null;
            "status"?: components['schemas']['LifecycleStatus'] | null;
        };
        "JobCleanupResult": {
            "artifacts_pruned": number;
            "attempts_pruned": number;
            "deleted": number;
            "dry_run": boolean;
            "events_pruned": number;
            "heartbeats_pruned": number;
            "jobs_pruned": number;
            "matched": number;
            "reservations_pruned": number;
            "stages_pruned": number;
            "warnings": components['schemas']['SourceWarning'][];
        };
        "JobClearRequest": {
            "confirm": boolean;
            "kind"?: components['schemas']['JobKind'] | null;
            "older_than"?: components['schemas']['Timestamp'] | null;
            "status"?: components['schemas']['LifecycleStatus'] | null;
        };
        "JobClearResult": {
            "deleted": number;
            "status"?: components['schemas']['LifecycleStatus'] | null;
            "warnings": components['schemas']['SourceWarning'][];
        };
        "JobDescriptor": {
            "cancel_url"?: string | null;
            "events_url": string;
            "id": components['schemas']['JobId'];
            "kind": components['schemas']['JobKind'];
            "poll_after_ms": number;
            "retry_url"?: string | null;
            "status_url": string;
            "stream_url": string;
        };
        "JobEvent": {
            "attempt"?: number;
            "details": components['schemas']['MetadataMap'];
            "event_id": string;
            "job_id": components['schemas']['JobId'];
            "message": string;
            "phase": components['schemas']['PipelinePhase'];
            "sequence": number;
            "severity": components['schemas']['Severity'];
            "stage_id"?: components['schemas']['StageId'] | null;
            "status": components['schemas']['LifecycleStatus'];
            "timestamp": components['schemas']['Timestamp'];
            "visibility"?: components['schemas']['Visibility'];
        };
        "JobEventPage": {
            "events": components['schemas']['JobEvent'][];
            "last_sequence": number;
            "limit"?: number;
            "next_cursor"?: string | null;
        };
        "JobFamily": "source" | "extract";
        "JobId": string;
        "JobKind": "source" | "watch" | "map" | "extract" | "research" | "ask" | "query" | "retrieve" | "memory" | "graph" | "prune" | "provider_probe" | "reset";
        "JobMetric": {
            "label": string;
            "value": string;
        };
        "JobPhase": "pending" | "running" | "done" | "failed" | "canceled";
        "JobPriority": "interactive" | "high" | "normal" | "background" | "maintenance";
        "JobProgress": {
            "error"?: string | null;
            "family": components['schemas']['JobFamily'];
            "metrics": components['schemas']['JobMetric'][];
            "percent"?: number | null;
            "phase": components['schemas']['JobPhase'];
        };
        "JobRecoveryRequest": {
            "kind"?: components['schemas']['JobKind'] | null;
            "limit"?: number | null;
            "stale_before"?: components['schemas']['Timestamp'] | null;
        };
        "JobRecoveryResult": {
            "job_ids": components['schemas']['JobId'][];
            "recovered": number;
            "warnings": components['schemas']['SourceWarning'][];
        };
        "JobRetryMode": "same_config" | "with_overrides";
        "JobRetryRequest": {
            "from_phase"?: components['schemas']['PipelinePhase'] | null;
            "idempotency_key"?: string | null;
            "mode": components['schemas']['JobRetryMode'];
            "overrides"?: components['schemas']['MetadataMap'];
        };
        "JobRetryResult": {
            "attempt": number;
            "original_job_id": components['schemas']['JobId'];
            "retry_job": components['schemas']['JobDescriptor'];
        };
        "JobSummary": {
            "counts"?: components['schemas']['StageCounts'] | null;
            "created_at": components['schemas']['Timestamp'];
            "job_id": components['schemas']['JobId'];
            "kind": components['schemas']['JobKind'];
            "last_error"?: components['schemas']['SourceError'] | null;
            "phase": components['schemas']['PipelinePhase'];
            "source_id"?: components['schemas']['SourceId'] | null;
            "status": components['schemas']['LifecycleStatus'];
            "updated_at": components['schemas']['Timestamp'];
            "watch_id"?: components['schemas']['WatchId'] | null;
        };
        "LedgerSummary": {
            "committed_generation"?: components['schemas']['SourceGenerationId'] | null;
            "counts": components['schemas']['SourceCounts'];
            "generation": components['schemas']['SourceGenerationId'];
            "source_id": components['schemas']['SourceId'];
            "status": components['schemas']['LifecycleStatus'];
        };
        "LifecycleStatus": "queued" | "pending" | "running" | "waiting" | "blocked" | "canceling" | "completed" | "completed_degraded" | "failed" | "canceled" | "expired" | "skipped";
        "LinkEntry": {
            "href": string;
            "text": string;
        };
        "LoadoutBinding": {
            "conversationBinding"?: string | null;
            "expectedRevision": number;
            "integrationId": string;
            "loadoutId": string;
        };
        "LoadoutResolution": {
            "catalogGeneration": string;
            "correlationId": string;
            "effectiveCapabilityCount": number;
            "effectiveRevision": number;
            "executionContextId": string;
            "integrationId": string;
            "loadoutId": string;
            "requestedRevision": number;
            "status": components['schemas']['LoadoutResolutionStatus'];
            "unavailableCapabilityCount": number;
        };
        "LoadoutResolutionStatus": "effective" | "narrowed";
        "LoginBody": {
            "switch_account": boolean;
        };
        "LoginStatus": {
            "expires_in_seconds"?: number | null;
            "login_id"?: string | null;
            "state": string;
            "user_code"?: string | null;
            "verification_url"?: string | null;
        };
        "LogoVariant": {
            "kind": string;
            "url": string;
        };
        "McpCandidateAttempt": {
            "host_kind": components['schemas']['McpHostKind'];
            "outcome": components['schemas']['McpProbeOutcome'];
            "path": string;
            "rpc_probe"?: components['schemas']['RpcProbeResult'] | null;
            "url": string;
        };
        "McpHostKind": "same_host" | "apex_subdomain";
        "McpProbeOutcome": "confirmed" | "unconfirmed" | "blocked";
        "MemoryContext": {
            "context": string;
            "memories": components['schemas']['MemoryItem'][];
            "token_budget": number;
            "token_estimate": number;
            "truncated": boolean;
        };
        "MemoryContextResponse": {
            "context": components['schemas']['MemoryContext'];
        };
        "MemoryDecayPolicy": {
            "expires_at"?: components['schemas']['Timestamp'] | null;
            "half_life_days"?: number | null;
            "last_reinforced_at"?: components['schemas']['Timestamp'] | null;
            "pinned"?: boolean;
            "profile": string;
            "reinforcement_count"?: number;
            "review_after"?: components['schemas']['Timestamp'] | null;
        };
        "MemoryEdgeItem": {
            "created_at": number;
            "edge_type": string;
            "id": string;
            "source_id": string;
            "target_id": string;
            "updated_at": number;
        };
        "MemoryEdgeResponse": {
            "edge": components['schemas']['MemoryEdgeItem'];
        };
        "MemoryExportRequest": {
            "include_archived"?: boolean;
            "include_working"?: boolean;
            "scope"?: components['schemas']['MemoryScope'] | null;
        };
        "MemoryExportResult": {
            "artifact"?: components['schemas']['ArtifactRef'] | null;
            "count": number;
            "records": components['schemas']['MemoryRecord'][];
        };
        "MemoryHistoryEvent": {
            "message": string;
            "status": components['schemas']['MemoryStatus'];
            "timestamp": components['schemas']['Timestamp'];
        };
        "MemoryId": string;
        "MemoryImportMode": "merge" | "replace_scope";
        "MemoryImportRequest": {
            "dry_run"?: boolean;
            "mode": components['schemas']['MemoryImportMode'];
            "records": components['schemas']['MemoryRecord'][];
        };
        "MemoryImportResult": {
            "created": number;
            "created_ids"?: components['schemas']['MemoryId'][];
            "dry_run": boolean;
            "skipped": number;
            "updated": number;
            "warnings"?: components['schemas']['SourceWarning'][];
        };
        "MemoryItem": {
            "access_count": number;
            "body"?: string | null;
            "confidence": number;
            "created_at": number;
            "cwd"?: string | null;
            "file"?: string | null;
            "git_branch"?: string | null;
            "git_commit"?: string | null;
            "git_dirty"?: boolean | null;
            "id": string;
            "last_seen_at": number;
            "memory_type": string;
            "project"?: string | null;
            "repo"?: string | null;
            "score"?: number | null;
            "status": string;
            "title": string;
            "updated_at": number;
            "workspace"?: string | null;
        };
        "MemoryItemResponse": {
            "memory"?: components['schemas']['MemoryItem'] | null;
        };
        "MemoryItemsResponse": {
            "memories": components['schemas']['MemoryItem'][];
        };
        "MemoryLink": {
            "confidence": number;
            "evidence": components['schemas']['GraphEvidence'][];
            "link_type": string;
            "target": string;
        };
        "MemoryRecord": {
            "body": string;
            "confidence": number;
            "contradicts"?: components['schemas']['MemoryId'] | null;
            "decay"?: components['schemas']['MemoryDecayPolicy'] | null;
            "embedding_refs"?: components['schemas']['VectorPointId'][];
            "history": components['schemas']['MemoryHistoryEvent'][];
            "links"?: components['schemas']['MemoryLink'][];
            "memory_id": components['schemas']['MemoryId'];
            "memory_type": components['schemas']['MemoryType'];
            "salience": number;
            "scope": components['schemas']['MemoryScope'];
            "status": components['schemas']['MemoryStatus'];
            "superseded_by"?: components['schemas']['MemoryId'] | null;
            "title"?: string | null;
            "visibility"?: components['schemas']['Visibility'];
        };
        "MemoryScope": {
            "kind": string;
            "value": string;
        };
        "MemoryStatus": "active" | "review" | "superseded" | "contradicted" | "archived" | "forgotten" | "working";
        "MemorySupersedeResponse": {
            "edge": components['schemas']['MemoryEdgeItem'];
            "replacement_id": string;
            "superseded_id": string;
        };
        "MemoryType": "decision" | "fact" | "preference" | "task" | "bug" | "procedure" | "incident" | "entity" | "episode" | "working";
        "MetadataChange": {
            "field": string;
            "new"?: string | null;
            "old"?: string | null;
        };
        "MetadataMap": Record<string, unknown>;
        "MobileChatItem": {
            "kind": string;
            "payload"?: Record<string, unknown>;
            "text"?: string | null;
            "timestamp": number;
        };
        "MobileSession": {
            "created_at": number;
            "draft"?: string | null;
            "first_message_preview": string;
            "id": string;
            "injected_op_count": number;
            "items"?: components['schemas']['MobileChatItem'][];
            "pinned_at"?: number | null;
            "source_refs"?: string[];
            "status"?: components['schemas']['MobileSessionStatus'];
            "sync_version"?: number;
            "title": string;
            "turn_count": number;
            "updated_at": number;
        };
        "MobileSessionDetailResponse": {
            "session": components['schemas']['MobileSession'];
        };
        "MobileSessionListResponse": {
            "sessions": components['schemas']['MobileSessionSummary'][];
        };
        "MobileSessionStatus": "active" | "archived" | "deleted" | "sync_conflict";
        "MobileSessionSummary": {
            "created_at": number;
            "first_message_preview": string;
            "id": string;
            "injected_op_count": number;
            "pinned_at"?: number | null;
            "title": string;
            "turn_count": number;
            "updated_at": number;
        };
        "MutationAction": "account_login_start" | "account_login_cancel" | "account_logout" | "account_rate_limit_reset_credit_consume" | "account_bedrock_setup" | "config_value_write" | "config_batch_write" | "mcp_server_reload" | "mcp_server_oauth_login" | "mcp_server_tool_call" | "mcp_server_event_stream_start" | "mcp_server_event_stream_stop" | "plugin_install" | "plugin_uninstall" | "plugin_share_checkout" | "plugin_share_save" | "plugin_share_delete" | "plugin_share_update_targets" | "marketplace_add" | "marketplace_remove" | "marketplace_upgrade" | "skill_config_write" | "skills_extra_roots_set" | "external_agent_config_import" | "external_agent_config_import_record_history" | "experimental_feature_enablement_set";
        "OperationPhase": "pending" | "approved" | "denied" | "expired" | "executing" | "reconciled" | "failed" | "ambiguous" | "rollback_required" | "recovery_required";
        "OutputPolicy": {
            "artifact_mode": components['schemas']['ArtifactMode'];
            "include_progress": boolean;
            "inline_limit_bytes": number;
            "json": boolean;
            "response_mode": components['schemas']['ResponseMode'];
        };
        "PageInfo": {
            "limit": number;
            "next_cursor"?: string | null;
            "total"?: number | null;
        };
        "Page_ArtifactSummary": {
            "items": {
            "artifact_id": components['schemas']['ArtifactId'];
            "content_type"?: string | null;
            "created_at": components['schemas']['Timestamp'];
            "job_id"?: components['schemas']['JobId'] | null;
            "kind": components['schemas']['ArtifactKind'];
            "label"?: string | null;
            "size_bytes": number;
            "source_id"?: components['schemas']['SourceId'] | null;
        }[];
            "limit": number;
            "next_cursor"?: string | null;
            "total"?: number | null;
        };
        "Page_JobSummary": {
            "items": {
            "counts"?: components['schemas']['StageCounts'] | null;
            "created_at": components['schemas']['Timestamp'];
            "job_id": components['schemas']['JobId'];
            "kind": components['schemas']['JobKind'];
            "last_error"?: components['schemas']['SourceError'] | null;
            "phase": components['schemas']['PipelinePhase'];
            "source_id"?: components['schemas']['SourceId'] | null;
            "status": components['schemas']['LifecycleStatus'];
            "updated_at": components['schemas']['Timestamp'];
            "watch_id"?: components['schemas']['WatchId'] | null;
        }[];
            "limit": number;
            "next_cursor"?: string | null;
            "total"?: number | null;
        };
        "Page_UploadStatus": {
            "items": {
            "artifact_id"?: components['schemas']['ArtifactId'] | null;
            "bytes_received": number;
            "content_type": string;
            "created_at": components['schemas']['Timestamp'];
            "expires_at": components['schemas']['Timestamp'];
            "filename": string;
            "purpose": components['schemas']['UploadPurpose'];
            "retention_until"?: components['schemas']['Timestamp'] | null;
            "sha256"?: string | null;
            "size_bytes": number;
            "source_ref"?: string | null;
            "status": components['schemas']['UploadStatusKind'];
            "upload_id": components['schemas']['UploadId'];
        }[];
            "limit": number;
            "next_cursor"?: string | null;
            "total"?: number | null;
        };
        "Page_WatchSummary": {
            "items": {
            "enabled": boolean;
            "last_job_id"?: components['schemas']['JobId'] | null;
            "last_status"?: components['schemas']['LifecycleStatus'] | null;
            "next_run_at": components['schemas']['Timestamp'];
            "schedule": components['schemas']['WatchSchedule'];
            "source_id": components['schemas']['SourceId'];
            "watch_id": components['schemas']['WatchId'];
        }[];
            "limit": number;
            "next_cursor"?: string | null;
            "total"?: number | null;
        };
        "PanelCollectionsResponse": {
            "collections": string[];
        };
        "ParserHint": {
            "options": components['schemas']['MetadataMap'];
            "parser_id": string;
            "reason": string;
        };
        "PipelinePhase": "queued" | "requested" | "resolving" | "routing" | "authorizing" | "planning" | "leasing" | "discovering" | "diffing" | "fetching" | "rendering" | "enriching" | "normalizing" | "parsing" | "graphing" | "preparing" | "batching" | "embedding" | "vectorizing" | "upserting" | "retrieving" | "synthesizing" | "evaluating" | "publishing" | "cleaning" | "complete" | "canceled";
        "ProviderId": string;
        "ProviderKind": "llm" | "embedding" | "vector" | "search" | "fetch" | "render" | "parser" | "network_capture" | "artifact" | "ledger" | "graph" | "memory" | "job" | "watch" | "config" | "credential" | "cache" | "security" | "rate_limiter" | "health_probe";
        "ProviderListResponse": {
            "providers": components['schemas']['ProviderSummary'][];
        };
        "ProviderRequirement": {
            "capability": string;
            "provider_kind": components['schemas']['ProviderKind'];
            "reason": string;
            "required": boolean;
        };
        "ProviderSummary": {
            "detail": unknown;
            "id": string;
            "ok": boolean;
        };
        "PruneCounts": {
            "artifacts": number;
            "cache_entries": number;
            "graph_edges": number;
            "graph_nodes": number;
            "jobs": number;
            "ledger_generations": number;
            "memory_records": number;
            "vector_points": number;
        };
        "PruneEstimate": {
            "artifacts": number;
            "cache_entries": number;
            "graph_edges": number;
            "graph_nodes": number;
            "jobs": number;
            "ledger_generations": number;
            "memory_records": number;
            "vector_points": number;
        };
        "PruneExecRequest": {
            "confirm"?: boolean;
            "prune_plan_id": string;
            "reason"?: string;
        };
        "PrunePlan": {
            "destructive": boolean;
            "estimated": components['schemas']['PruneEstimate'];
            "job_id": components['schemas']['JobId'];
            "requires_admin": boolean;
            "selector": components['schemas']['PruneSelector'];
            "steps": components['schemas']['PruneStep'][];
            "warnings": components['schemas']['SourceWarning'][];
        };
        "PrunePlanRequest": {
            "generation"?: string | null;
            "target": string;
        };
        "PruneResult": {
            "cleanup_debt_remaining": number;
            "deleted_counts": components['schemas']['PruneCounts'];
            "job_id": components['schemas']['JobId'];
            "status": components['schemas']['LifecycleStatus'];
            "steps": components['schemas']['PruneStepResult'][];
        };
        "PruneSelector": {
            "kind": "source";
            "source_id": components['schemas']['SourceId'];
        } | {
            "generation": components['schemas']['SourceGenerationId'];
            "kind": "generation";
            "source_id": components['schemas']['SourceId'];
        } | {
            "debt_id": components['schemas']['CleanupDebtId'];
            "kind": "cleanup_debt";
        } | {
            "collection": string;
            "kind": "collection";
        };
        "PruneStep": {
            "description": string;
            "estimated_deletes": number;
            "generation"?: components['schemas']['SourceGenerationId'] | null;
            "graph_edge_ids"?: components['schemas']['GraphEdgeId'][] | null;
            "graph_stable_keys"?: string[] | null;
            "memory_ids"?: components['schemas']['MemoryId'][] | null;
            "source_id"?: components['schemas']['SourceId'] | null;
            "target": components['schemas']['PruneTargetKind'];
            "vector_selector"?: components['schemas']['VectorDeleteSelector'] | null;
        };
        "PruneStepResult": {
            "deleted": number;
            "generation"?: components['schemas']['SourceGenerationId'] | null;
            "skipped_reason"?: string | null;
            "source_id"?: components['schemas']['SourceId'] | null;
            "status": components['schemas']['LifecycleStatus'];
            "target": components['schemas']['PruneTargetKind'];
        };
        "PruneTargetKind": "vector" | "artifact" | "graph" | "memory" | "ledger" | "job_retention" | "cache";
        "QueryHit": {
            "chunk_index"?: number | null;
            "chunking_method"?: string | null;
            "citation": components['schemas']['CanonicalCitation'];
            "content_kind"?: string | null;
            "end_line"?: number | null;
            "file_path"?: string | null;
            "file_type"?: string | null;
            "kind"?: string | null;
            "language"?: string | null;
            "provider"?: string | null;
            "rank": number;
            "rerank_score": number;
            "score": number;
            "score_kind"?: components['schemas']['QueryScoreKind'] | null;
            "snippet": string;
            "source": string;
            "start_line"?: number | null;
            "symbol"?: string | null;
            "symbol_extraction_status"?: string | null;
            "url": string;
        };
        "QueryProjectionInput": {
            "input": string;
        };
        "QueryResult": {
            "results": components['schemas']['QueryHit'][];
            "warnings"?: components['schemas']['SourceWarning'][];
        };
        "QueryScoreKind": "dense_similarity" | "hybrid_fusion" | "code_search";
        "ReadAction": "account_read" | "rate_limits_read" | "account_usage_read" | "account_workspace_messages_read" | "account_bedrock_discover" | "models_list" | "model_provider_capabilities_read" | "collaboration_modes_list" | "permission_profiles_list" | "config_read" | "config_requirements_read" | "mcp_servers_list" | "mcp_server_resource_read" | "plugins_list" | "plugins_installed" | "plugin_search" | "plugin_read" | "plugin_skill_read" | "plugin_share_list" | "skills_list" | "external_agent_config_detect" | "external_agent_config_import_read_histories" | "hooks_list" | "apps_list" | "apps_installed" | "app_read" | "experimental_features_list";
        "ReadinessBody": {
            "ok": boolean;
            "qdrant": string;
            "sqlite": string;
            "tei": string;
        };
        "ReconcileOperationBody": {
            "disposition_note"?: string | null;
            "effect_applied"?: boolean | null;
            "without_replay"?: boolean;
        };
        "ReconcileOperationResponse": {
            "operation_id": number;
            "phase": components['schemas']['OperationPhase'];
        };
        "RecordedEvent": {
            "cursor": components['schemas']['EventCursor'];
            "event": components['schemas']['EventKind'];
        };
        "RedactionMetadata": {
            "detector_count": number;
            "detector_names": string[];
            "dropped_field_count": number;
            "redacted_field_count": number;
            "redaction_status": components['schemas']['RedactionStatus'];
            "redaction_version": string;
            "visibility": components['schemas']['Visibility'];
        };
        "RedactionStatus": "clean" | "redacted" | "failed";
        "RenderMode": "http" | "chrome" | "auto-switch";
        "ResetChunkReceipt": {
            "checkpoint": string;
            "chunk_id": string;
            "item_count": number;
            "status": string;
            "store": string;
        };
        "ResetCreated": {
            "qdrant_collections": string[];
            "sqlite_schema_version": number;
        };
        "ResetDeleted": {
            "artifact_files": number;
            "qdrant_collections": string[];
            "sqlite_tables": number;
        };
        "ResetEstimate": {
            "artifact_files": number;
            "qdrant_collections": number;
            "qdrant_points": number;
            "sqlite_rows": number;
            "sqlite_tables": number;
        };
        "ResetExecRequest": {
            "confirm"?: boolean;
            "reason"?: string;
            "reset_plan_id": string;
        };
        "ResetExecutionState": "Planned" | "Executing" | "Completed" | "CompletedDegraded" | "Blocked" | "Failed";
        "ResetPlan": {
            "auth_snapshot_id": string;
            "blockers": string[];
            "config_snapshot_id": string;
            "confirmation_text": string;
            "estimates": components['schemas']['ResetEstimate'];
            "expires_at_utc": string;
            "inventory_checksum": string;
            "plan_id": string;
            "receipt_path"?: string | null;
            "reset_id": string;
            "stores": string[];
        };
        "ResetPlanRequest": {
            "collection"?: string | null;
            "dry_run"?: boolean;
            "include_artifacts"?: boolean | null;
            "include_config"?: boolean;
            "reason"?: string;
            "stores"?: string[];
        };
        "ResetResult": {
            "audit_events": string[];
            "auth_snapshot_id": string;
            "blockers": string[];
            "chunks": components['schemas']['ResetChunkReceipt'][];
            "config_snapshot_id": string;
            "confirmation_text": string;
            "created": components['schemas']['ResetCreated'];
            "deleted": components['schemas']['ResetDeleted'];
            "dry_run": boolean;
            "estimates": components['schemas']['ResetEstimate'];
            "execution_state": components['schemas']['ResetExecutionState'];
            "inventory_checksum": string;
            "plan": components['schemas']['ResetStorePlan'][];
            "plan_expires_at_utc": string;
            "plan_id": string;
            "receipt_path"?: string | null;
            "reset_id": string;
            "reset_plan": components['schemas']['ResetPlan'];
            "stores": string[];
            "warnings": string[];
        };
        "ResetStorePlan": {
            "detail": string;
            "item_count"?: number | null;
            "location": string;
            "non_empty": boolean;
            "store": string;
        };
        "ResolvedSource": {
            "adapter": components['schemas']['AdapterRef'];
            "authority": components['schemas']['AuthorityLevel'];
            "available_scopes": components['schemas']['SourceScope'][];
            "canonical_uri": string;
            "confidence": number;
            "default_scope": components['schemas']['SourceScope'];
            "graph"?: components['schemas']['GraphRef'][];
            "reason": string;
            "source": string;
            "source_kind": components['schemas']['SourceKind'];
            "warnings": components['schemas']['SourceWarning'][];
        };
        "ResponseMode": "auto" | "summary" | "full" | "inline" | "artifact" | "path" | "job_only";
        "RestAskRequest": {
            "agent"?: components['schemas']['AgentTurnOptions'] | null;
            "ask_authoritative_boost"?: number | null;
            "ask_authoritative_domains"?: string[] | null;
            "ask_backfill_chunks"?: number | null;
            "ask_candidate_limit"?: number | null;
            "ask_chunk_limit"?: number | null;
            "ask_doc_chunk_limit"?: number | null;
            "ask_doc_fetch_concurrency"?: number | null;
            "ask_full_docs"?: number | null;
            "ask_hybrid_candidates"?: number | null;
            "ask_max_context_chars"?: number | null;
            "ask_min_citations_nontrivial"?: number | null;
            "ask_min_relevance_score"?: number | null;
            "before"?: string | null;
            "collection"?: string | null;
            "diagnostics"?: boolean | null;
            "explain"?: boolean | null;
            "hybrid_search"?: boolean | null;
            "loadout"?: components['schemas']['LoadoutBinding'] | null;
            "query": string;
            "since"?: string | null;
            "source_kinds"?: components['schemas']['SourceKind'][] | null;
            "source_urls"?: string[] | null;
        };
        "RestBrandRequest": {
            "url": string;
        };
        "RestChatRequest": {
            "agent"?: components['schemas']['AgentTurnOptions'] | null;
            "loadout"?: components['schemas']['LoadoutBinding'] | null;
            "message": string;
            "session_id"?: string | null;
        };
        "RestChatResponse": {
            "agent"?: components['schemas']['AgentTurnResult'] | null;
            "answer": string;
            "loadout"?: components['schemas']['LoadoutResolution'] | null;
            "message": string;
            "model"?: string | null;
        };
        "RestDiffRequest": {
            "render_mode"?: components['schemas']['RenderMode'] | null;
            "url_a": string;
            "url_b": string;
        };
        "RestEvaluateRequest": {
            "before"?: string | null;
            "collection"?: string | null;
            "diagnostics"?: boolean | null;
            "hybrid_search"?: boolean | null;
            "question": string;
            "retrieval_ab"?: boolean | null;
            "since"?: string | null;
        };
        "RestExtractMode": "auto";
        "RestExtractRequest": {
            "collection"?: string | null;
            "embed"?: boolean | null;
            "headers"?: string[];
            "max_pages"?: number | null;
            "mode"?: components['schemas']['RestExtractMode'] | null;
            "prompt"?: string | null;
            "render_mode"?: components['schemas']['RenderMode'] | null;
            "urls": string[];
        };
        "RestMapRequest": {
            "limit"?: number | null;
            "offset"?: number | null;
            "url": string;
        };
        "RestMemoryEdgeType": "relates_to" | "supersedes";
        "RestMemoryNodeType": "decision" | "fact" | "preference" | "task" | "bug";
        "RestMemoryRequest": {
            "amount"?: number | null;
            "archive_sources"?: boolean | null;
            "body"?: string | null;
            "confidence"?: number | null;
            "depth"?: number | null;
            "edge_type"?: components['schemas']['RestMemoryEdgeType'] | null;
            "file"?: string | null;
            "id"?: string | null;
            "limit"?: number | null;
            "memory_ids"?: string[] | null;
            "memory_type"?: components['schemas']['RestMemoryNodeType'] | null;
            "pinned"?: boolean | null;
            "project"?: string | null;
            "query"?: string | null;
            "reason"?: string | null;
            "repo"?: string | null;
            "source_id"?: string | null;
            "status"?: string | null;
            "strategy"?: string | null;
            "subaction"?: components['schemas']['RestMemorySubaction'] | null;
            "target_id"?: string | null;
            "title"?: string | null;
            "token_budget"?: number | null;
        };
        "RestMemorySubaction": "remember" | "list" | "search" | "show" | "link" | "supersede" | "context" | "reinforce" | "contradict" | "pin" | "archive" | "forget" | "review" | "compact";
        "RestQueryRequest": {
            "before"?: string | null;
            "collection"?: string | null;
            "hybrid_search"?: boolean | null;
            "limit"?: number | null;
            "offset"?: number | null;
            "query": string;
            "since"?: string | null;
            "source_kinds"?: components['schemas']['SourceKind'][] | null;
            "source_urls"?: string[] | null;
        };
        "RestResearchRequest": {
            "auto_source"?: boolean | null;
            "limit"?: number | null;
            "offset"?: number | null;
            "query": string;
            "time_range"?: string | null;
        };
        "RestRetrieveRequest": {
            "before"?: string | null;
            "collection"?: string | null;
            "cursor"?: string | null;
            "max_points"?: number | null;
            "since"?: string | null;
            "token_budget"?: number | null;
            "url": string;
        };
        "RestScreenshotRequest": {
            "full_page"?: boolean | null;
            "url": string;
            "viewport"?: string | null;
        };
        "RestSearchRequest": {
            "auto_source"?: boolean | null;
            "limit"?: number | null;
            "offset"?: number | null;
            "query": string;
            "time_range"?: string | null;
        };
        "RestSuggestRequest": {
            "collection"?: string | null;
            "focus"?: string | null;
        };
        "RestSummarizeRequest": {
            "exclude_selector"?: string | null;
            "headers"?: string[];
            "render_mode"?: components['schemas']['RenderMode'] | null;
            "root_selector"?: string | null;
            "url"?: string | null;
            "urls"?: string[] | null;
        };
        "RetrieveResult": {
            "backend"?: components['schemas']['DocumentBackend'] | null;
            "chunk_count": number;
            "content": string;
            "matched_url"?: string | null;
            "next_cursor"?: string | null;
            "refresh_status"?: string | null;
            "remaining_tokens_estimate"?: number | null;
            "requested_url"?: string | null;
            "token_estimate"?: number | null;
            "truncated"?: boolean;
            "variant_errors"?: components['schemas']['ServiceRetrieveVariantError'][];
            "warnings"?: string[];
        };
        "RoutePlan": {
            "adapter": components['schemas']['AdapterRef'];
            "chunking_hints": components['schemas']['ChunkHint'][];
            "credential_requirements": components['schemas']['CredentialRequirement'][];
            "execution_affinity": components['schemas']['ExecutionAffinity'];
            "graph_fact_kinds": string[];
            "option_schema_id": string;
            "parser_hints": components['schemas']['ParserHint'][];
            "provider_requirements": components['schemas']['ProviderRequirement'][];
            "refresh_supported": boolean;
            "safety_class": components['schemas']['SafetyClass'];
            "scope": components['schemas']['SourceScope'];
            "source": components['schemas']['ResolvedSource'];
            "validated_options": components['schemas']['AdapterOptions'];
            "watch_supported": boolean;
        };
        "RpcProbeResult": {
            "methods"?: string[];
            "protocol"?: components['schemas']['RpcProtocol'] | null;
            "server_name"?: string | null;
            "server_version"?: string | null;
            "tools"?: string[];
            "transport"?: components['schemas']['RpcTransport'] | null;
        };
        "RpcProtocol": "jsonrpc2" | "openrpc" | "mcp";
        "RpcTransport": "http" | "sse";
        "SafetyClass": "public_network" | "authenticated_network" | "local_filesystem" | "tool_execution";
        "ScrapeOptions": {
            "collection"?: string | null;
            "execution"?: components['schemas']['ExecutionPolicy'];
            "options"?: components['schemas']['AdapterOptions'];
            "output"?: components['schemas']['OutputPolicy'];
            "refresh"?: components['schemas']['SourceRefreshPolicy'];
        };
        "ScrapeRequest": {
            "inputs": components['schemas']['SourceProjectionInput'][];
            "options"?: components['schemas']['ScrapeOptions'];
        };
        "ScreenshotResult": {
            "artifact_id": components['schemas']['ArtifactId'];
            "captured_at": components['schemas']['Timestamp'];
            "height": number;
            "warnings": components['schemas']['SourceWarning'][];
            "width": number;
        };
        "SecretRef": {
            "key": string;
            "label": string;
            "provider": string;
        };
        "ServerInfo": {
            "minimum_client_schema_version": string;
            "required_request_fields"?: string[];
            "schema_version": string;
            "supported_actions"?: string[];
            "supported_routes": string[];
            "version": string;
        };
        "ServerRequestRespondedResponse": {
            "request_id": number;
            "responded": boolean;
        };
        "ServerRequestResponseBody": {
            "approved": boolean;
            "boot_id": number;
            "response"?: unknown;
        };
        "ServiceRetrieveVariantError": {
            "error": string;
            "url": string;
        };
        "Severity": "debug" | "info" | "warning" | "degraded" | "failed" | "fatal";
        "SourceCounts": {
            "bytes_total": number;
            "chunks_total": number;
            "documents_skipped"?: number;
            "documents_total": number;
            "items_changed": number;
            "items_total": number;
            "vector_points_total": number;
        };
        "SourceError": {
            "cause"?: string | null;
            "code": string;
            "message": string;
            "provider_id"?: components['schemas']['ProviderId'] | null;
            "retryable": boolean;
            "severity": components['schemas']['Severity'];
            "source_item_key"?: components['schemas']['SourceItemKey'] | null;
        };
        "SourceGenerationId": string;
        "SourceId": string;
        "SourceIntent": "acquire" | "refresh" | "watch" | "map";
        "SourceItemKey": string;
        "SourceKind": "web" | "local" | "git" | "registry" | "feed" | "reddit" | "youtube" | "session" | "cli_tool" | "mcp_tool" | "memory" | "upload";
        "SourceLimits": {
            "max_bytes_per_item"?: number | null;
            "max_chunks"?: number | null;
            "max_depth"?: number | null;
            "max_items"?: number | null;
            "max_pages"?: number | null;
            "max_total_bytes"?: number | null;
            "provider_timeout_ms"?: number | null;
        };
        "SourceProjectionInput": {
            "idempotency_key"?: string | null;
            "input": string;
        };
        "SourceRange": {
            "byte_end"?: number | null;
            "byte_start"?: number | null;
            "char_end"?: number | null;
            "char_start"?: number | null;
            "csv_row"?: number | null;
            "dom_selector"?: string | null;
            "json_pointer"?: string | null;
            "line_end"?: number | null;
            "line_start"?: number | null;
            "session_turn_id"?: string | null;
            "time_end_ms"?: number | null;
            "time_start_ms"?: number | null;
            "turn_end"?: string | null;
            "turn_start"?: string | null;
            "xml_xpath"?: string | null;
            "yaml_path"?: string | null;
        };
        "SourceRefreshPolicy": "if_stale" | "force" | "never";
        "SourceRequest": {
            "adapter"?: string | null;
            "authority_hint"?: components['schemas']['AuthorityHint'] | null;
            "collection"?: string | null;
            "embed"?: boolean;
            "execution"?: components['schemas']['ExecutionPolicy'];
            "idempotency_key"?: string | null;
            "intent"?: components['schemas']['SourceIntent'];
            "limits"?: components['schemas']['SourceLimits'];
            "metadata"?: components['schemas']['MetadataMap'];
            "options"?: components['schemas']['AdapterOptions'];
            "output"?: components['schemas']['OutputPolicy'];
            "refresh"?: components['schemas']['SourceRefreshPolicy'];
            "scope"?: components['schemas']['SourceScope'] | null;
            "source": string;
            "watch"?: components['schemas']['SourceWatchPolicy'];
        };
        "SourceResult": {
            "adapter": components['schemas']['AdapterRef'];
            "artifacts"?: components['schemas']['ArtifactRef'][];
            "canonical_uri": string;
            "counts": components['schemas']['SourceCounts'];
            "errors"?: components['schemas']['SourceError'][];
            "graph": components['schemas']['GraphWriteSummary'];
            "inline"?: components['schemas']['InlineSourceResult'] | null;
            "job"?: components['schemas']['JobDescriptor'] | null;
            "job_id": components['schemas']['JobId'];
            "ledger": components['schemas']['LedgerSummary'];
            "scope": components['schemas']['SourceScope'];
            "source_id": components['schemas']['SourceId'];
            "source_kind": components['schemas']['SourceKind'];
            "status": components['schemas']['LifecycleStatus'];
            "warnings": components['schemas']['SourceWarning'][];
            "watch"?: components['schemas']['WatchResult'] | null;
        };
        "SourceScope": "page" | "site" | "docs" | "repo" | "workspace" | "branch" | "org" | "package" | "version" | "feed" | "subreddit" | "thread" | "comment" | "video" | "playlist" | "channel" | "issue" | "pull_request" | "merge_request" | "release" | "wiki" | "file" | "directory" | "map" | "tool" | "script" | "api";
        "SourceSummary": {
            "adapter": components['schemas']['AdapterRef'];
            "authority": components['schemas']['AuthorityLevel'];
            "canonical_uri": string;
            "counts": components['schemas']['SourceCounts'];
            "created_at": components['schemas']['Timestamp'];
            "display_name": string;
            "graph_node_ids"?: components['schemas']['GraphNodeId'][];
            "last_job_id"?: components['schemas']['JobId'] | null;
            "last_refreshed_at"?: components['schemas']['Timestamp'] | null;
            "source_id": components['schemas']['SourceId'];
            "source_kind": components['schemas']['SourceKind'];
            "status": components['schemas']['LifecycleStatus'];
            "tags"?: string[];
            "updated_at": components['schemas']['Timestamp'];
            "user_label"?: string | null;
            "watch_id"?: components['schemas']['WatchId'] | null;
        };
        "SourceWarning": {
            "code": string;
            "message": string;
            "retryable": boolean;
            "severity": components['schemas']['Severity'];
            "source_item_key"?: components['schemas']['SourceItemKey'] | null;
        };
        "SourceWatchPolicy": "disabled" | "ensure" | "enabled";
        "SourcesResponse": components['schemas']['IndexedSourcesResponse'] | components['schemas']['DomainSourcesResponse'];
        "StageCounts": {
            "bytes_done": number;
            "bytes_total"?: number | null;
            "chunks_done": number;
            "chunks_total"?: number | null;
            "documents_done": number;
            "documents_total"?: number | null;
            "items_done": number;
            "items_total"?: number | null;
        };
        "StageId": string;
        "StoredPrunePlan": {
            "expires_at_utc": string;
            "inventory_checksum": string;
            "plan": components['schemas']['PrunePlan'];
            "reason": string;
        };
        "StreamEvent": {
            "data"?: unknown;
            "error"?: components['schemas']['ApiError'] | null;
            "event_id": string;
            "job_id"?: components['schemas']['JobId'] | null;
            "kind": components['schemas']['StreamKind'];
            "request_id"?: string | null;
            "sequence": number;
            "timestamp": components['schemas']['Timestamp'];
            "warning"?: components['schemas']['SourceWarning'] | null;
        };
        "StreamKind": "progress" | "token" | "citation" | "artifact" | "warning" | "error" | "final";
        "SuccessEnvelope_QueryResult": {
            "artifacts": components['schemas']['ArtifactRef'][];
            "contract_version": string;
            "data": {
            "results": components['schemas']['QueryHit'][];
            "warnings"?: components['schemas']['SourceWarning'][];
        };
            "job"?: components['schemas']['JobDescriptor'] | null;
            "ok": boolean;
            "pagination"?: components['schemas']['PageInfo'] | null;
            "request_id": string;
            "trace": components['schemas']['TraceContext'];
            "warnings": components['schemas']['SourceWarning'][];
        };
        "SuccessEnvelope_RetrieveResult": {
            "artifacts": components['schemas']['ArtifactRef'][];
            "contract_version": string;
            "data": {
            "backend"?: components['schemas']['DocumentBackend'] | null;
            "chunk_count": number;
            "content": string;
            "matched_url"?: string | null;
            "next_cursor"?: string | null;
            "refresh_status"?: string | null;
            "remaining_tokens_estimate"?: number | null;
            "requested_url"?: string | null;
            "token_estimate"?: number | null;
            "truncated"?: boolean;
            "variant_errors"?: components['schemas']['ServiceRetrieveVariantError'][];
            "warnings"?: string[];
        };
            "job"?: components['schemas']['JobDescriptor'] | null;
            "ok": boolean;
            "pagination"?: components['schemas']['PageInfo'] | null;
            "request_id": string;
            "trace": components['schemas']['TraceContext'];
            "warnings": components['schemas']['SourceWarning'][];
        };
        "Timestamp": string;
        "TraceContext": {
            "attributes": components['schemas']['MetadataMap'];
            "parent_span_id"?: string | null;
            "sampled": boolean;
            "span_id"?: string | null;
            "trace_id": string;
        };
        "UploadAbortRequest": {
            "reason"?: string | null;
        };
        "UploadAbortResult": {
            "deleted": boolean;
            "upload_id": components['schemas']['UploadId'];
        };
        "UploadCompleteRequest": {
            "sha256"?: string | null;
            "source_options"?: components['schemas']['MetadataMap'];
        };
        "UploadCompleteResult": {
            "artifact_id": components['schemas']['ArtifactId'];
            "source_ref": string;
            "upload_id": components['schemas']['UploadId'];
            "warnings": components['schemas']['SourceWarning'][];
        };
        "UploadCreateRequest": {
            "content_type": string;
            "filename": string;
            "metadata"?: components['schemas']['MetadataMap'];
            "purpose": components['schemas']['UploadPurpose'];
            "sha256"?: string | null;
            "size_bytes": number;
            "source_hint"?: string | null;
            "source_id"?: components['schemas']['SourceId'] | null;
        };
        "UploadCreateResult": {
            "expires_at": components['schemas']['Timestamp'];
            "put_url": string;
            "upload_id": components['schemas']['UploadId'];
        };
        "UploadId": string;
        "UploadListRequest": {
            "cursor"?: string | null;
            "limit"?: number | null;
            "status"?: components['schemas']['UploadStatusKind'] | null;
        };
        "UploadPurpose": "source_artifact" | "import" | "evaluation";
        "UploadStatus": {
            "artifact_id"?: components['schemas']['ArtifactId'] | null;
            "bytes_received": number;
            "content_type": string;
            "created_at": components['schemas']['Timestamp'];
            "expires_at": components['schemas']['Timestamp'];
            "filename": string;
            "purpose": components['schemas']['UploadPurpose'];
            "retention_until"?: components['schemas']['Timestamp'] | null;
            "sha256"?: string | null;
            "size_bytes": number;
            "source_ref"?: string | null;
            "status": components['schemas']['UploadStatusKind'];
            "upload_id": components['schemas']['UploadId'];
        };
        "UploadStatusKind": "pending" | "received" | "completed" | "aborted" | "expired";
        "UpsertMobileSessionRequest": {
            "session": components['schemas']['MobileSession'];
        };
        "UpsertMobileSessionResponse": {
            "ok": boolean;
            "session": components['schemas']['MobileSession'];
        };
        "VectorDeleteSelector": {
            "collection": string;
            "generation"?: components['schemas']['SourceGenerationId'] | null;
            "kind": "source";
            "source_id": components['schemas']['SourceId'];
        } | {
            "collection": string;
            "generation": components['schemas']['SourceGenerationId'];
            "kind": "generation";
            "source_id": components['schemas']['SourceId'];
        } | {
            "collection": string;
            "kind": "collection";
        } | {
            "collection": string;
            "document_id": components['schemas']['DocumentId'];
            "generation"?: components['schemas']['SourceGenerationId'] | null;
            "kind": "document";
        } | {
            "chunk_ids": components['schemas']['ChunkId'][];
            "collection": string;
            "kind": "chunks";
        } | {
            "collection": string;
            "kind": "points";
            "point_ids": components['schemas']['VectorPointId'][];
        } | {
            "canonical_uri": string;
            "collection": string;
            "kind": "canonical_uri";
            "match_prefix": boolean;
        } | {
            "collection": string;
            "filter": unknown;
            "kind": "filter";
        };
        "VectorPointId": string;
        "Visibility": "public" | "internal" | "sensitive" | "redacted" | "derived";
        "WatchDeleteResponse": {
            "deleted": boolean;
            "watch_id": string;
        };
        "WatchExecRequest": {
            "reason"?: string | null;
            "refresh"?: components['schemas']['SourceRefreshPolicy'] | null;
            "wait"?: boolean | null;
        };
        "WatchHistoryResult": {
            "jobs": components['schemas']['JobDescriptor'][];
            "next_cursor"?: string | null;
            "watch_id": components['schemas']['WatchId'];
        };
        "WatchId": string;
        "WatchRequest": {
            "collection"?: string | null;
            "embed"?: boolean;
            "enabled"?: boolean | null;
            "limits"?: components['schemas']['SourceLimits'];
            "metadata"?: components['schemas']['MetadataMap'];
            "options": components['schemas']['AdapterOptions'];
            "schedule": components['schemas']['WatchSchedule'];
            "scope"?: components['schemas']['SourceScope'] | null;
            "source": string;
        };
        "WatchResult": {
            "adapter": components['schemas']['AdapterRef'];
            "canonical_uri": string;
            "enabled": boolean;
            "job"?: components['schemas']['JobDescriptor'] | null;
            "latest_job"?: components['schemas']['JobDescriptor'] | null;
            "schedule": components['schemas']['WatchSchedule'];
            "scope": components['schemas']['SourceScope'];
            "source_id": components['schemas']['SourceId'];
            "warnings": components['schemas']['SourceWarning'][];
            "watch_id": components['schemas']['WatchId'];
        };
        "WatchSchedule": {
            "cron"?: string | null;
            "every_seconds": number;
            "timezone"?: string | null;
        };
        "WatchStatusResponse": {
            "latest_job_summary"?: components['schemas']['JobSummary'] | null;
            "watch": components['schemas']['WatchResult'];
        };
        "WatchSummary": {
            "enabled": boolean;
            "last_job_id"?: components['schemas']['JobId'] | null;
            "last_status"?: components['schemas']['LifecycleStatus'] | null;
            "next_run_at": components['schemas']['Timestamp'];
            "schedule": components['schemas']['WatchSchedule'];
            "source_id": components['schemas']['SourceId'];
            "watch_id": components['schemas']['WatchId'];
        };
        "WatchUpdateRequest": {
            "collection"?: string | null;
            "embed"?: boolean | null;
            "enabled"?: boolean | null;
            "limits"?: components['schemas']['SourceLimits'] | null;
            "metadata"?: components['schemas']['MetadataMap'] | null;
            "options"?: components['schemas']['AdapterOptions'] | null;
            "schedule"?: components['schemas']['WatchSchedule'] | null;
        };
    };
};

export type paths = {
    "/healthz": { get: operations["healthz"] };
    "/readyz": { get: operations["readyz"] };
    "/v1/agent/turns/{id}": { get: operations["v1_agent_status"] };
    "/v1/agent/turns/{id}/cancel": { post: operations["v1_agent_cancel"] };
    "/v1/agent/turns/{id}/events": { get: operations["v1_agent_events"] };
    "/v1/agent/turns/{id}/resume": { post: operations["v1_agent_resume"] };
    "/v1/artifacts": { get: operations["list_artifacts"] };
    "/v1/artifacts/{artifact_id}": { get: operations["get_artifact"] };
    "/v1/artifacts/{artifact_id}/content": { get: operations["artifact_content"] };
    "/v1/ask": { post: operations["v1_ask"] };
    "/v1/ask/stream": { post: operations["v1_ask_stream"] };
    "/v1/brand": { post: operations["brand"] };
    "/v1/capabilities": { get: operations["v1_capabilities"] };
    "/v1/chat": { post: operations["v1_chat"] };
    "/v1/chat/stream": { post: operations["v1_chat_stream"] };
    "/v1/code-search": { post: operations["codeSearch"] };
    "/v1/codex": { get: operations["snapshot_openapi_marker"] };
    "/v1/codex/events": { get: operations["events_openapi_marker"] };
    "/v1/codex/operations": { get: operations["list_operations_openapi_marker"]; post: operations["create_operation_openapi_marker"] };
    "/v1/codex/operations/{id}/approve": { post: operations["approve_operation_openapi_marker"] };
    "/v1/codex/operations/{id}/cancel": { post: operations["cancel_operation_openapi_marker"] };
    "/v1/codex/operations/{id}/execute": { post: operations["execute_operation_openapi_marker"] };
    "/v1/codex/operations/{id}/reconcile": { post: operations["reconcile_operation_openapi_marker"] };
    "/v1/codex/read": { post: operations["read_action_openapi_marker"] };
    "/v1/codex/server-requests/{id}/respond": { post: operations["respond_to_server_request_openapi_marker"] };
    "/v1/codex/{resource}": { get: operations["resource_openapi_marker"] };
    "/v1/collections": { get: operations["collections_openapi_marker"] };
    "/v1/crawl": { post: operations["crawlSources"] };
    "/v1/diff": { post: operations["diff"] };
    "/v1/doctor": { get: operations["doctor"] };
    "/v1/domains": { get: operations["domains"] };
    "/v1/embed": { post: operations["embedSources"] };
    "/v1/endpoints": { post: operations["endpoints"] };
    "/v1/evaluate": { post: operations["evaluate"] };
    "/v1/extract": { post: operations["start_extract"] };
    "/v1/graph/edges/{edge_id}": { get: operations["get_edge"] };
    "/v1/graph/kinds": { get: operations["kinds"] };
    "/v1/graph/nodes/{node_id}": { get: operations["get_node"] };
    "/v1/graph/nodes/{node_id}/edges": { get: operations["get_node_edges"] };
    "/v1/graph/query": { post: operations["graph_query"] };
    "/v1/graph/resolve": { post: operations["resolve"] };
    "/v1/graph/sources/{source_id}": { get: operations["get_source_subgraph"] };
    "/v1/ingest": { post: operations["ingestSources"] };
    "/v1/jobs": { get: operations["list_unified_jobs"]; delete: operations["clear_unified_jobs"] };
    "/v1/jobs/cleanup": { post: operations["cleanup_unified_jobs"] };
    "/v1/jobs/recover": { post: operations["recover_unified_jobs"] };
    "/v1/jobs/{id}": { get: operations["unified_job_status"] };
    "/v1/jobs/{id}/artifacts": { get: operations["unified_job_artifacts"] };
    "/v1/jobs/{id}/cancel": { post: operations["cancel_unified_job"] };
    "/v1/jobs/{id}/events": { get: operations["unified_job_events"] };
    "/v1/jobs/{id}/retry": { post: operations["retry_unified_job"] };
    "/v1/jobs/{id}/stream": { get: operations["unified_job_stream"] };
    "/v1/map": { post: operations["map"] };
    "/v1/memories": { get: operations["list_memories"]; post: operations["remember_memory"] };
    "/v1/memories/compact": { post: operations["compact_memories"] };
    "/v1/memories/context": { post: operations["memory_context"] };
    "/v1/memories/export": { post: operations["export_memories"] };
    "/v1/memories/import": { post: operations["import_memories"] };
    "/v1/memories/review": { post: operations["review_memories"] };
    "/v1/memories/search": { post: operations["search_memories"] };
    "/v1/memories/{memory_id}": { get: operations["show_memory"]; delete: operations["forget_memory"] };
    "/v1/memories/{memory_id}/archive": { post: operations["archive_memory"] };
    "/v1/memories/{memory_id}/compact": { post: operations["compact_one_memory"] };
    "/v1/memories/{memory_id}/contradict": { post: operations["contradict_memory"] };
    "/v1/memories/{memory_id}/link": { post: operations["link_memory"] };
    "/v1/memories/{memory_id}/pin": { post: operations["pin_memory"] };
    "/v1/memories/{memory_id}/reinforce": { post: operations["reinforce_memory"] };
    "/v1/memories/{memory_id}/supersede": { post: operations["supersede_memory"] };
    "/v1/mobile/sessions": { get: operations["list_mobile_sessions"] };
    "/v1/mobile/sessions/{id}": { get: operations["get_mobile_session"]; put: operations["upsert_mobile_session"]; delete: operations["delete_mobile_session"] };
    "/v1/providers": { get: operations["list_providers"] };
    "/v1/providers/{provider}": { get: operations["get_provider"] };
    "/v1/prune/exec": { post: operations["prune_exec"] };
    "/v1/prune/plan": { post: operations["prune_plan"] };
    "/v1/prune/plans/{plan_id}": { get: operations["prune_get_plan"] };
    "/v1/query": { post: operations["query"] };
    "/v1/research": { post: operations["research"] };
    "/v1/research/stream": { post: operations["research_stream"] };
    "/v1/reset/exec": { post: operations["execute_reset"] };
    "/v1/reset/plan": { post: operations["plan_reset"] };
    "/v1/reset/plans/{plan_id}": { get: operations["reset_get_plan"] };
    "/v1/resolve": { post: operations["resolve_source"] };
    "/v1/retrieve": { post: operations["retrieve"] };
    "/v1/scrape": { post: operations["scrapeSources"] };
    "/v1/screenshot": { post: operations["screenshot"] };
    "/v1/search": { post: operations["search"] };
    "/v1/sources": { get: operations["sources"]; post: operations["index_source"] };
    "/v1/sources/{source_id}": { get: operations["get_source"] };
    "/v1/stats": { get: operations["stats"] };
    "/v1/status": { get: operations["status"] };
    "/v1/suggest": { post: operations["suggest"] };
    "/v1/summarize": { post: operations["summarize"] };
    "/v1/summarize/stream": { post: operations["summarize_stream"] };
    "/v1/synthesis/account": { get: operations["status_openapi_marker"] };
    "/v1/synthesis/account/login": { post: operations["start_openapi_marker"] };
    "/v1/synthesis/account/login/cancel": { post: operations["cancel_openapi_marker"] };
    "/v1/uploads": { get: operations["list_uploads"]; post: operations["create_upload"] };
    "/v1/uploads/{upload_id}": { get: operations["get_upload"]; delete: operations["abort_upload"] };
    "/v1/uploads/{upload_id}/complete": { post: operations["complete_upload"] };
    "/v1/uploads/{upload_id}/content": { put: operations["put_upload_content"] };
    "/v1/watches": { get: operations["watches_list"]; post: operations["watches_create"] };
    "/v1/watches/{watch_id}": { get: operations["watches_get"]; patch: operations["watches_update"]; delete: operations["watches_delete"] };
    "/v1/watches/{watch_id}/exec": { post: operations["watches_exec"] };
    "/v1/watches/{watch_id}/history": { get: operations["watches_history"] };
    "/v1/watches/{watch_id}/pause": { post: operations["watches_pause"] };
    "/v1/watches/{watch_id}/resume": { post: operations["watches_resume"] };
    "/v1/watches/{watch_id}/status": { get: operations["watches_status"] };
};

export type operations = {
    "healthz": { method: "get"; path: "/healthz"; operationId: "healthz"; parameters: { query: Record<string, never>; path: Record<string, never> }; requestBody: never; responses: { "200": string }; security: never };
    "readyz": { method: "get"; path: "/readyz"; operationId: "readyz"; parameters: { query: Record<string, never>; path: Record<string, never> }; requestBody: never; responses: { "200": components['schemas']['ReadinessBody']; "503": components['schemas']['ReadinessBody'] }; security: never };
    "v1_agent_status": { method: "get"; path: "/v1/agent/turns/{id}"; operationId: "v1_agent_status"; parameters: { query: Record<string, never>; path: { "id": string } }; requestBody: never; responses: { "200": components['schemas']['AgentTurnResult']; "401": components['schemas']['ErrorBody']; "403": components['schemas']['ErrorBody']; "404": components['schemas']['ErrorBody'] }; security: "bearerAuth" | "oauth2" };
    "v1_agent_cancel": { method: "post"; path: "/v1/agent/turns/{id}/cancel"; operationId: "v1_agent_cancel"; parameters: { query: Record<string, never>; path: { "id": string } }; requestBody: never; responses: { "200": components['schemas']['AgentTurnResult']; "401": components['schemas']['ErrorBody']; "403": components['schemas']['ErrorBody']; "502": components['schemas']['ErrorBody'] }; security: "bearerAuth" | "oauth2" };
    "v1_agent_events": { method: "get"; path: "/v1/agent/turns/{id}/events"; operationId: "v1_agent_events"; parameters: { query: { "after"?: number }; path: { "id": string } }; requestBody: never; responses: { "200": unknown; "401": components['schemas']['ErrorBody']; "403": components['schemas']['ErrorBody']; "404": components['schemas']['ErrorBody'] }; security: "bearerAuth" | "oauth2" };
    "v1_agent_resume": { method: "post"; path: "/v1/agent/turns/{id}/resume"; operationId: "v1_agent_resume"; parameters: { query: Record<string, never>; path: { "id": string } }; requestBody: components['schemas']['AgentResumeRequest']; responses: { "200": components['schemas']['AgentTurnResult']; "401": components['schemas']['ErrorBody']; "403": components['schemas']['ErrorBody'] }; security: "bearerAuth" | "oauth2" };
    "list_artifacts": { method: "get"; path: "/v1/artifacts"; operationId: "list_artifacts"; parameters: { query: { "source_id"?: string; "job_id"?: string; "kind"?: string; "limit"?: number; "cursor"?: string }; path: Record<string, never> }; requestBody: never; responses: { "200": components['schemas']['Page_ArtifactSummary']; "400": components['schemas']['ErrorBody']; "401": components['schemas']['ErrorBody']; "403": components['schemas']['ErrorBody'] }; security: "bearerAuth" | "oauth2" };
    "get_artifact": { method: "get"; path: "/v1/artifacts/{artifact_id}"; operationId: "get_artifact"; parameters: { query: Record<string, never>; path: { "artifact_id": string } }; requestBody: never; responses: { "200": components['schemas']['ArtifactDetail']; "401": components['schemas']['ErrorBody']; "403": components['schemas']['ErrorBody']; "404": components['schemas']['ErrorBody'] }; security: "bearerAuth" | "oauth2" };
    "artifact_content": { method: "get"; path: "/v1/artifacts/{artifact_id}/content"; operationId: "artifact_content"; parameters: { query: { "download"?: boolean }; path: { "artifact_id": string } }; requestBody: never; responses: { "200": unknown; "401": components['schemas']['ErrorBody']; "403": components['schemas']['ErrorBody']; "404": components['schemas']['ErrorBody'] }; security: "bearerAuth" | "oauth2" };
    "v1_ask": { method: "post"; path: "/v1/ask"; operationId: "v1_ask"; parameters: { query: Record<string, never>; path: Record<string, never> }; requestBody: components['schemas']['RestAskRequest']; responses: { "200": unknown; "400": components['schemas']['ErrorBody']; "401": components['schemas']['ErrorBody']; "403": components['schemas']['ErrorBody']; "413": components['schemas']['ErrorBody']; "502": components['schemas']['ErrorBody']; "504": components['schemas']['ErrorBody'] }; security: "bearerAuth" | "oauth2" };
    "v1_ask_stream": { method: "post"; path: "/v1/ask/stream"; operationId: "v1_ask_stream"; parameters: { query: Record<string, never>; path: Record<string, never> }; requestBody: components['schemas']['RestAskRequest']; responses: { "200": string; "400": components['schemas']['ErrorBody']; "401": components['schemas']['ErrorBody']; "403": components['schemas']['ErrorBody']; "413": components['schemas']['ErrorBody'] }; security: "bearerAuth" | "oauth2" };
    "brand": { method: "post"; path: "/v1/brand"; operationId: "brand"; parameters: { query: Record<string, never>; path: Record<string, never> }; requestBody: components['schemas']['RestBrandRequest']; responses: { "200": components['schemas']['BrandResult']; "400": components['schemas']['ErrorBody']; "401": components['schemas']['ErrorBody']; "403": components['schemas']['ErrorBody']; "502": components['schemas']['ErrorBody'] }; security: "bearerAuth" | "oauth2" };
    "v1_capabilities": { method: "get"; path: "/v1/capabilities"; operationId: "v1_capabilities"; parameters: { query: Record<string, never>; path: Record<string, never> }; requestBody: never; responses: { "200": components['schemas']['ServerInfo']; "401": components['schemas']['ErrorBody']; "403": components['schemas']['ErrorBody'] }; security: "bearerAuth" | "oauth2" };
    "v1_chat": { method: "post"; path: "/v1/chat"; operationId: "v1_chat"; parameters: { query: Record<string, never>; path: Record<string, never> }; requestBody: components['schemas']['RestChatRequest']; responses: { "200": components['schemas']['RestChatResponse']; "400": components['schemas']['ErrorBody']; "401": components['schemas']['ErrorBody']; "403": components['schemas']['ErrorBody']; "413": components['schemas']['ErrorBody']; "502": components['schemas']['ErrorBody'] }; security: "bearerAuth" | "oauth2" };
    "v1_chat_stream": { method: "post"; path: "/v1/chat/stream"; operationId: "v1_chat_stream"; parameters: { query: Record<string, never>; path: Record<string, never> }; requestBody: components['schemas']['RestChatRequest']; responses: { "200": string; "400": components['schemas']['ErrorBody']; "401": components['schemas']['ErrorBody']; "403": components['schemas']['ErrorBody']; "413": components['schemas']['ErrorBody'] }; security: "bearerAuth" | "oauth2" };
    "codeSearch": { method: "post"; path: "/v1/code-search"; operationId: "codeSearch"; parameters: { query: Record<string, never>; path: Record<string, never> }; requestBody: components['schemas']['CodeSearchRequest']; responses: { "200": components['schemas']['BatchResult_QueryResult']; "400": components['schemas']['ErrorBody']; "401": components['schemas']['ErrorBody']; "403": components['schemas']['ErrorBody']; "413": components['schemas']['ErrorBody'] }; security: "bearerAuth" | "oauth2" };
    "snapshot_openapi_marker": { method: "get"; path: "/v1/codex"; operationId: "snapshot_openapi_marker"; parameters: { query: Record<string, never>; path: Record<string, never> }; requestBody: never; responses: { "200": components['schemas']['CodexControlSnapshot']; "401": components['schemas']['ErrorBody']; "403": components['schemas']['ErrorBody']; "404": components['schemas']['ErrorBody']; "503": components['schemas']['ErrorBody'] }; security: "bearerAuth" | "oauth2" };
    "events_openapi_marker": { method: "get"; path: "/v1/codex/events"; operationId: "events_openapi_marker"; parameters: { query: { "boot_id"?: number; "after"?: number; "limit"?: number }; path: Record<string, never> }; requestBody: never; responses: { "200": components['schemas']['RecordedEvent'][]; "401": components['schemas']['ErrorBody']; "403": components['schemas']['ErrorBody']; "502": components['schemas']['ErrorBody'] }; security: "bearerAuth" | "oauth2" };
    "list_operations_openapi_marker": { method: "get"; path: "/v1/codex/operations"; operationId: "list_operations_openapi_marker"; parameters: { query: Record<string, never>; path: Record<string, never> }; requestBody: never; responses: { "200": components['schemas']['ControlOperation'][]; "401": components['schemas']['ErrorBody']; "403": components['schemas']['ErrorBody']; "502": components['schemas']['ErrorBody'] }; security: "bearerAuth" | "oauth2" };
    "create_operation_openapi_marker": { method: "post"; path: "/v1/codex/operations"; operationId: "create_operation_openapi_marker"; parameters: { query: Record<string, never>; path: Record<string, never> }; requestBody: components['schemas']['CreateOperationBody']; responses: { "200": components['schemas']['ControlOperation']; "400": components['schemas']['ErrorBody']; "401": components['schemas']['ErrorBody']; "403": components['schemas']['ErrorBody'] }; security: "bearerAuth" | "oauth2" };
    "approve_operation_openapi_marker": { method: "post"; path: "/v1/codex/operations/{id}/approve"; operationId: "approve_operation_openapi_marker"; parameters: { query: Record<string, never>; path: { "id": number } }; requestBody: never; responses: { "200": components['schemas']['ApproveOperationResponse']; "400": components['schemas']['ErrorBody']; "401": components['schemas']['ErrorBody']; "403": components['schemas']['ErrorBody'] }; security: "bearerAuth" | "oauth2" };
    "cancel_operation_openapi_marker": { method: "post"; path: "/v1/codex/operations/{id}/cancel"; operationId: "cancel_operation_openapi_marker"; parameters: { query: Record<string, never>; path: { "id": number } }; requestBody: never; responses: { "200": components['schemas']['ReconcileOperationResponse']; "400": components['schemas']['ErrorBody']; "401": components['schemas']['ErrorBody']; "403": components['schemas']['ErrorBody'] }; security: "bearerAuth" | "oauth2" };
    "execute_operation_openapi_marker": { method: "post"; path: "/v1/codex/operations/{id}/execute"; operationId: "execute_operation_openapi_marker"; parameters: { query: Record<string, never>; path: { "id": number } }; requestBody: components['schemas']['ExecuteBody']; responses: { "200": components['schemas']['ExecuteOperationResponse']; "401": components['schemas']['ErrorBody']; "403": components['schemas']['ErrorBody']; "502": components['schemas']['ErrorBody'] }; security: "bearerAuth" | "oauth2" };
    "reconcile_operation_openapi_marker": { method: "post"; path: "/v1/codex/operations/{id}/reconcile"; operationId: "reconcile_operation_openapi_marker"; parameters: { query: Record<string, never>; path: { "id": number } }; requestBody: components['schemas']['ReconcileOperationBody']; responses: { "200": components['schemas']['ReconcileOperationResponse']; "400": components['schemas']['ErrorBody']; "401": components['schemas']['ErrorBody']; "403": components['schemas']['ErrorBody'] }; security: "bearerAuth" | "oauth2" };
    "read_action_openapi_marker": { method: "post"; path: "/v1/codex/read"; operationId: "read_action_openapi_marker"; parameters: { query: Record<string, never>; path: Record<string, never> }; requestBody: components['schemas']['CodexReadBody']; responses: { "200": components['schemas']['CodexResourceResponse']; "400": components['schemas']['ErrorBody']; "401": components['schemas']['ErrorBody']; "403": components['schemas']['ErrorBody'] }; security: "bearerAuth" | "oauth2" };
    "respond_to_server_request_openapi_marker": { method: "post"; path: "/v1/codex/server-requests/{id}/respond"; operationId: "respond_to_server_request_openapi_marker"; parameters: { query: Record<string, never>; path: { "id": number } }; requestBody: components['schemas']['ServerRequestResponseBody']; responses: { "200": components['schemas']['ServerRequestRespondedResponse']; "401": components['schemas']['ErrorBody']; "403": components['schemas']['ErrorBody']; "502": components['schemas']['ErrorBody'] }; security: "bearerAuth" | "oauth2" };
    "resource_openapi_marker": { method: "get"; path: "/v1/codex/{resource}"; operationId: "resource_openapi_marker"; parameters: { query: Record<string, never>; path: { "resource": string } }; requestBody: never; responses: { "200": components['schemas']['CodexResourceResponse']; "401": components['schemas']['ErrorBody']; "403": components['schemas']['ErrorBody']; "404": components['schemas']['ErrorBody']; "502": components['schemas']['ErrorBody'] }; security: "bearerAuth" | "oauth2" };
    "collections_openapi_marker": { method: "get"; path: "/v1/collections"; operationId: "collections_openapi_marker"; parameters: { query: Record<string, never>; path: Record<string, never> }; requestBody: never; responses: { "200": components['schemas']['PanelCollectionsResponse']; "401": components['schemas']['ErrorBody']; "403": components['schemas']['ErrorBody']; "502": components['schemas']['ErrorBody'] }; security: "bearerAuth" | "oauth2" };
    "crawlSources": { method: "post"; path: "/v1/crawl"; operationId: "crawlSources"; parameters: { query: Record<string, never>; path: Record<string, never> }; requestBody: components['schemas']['CrawlRequest']; responses: { "200": components['schemas']['BatchResult_SourceResult']; "202": components['schemas']['BatchResult_SourceResult']; "400": components['schemas']['ErrorBody']; "401": components['schemas']['ErrorBody']; "403": components['schemas']['ErrorBody']; "409": components['schemas']['ErrorBody']; "413": components['schemas']['ErrorBody']; "429": components['schemas']['ErrorBody'] }; security: "bearerAuth" | "oauth2" };
    "diff": { method: "post"; path: "/v1/diff"; operationId: "diff"; parameters: { query: Record<string, never>; path: Record<string, never> }; requestBody: components['schemas']['RestDiffRequest']; responses: { "200": components['schemas']['DiffResult']; "400": components['schemas']['ErrorBody']; "401": components['schemas']['ErrorBody']; "403": components['schemas']['ErrorBody']; "502": components['schemas']['ErrorBody'] }; security: "bearerAuth" | "oauth2" };
    "doctor": { method: "get"; path: "/v1/doctor"; operationId: "doctor"; parameters: { query: Record<string, never>; path: Record<string, never> }; requestBody: never; responses: { "200": unknown; "401": components['schemas']['ErrorBody']; "403": components['schemas']['ErrorBody']; "502": components['schemas']['ErrorBody'] }; security: "bearerAuth" | "oauth2" };
    "domains": { method: "get"; path: "/v1/domains"; operationId: "domains"; parameters: { query: { "limit"?: number | null; "offset"?: number | null; "domain"?: string | null; "cursor"?: string | null }; path: Record<string, never> }; requestBody: never; responses: { "200": unknown; "401": components['schemas']['ErrorBody']; "403": components['schemas']['ErrorBody']; "502": components['schemas']['ErrorBody'] }; security: "bearerAuth" | "oauth2" };
    "embedSources": { method: "post"; path: "/v1/embed"; operationId: "embedSources"; parameters: { query: Record<string, never>; path: Record<string, never> }; requestBody: components['schemas']['EmbedRequest']; responses: { "200": components['schemas']['BatchResult_SourceResult']; "202": components['schemas']['BatchResult_SourceResult']; "400": components['schemas']['ErrorBody']; "401": components['schemas']['ErrorBody']; "403": components['schemas']['ErrorBody']; "409": components['schemas']['ErrorBody']; "413": components['schemas']['ErrorBody']; "429": components['schemas']['ErrorBody'] }; security: "bearerAuth" | "oauth2" };
    "endpoints": { method: "post"; path: "/v1/endpoints"; operationId: "endpoints"; parameters: { query: Record<string, never>; path: Record<string, never> }; requestBody: components['schemas']['EndpointsRequest']; responses: { "200": components['schemas']['EndpointReport']; "400": components['schemas']['ErrorBody']; "401": components['schemas']['ErrorBody']; "403": components['schemas']['ErrorBody']; "502": components['schemas']['ErrorBody'] }; security: "bearerAuth" | "oauth2" };
    "evaluate": { method: "post"; path: "/v1/evaluate"; operationId: "evaluate"; parameters: { query: Record<string, never>; path: Record<string, never> }; requestBody: components['schemas']['RestEvaluateRequest']; responses: { "200": unknown; "400": components['schemas']['ErrorBody']; "401": components['schemas']['ErrorBody']; "403": components['schemas']['ErrorBody']; "502": components['schemas']['ErrorBody'] }; security: "bearerAuth" | "oauth2" };
    "start_extract": { method: "post"; path: "/v1/extract"; operationId: "start_extract"; parameters: { query: Record<string, never>; path: Record<string, never> }; requestBody: components['schemas']['RestExtractRequest']; responses: { "202": components['schemas']['AcceptedJob']; "400": components['schemas']['ErrorBody']; "401": components['schemas']['ErrorBody']; "403": components['schemas']['ErrorBody']; "502": components['schemas']['ErrorBody'] }; security: "bearerAuth" | "oauth2" };
    "get_edge": { method: "get"; path: "/v1/graph/edges/{edge_id}"; operationId: "get_edge"; parameters: { query: Record<string, never>; path: { "edge_id": string } }; requestBody: never; responses: { "200": unknown; "401": components['schemas']['ErrorBody']; "403": components['schemas']['ErrorBody']; "404": components['schemas']['ErrorBody']; "502": components['schemas']['ErrorBody'] }; security: "bearerAuth" | "oauth2" };
    "kinds": { method: "get"; path: "/v1/graph/kinds"; operationId: "kinds"; parameters: { query: Record<string, never>; path: Record<string, never> }; requestBody: never; responses: { "200": components['schemas']['GraphKindDocument']; "401": components['schemas']['ErrorBody']; "403": components['schemas']['ErrorBody'] }; security: "bearerAuth" | "oauth2" };
    "get_node": { method: "get"; path: "/v1/graph/nodes/{node_id}"; operationId: "get_node"; parameters: { query: { "include_edges"?: boolean }; path: { "node_id": string } }; requestBody: never; responses: { "200": unknown; "401": components['schemas']['ErrorBody']; "403": components['schemas']['ErrorBody']; "404": components['schemas']['ErrorBody']; "502": components['schemas']['ErrorBody'] }; security: "bearerAuth" | "oauth2" };
    "get_node_edges": { method: "get"; path: "/v1/graph/nodes/{node_id}/edges"; operationId: "get_node_edges"; parameters: { query: Record<string, never>; path: { "node_id": string } }; requestBody: never; responses: { "200": unknown; "401": components['schemas']['ErrorBody']; "403": components['schemas']['ErrorBody']; "404": components['schemas']['ErrorBody']; "502": components['schemas']['ErrorBody'] }; security: "bearerAuth" | "oauth2" };
    "graph_query": { method: "post"; path: "/v1/graph/query"; operationId: "graph_query"; parameters: { query: Record<string, never>; path: Record<string, never> }; requestBody: components['schemas']['GraphQueryRequest']; responses: { "200": unknown; "401": components['schemas']['ErrorBody']; "403": components['schemas']['ErrorBody']; "502": components['schemas']['ErrorBody'] }; security: "bearerAuth" | "oauth2" };
    "resolve": { method: "post"; path: "/v1/graph/resolve"; operationId: "resolve"; parameters: { query: Record<string, never>; path: Record<string, never> }; requestBody: components['schemas']['GraphResolveRequest']; responses: { "200": unknown; "401": components['schemas']['ErrorBody']; "403": components['schemas']['ErrorBody']; "502": components['schemas']['ErrorBody'] }; security: "bearerAuth" | "oauth2" };
    "get_source_subgraph": { method: "get"; path: "/v1/graph/sources/{source_id}"; operationId: "get_source_subgraph"; parameters: { query: { "depth"?: number | null; "edge_kind"?: string | null; "limit"?: number | null }; path: { "source_id": string } }; requestBody: never; responses: { "200": unknown; "401": components['schemas']['ErrorBody']; "403": components['schemas']['ErrorBody']; "502": components['schemas']['ErrorBody'] }; security: "bearerAuth" | "oauth2" };
    "ingestSources": { method: "post"; path: "/v1/ingest"; operationId: "ingestSources"; parameters: { query: Record<string, never>; path: Record<string, never> }; requestBody: components['schemas']['IngestRequest']; responses: { "200": components['schemas']['BatchResult_SourceResult']; "202": components['schemas']['BatchResult_SourceResult']; "400": components['schemas']['ErrorBody']; "401": components['schemas']['ErrorBody']; "403": components['schemas']['ErrorBody']; "409": components['schemas']['ErrorBody']; "413": components['schemas']['ErrorBody']; "429": components['schemas']['ErrorBody'] }; security: "bearerAuth" | "oauth2" };
    "list_unified_jobs": { method: "get"; path: "/v1/jobs"; operationId: "list_unified_jobs"; parameters: { query: { "status"?: components['schemas']['LifecycleStatus']; "kind"?: components['schemas']['JobKind']; "limit"?: number; "cursor"?: string }; path: Record<string, never> }; requestBody: never; responses: { "200": components['schemas']['Page_JobSummary']; "401": components['schemas']['ErrorBody']; "403": components['schemas']['ErrorBody'] }; security: "bearerAuth" | "oauth2" };
    "clear_unified_jobs": { method: "delete"; path: "/v1/jobs"; operationId: "clear_unified_jobs"; parameters: { query: Record<string, never>; path: Record<string, never> }; requestBody: components['schemas']['JobClearRequest']; responses: { "200": components['schemas']['JobClearResult']; "401": components['schemas']['ErrorBody']; "403": components['schemas']['ErrorBody'] }; security: "bearerAuth" | "oauth2" };
    "cleanup_unified_jobs": { method: "post"; path: "/v1/jobs/cleanup"; operationId: "cleanup_unified_jobs"; parameters: { query: Record<string, never>; path: Record<string, never> }; requestBody: components['schemas']['JobCleanupRequest']; responses: { "200": components['schemas']['JobCleanupResult']; "401": components['schemas']['ErrorBody']; "403": components['schemas']['ErrorBody'] }; security: "bearerAuth" | "oauth2" };
    "recover_unified_jobs": { method: "post"; path: "/v1/jobs/recover"; operationId: "recover_unified_jobs"; parameters: { query: Record<string, never>; path: Record<string, never> }; requestBody: components['schemas']['JobRecoveryRequest']; responses: { "200": components['schemas']['JobRecoveryResult']; "401": components['schemas']['ErrorBody']; "403": components['schemas']['ErrorBody'] }; security: "bearerAuth" | "oauth2" };
    "unified_job_status": { method: "get"; path: "/v1/jobs/{id}"; operationId: "unified_job_status"; parameters: { query: Record<string, never>; path: { "id": string } }; requestBody: never; responses: { "200": components['schemas']['JobSummary']; "401": components['schemas']['ErrorBody']; "403": components['schemas']['ErrorBody']; "404": components['schemas']['ErrorBody'] }; security: "bearerAuth" | "oauth2" };
    "unified_job_artifacts": { method: "get"; path: "/v1/jobs/{id}/artifacts"; operationId: "unified_job_artifacts"; parameters: { query: Record<string, never>; path: { "id": string } }; requestBody: never; responses: { "200": components['schemas']['JobArtifactListResult']; "401": components['schemas']['ErrorBody']; "403": components['schemas']['ErrorBody'] }; security: "bearerAuth" | "oauth2" };
    "cancel_unified_job": { method: "post"; path: "/v1/jobs/{id}/cancel"; operationId: "cancel_unified_job"; parameters: { query: Record<string, never>; path: { "id": string } }; requestBody: components['schemas']['JobCancelRequest']; responses: { "200": components['schemas']['JobCancelResult']; "401": components['schemas']['ErrorBody']; "403": components['schemas']['ErrorBody'] }; security: "bearerAuth" | "oauth2" };
    "unified_job_events": { method: "get"; path: "/v1/jobs/{id}/events"; operationId: "unified_job_events"; parameters: { query: { "after_sequence"?: number; "since_sequence"?: number; "limit"?: number; "severity"?: components['schemas']['Severity']; "visibility"?: components['schemas']['Visibility']; "cursor"?: string }; path: { "id": string } }; requestBody: never; responses: { "200": components['schemas']['JobEventPage']; "401": components['schemas']['ErrorBody']; "403": components['schemas']['ErrorBody'] }; security: "bearerAuth" | "oauth2" };
    "retry_unified_job": { method: "post"; path: "/v1/jobs/{id}/retry"; operationId: "retry_unified_job"; parameters: { query: Record<string, never>; path: { "id": string } }; requestBody: components['schemas']['JobRetryRequest']; responses: { "200": components['schemas']['JobRetryResult']; "401": components['schemas']['ErrorBody']; "403": components['schemas']['ErrorBody'] }; security: "bearerAuth" | "oauth2" };
    "unified_job_stream": { method: "get"; path: "/v1/jobs/{id}/stream"; operationId: "unified_job_stream"; parameters: { query: Record<string, never>; path: { "id": string } }; requestBody: never; responses: { "200": components['schemas']['StreamEvent']; "401": components['schemas']['ErrorBody']; "403": components['schemas']['ErrorBody'] }; security: "bearerAuth" | "oauth2" };
    "map": { method: "post"; path: "/v1/map"; operationId: "map"; parameters: { query: Record<string, never>; path: Record<string, never> }; requestBody: components['schemas']['RestMapRequest']; responses: { "200": unknown; "400": components['schemas']['ErrorBody']; "401": components['schemas']['ErrorBody']; "403": components['schemas']['ErrorBody']; "502": components['schemas']['ErrorBody'] }; security: "bearerAuth" | "oauth2" };
    "list_memories": { method: "get"; path: "/v1/memories"; operationId: "list_memories"; parameters: { query: Record<string, never>; path: Record<string, never> }; requestBody: never; responses: { "200": components['schemas']['MemoryItemsResponse']; "401": components['schemas']['ErrorBody']; "403": components['schemas']['ErrorBody']; "502": components['schemas']['ErrorBody'] }; security: "bearerAuth" | "oauth2" };
    "remember_memory": { method: "post"; path: "/v1/memories"; operationId: "remember_memory"; parameters: { query: Record<string, never>; path: Record<string, never> }; requestBody: components['schemas']['RestMemoryRequest']; responses: { "200": components['schemas']['MemoryItemResponse']; "401": components['schemas']['ErrorBody']; "403": components['schemas']['ErrorBody'] }; security: "bearerAuth" | "oauth2" };
    "compact_memories": { method: "post"; path: "/v1/memories/compact"; operationId: "compact_memories"; parameters: { query: Record<string, never>; path: Record<string, never> }; requestBody: components['schemas']['RestMemoryRequest']; responses: { "200": components['schemas']['MemoryItemResponse']; "400": components['schemas']['ErrorBody']; "401": components['schemas']['ErrorBody']; "403": components['schemas']['ErrorBody']; "502": components['schemas']['ErrorBody'] }; security: "bearerAuth" | "oauth2" };
    "memory_context": { method: "post"; path: "/v1/memories/context"; operationId: "memory_context"; parameters: { query: Record<string, never>; path: Record<string, never> }; requestBody: components['schemas']['RestMemoryRequest']; responses: { "200": components['schemas']['MemoryContextResponse']; "400": components['schemas']['ErrorBody']; "401": components['schemas']['ErrorBody']; "403": components['schemas']['ErrorBody']; "502": components['schemas']['ErrorBody'] }; security: "bearerAuth" | "oauth2" };
    "export_memories": { method: "post"; path: "/v1/memories/export"; operationId: "export_memories"; parameters: { query: Record<string, never>; path: Record<string, never> }; requestBody: components['schemas']['MemoryExportRequest']; responses: { "200": components['schemas']['MemoryExportResult']; "400": components['schemas']['ErrorBody']; "401": components['schemas']['ErrorBody']; "403": components['schemas']['ErrorBody']; "413": components['schemas']['ErrorBody']; "502": components['schemas']['ErrorBody'] }; security: "bearerAuth" | "oauth2" };
    "import_memories": { method: "post"; path: "/v1/memories/import"; operationId: "import_memories"; parameters: { query: Record<string, never>; path: Record<string, never> }; requestBody: components['schemas']['MemoryImportRequest']; responses: { "200": components['schemas']['MemoryImportResult']; "400": components['schemas']['ErrorBody']; "401": components['schemas']['ErrorBody']; "403": components['schemas']['ErrorBody']; "413": components['schemas']['ErrorBody']; "502": components['schemas']['ErrorBody'] }; security: "bearerAuth" | "oauth2" };
    "review_memories": { method: "post"; path: "/v1/memories/review"; operationId: "review_memories"; parameters: { query: Record<string, never>; path: Record<string, never> }; requestBody: components['schemas']['RestMemoryRequest']; responses: { "200": components['schemas']['MemoryItemsResponse']; "400": components['schemas']['ErrorBody']; "401": components['schemas']['ErrorBody']; "403": components['schemas']['ErrorBody']; "502": components['schemas']['ErrorBody'] }; security: "bearerAuth" | "oauth2" };
    "search_memories": { method: "post"; path: "/v1/memories/search"; operationId: "search_memories"; parameters: { query: Record<string, never>; path: Record<string, never> }; requestBody: components['schemas']['RestMemoryRequest']; responses: { "200": components['schemas']['MemoryItemsResponse']; "401": components['schemas']['ErrorBody']; "403": components['schemas']['ErrorBody'] }; security: "bearerAuth" | "oauth2" };
    "show_memory": { method: "get"; path: "/v1/memories/{memory_id}"; operationId: "show_memory"; parameters: { query: Record<string, never>; path: { "memory_id": string } }; requestBody: never; responses: { "200": components['schemas']['MemoryItemResponse']; "400": components['schemas']['ErrorBody']; "401": components['schemas']['ErrorBody']; "403": components['schemas']['ErrorBody']; "502": components['schemas']['ErrorBody'] }; security: "bearerAuth" | "oauth2" };
    "forget_memory": { method: "delete"; path: "/v1/memories/{memory_id}"; operationId: "forget_memory"; parameters: { query: Record<string, never>; path: { "memory_id": string } }; requestBody: never; responses: { "200": components['schemas']['MemoryItemResponse']; "400": components['schemas']['ErrorBody']; "401": components['schemas']['ErrorBody']; "403": components['schemas']['ErrorBody']; "502": components['schemas']['ErrorBody'] }; security: "bearerAuth" | "oauth2" };
    "archive_memory": { method: "post"; path: "/v1/memories/{memory_id}/archive"; operationId: "archive_memory"; parameters: { query: Record<string, never>; path: { "memory_id": string } }; requestBody: components['schemas']['RestMemoryRequest']; responses: { "200": components['schemas']['MemoryItemResponse']; "400": components['schemas']['ErrorBody']; "401": components['schemas']['ErrorBody']; "403": components['schemas']['ErrorBody']; "502": components['schemas']['ErrorBody'] }; security: "bearerAuth" | "oauth2" };
    "compact_one_memory": { method: "post"; path: "/v1/memories/{memory_id}/compact"; operationId: "compact_one_memory"; parameters: { query: Record<string, never>; path: { "memory_id": string } }; requestBody: components['schemas']['RestMemoryRequest']; responses: { "200": components['schemas']['MemoryItemResponse']; "400": components['schemas']['ErrorBody']; "401": components['schemas']['ErrorBody']; "403": components['schemas']['ErrorBody']; "502": components['schemas']['ErrorBody'] }; security: "bearerAuth" | "oauth2" };
    "contradict_memory": { method: "post"; path: "/v1/memories/{memory_id}/contradict"; operationId: "contradict_memory"; parameters: { query: Record<string, never>; path: { "memory_id": string } }; requestBody: components['schemas']['RestMemoryRequest']; responses: { "200": components['schemas']['MemoryEdgeResponse']; "400": components['schemas']['ErrorBody']; "401": components['schemas']['ErrorBody']; "403": components['schemas']['ErrorBody']; "502": components['schemas']['ErrorBody'] }; security: "bearerAuth" | "oauth2" };
    "link_memory": { method: "post"; path: "/v1/memories/{memory_id}/link"; operationId: "link_memory"; parameters: { query: Record<string, never>; path: { "memory_id": string } }; requestBody: components['schemas']['RestMemoryRequest']; responses: { "200": components['schemas']['MemoryEdgeResponse']; "400": components['schemas']['ErrorBody']; "401": components['schemas']['ErrorBody']; "403": components['schemas']['ErrorBody']; "502": components['schemas']['ErrorBody'] }; security: "bearerAuth" | "oauth2" };
    "pin_memory": { method: "post"; path: "/v1/memories/{memory_id}/pin"; operationId: "pin_memory"; parameters: { query: Record<string, never>; path: { "memory_id": string } }; requestBody: components['schemas']['RestMemoryRequest']; responses: { "200": components['schemas']['MemoryItemResponse']; "400": components['schemas']['ErrorBody']; "401": components['schemas']['ErrorBody']; "403": components['schemas']['ErrorBody']; "502": components['schemas']['ErrorBody'] }; security: "bearerAuth" | "oauth2" };
    "reinforce_memory": { method: "post"; path: "/v1/memories/{memory_id}/reinforce"; operationId: "reinforce_memory"; parameters: { query: Record<string, never>; path: { "memory_id": string } }; requestBody: components['schemas']['RestMemoryRequest']; responses: { "200": components['schemas']['MemoryItemResponse']; "400": components['schemas']['ErrorBody']; "401": components['schemas']['ErrorBody']; "403": components['schemas']['ErrorBody']; "502": components['schemas']['ErrorBody'] }; security: "bearerAuth" | "oauth2" };
    "supersede_memory": { method: "post"; path: "/v1/memories/{memory_id}/supersede"; operationId: "supersede_memory"; parameters: { query: Record<string, never>; path: { "memory_id": string } }; requestBody: components['schemas']['RestMemoryRequest']; responses: { "200": components['schemas']['MemorySupersedeResponse']; "400": components['schemas']['ErrorBody']; "401": components['schemas']['ErrorBody']; "403": components['schemas']['ErrorBody']; "502": components['schemas']['ErrorBody'] }; security: "bearerAuth" | "oauth2" };
    "list_mobile_sessions": { method: "get"; path: "/v1/mobile/sessions"; operationId: "list_mobile_sessions"; parameters: { query: Record<string, never>; path: Record<string, never> }; requestBody: never; responses: { "200": components['schemas']['MobileSessionListResponse']; "401": components['schemas']['ErrorBody']; "403": components['schemas']['ErrorBody']; "500": components['schemas']['ErrorBody'] }; security: "bearerAuth" | "oauth2" };
    "get_mobile_session": { method: "get"; path: "/v1/mobile/sessions/{id}"; operationId: "get_mobile_session"; parameters: { query: Record<string, never>; path: { "id": string } }; requestBody: never; responses: { "200": components['schemas']['MobileSessionDetailResponse']; "401": components['schemas']['ErrorBody']; "403": components['schemas']['ErrorBody']; "404": components['schemas']['ErrorBody'] }; security: "bearerAuth" | "oauth2" };
    "upsert_mobile_session": { method: "put"; path: "/v1/mobile/sessions/{id}"; operationId: "upsert_mobile_session"; parameters: { query: Record<string, never>; path: { "id": string } }; requestBody: components['schemas']['UpsertMobileSessionRequest']; responses: { "200": components['schemas']['UpsertMobileSessionResponse']; "400": components['schemas']['ErrorBody']; "401": components['schemas']['ErrorBody']; "403": components['schemas']['ErrorBody']; "409": components['schemas']['ErrorBody'] }; security: "bearerAuth" | "oauth2" };
    "delete_mobile_session": { method: "delete"; path: "/v1/mobile/sessions/{id}"; operationId: "delete_mobile_session"; parameters: { query: Record<string, never>; path: { "id": string } }; requestBody: never; responses: { "200": components['schemas']['DeleteMobileSessionResponse']; "401": components['schemas']['ErrorBody']; "403": components['schemas']['ErrorBody']; "500": components['schemas']['ErrorBody'] }; security: "bearerAuth" | "oauth2" };
    "list_providers": { method: "get"; path: "/v1/providers"; operationId: "list_providers"; parameters: { query: Record<string, never>; path: Record<string, never> }; requestBody: never; responses: { "200": components['schemas']['ProviderListResponse']; "401": components['schemas']['ErrorBody']; "403": components['schemas']['ErrorBody']; "502": components['schemas']['ErrorBody'] }; security: "bearerAuth" | "oauth2" };
    "get_provider": { method: "get"; path: "/v1/providers/{provider}"; operationId: "get_provider"; parameters: { query: Record<string, never>; path: { "provider": string } }; requestBody: never; responses: { "200": components['schemas']['ProviderSummary']; "401": components['schemas']['ErrorBody']; "403": components['schemas']['ErrorBody']; "404": components['schemas']['ErrorBody']; "502": components['schemas']['ErrorBody'] }; security: "bearerAuth" | "oauth2" };
    "prune_exec": { method: "post"; path: "/v1/prune/exec"; operationId: "prune_exec"; parameters: { query: Record<string, never>; path: Record<string, never> }; requestBody: components['schemas']['PruneExecRequest']; responses: { "200": components['schemas']['PruneResult']; "400": components['schemas']['ErrorBody']; "401": components['schemas']['ErrorBody']; "403": components['schemas']['ErrorBody']; "502": components['schemas']['ErrorBody'] }; security: "bearerAuth" | "oauth2" };
    "prune_plan": { method: "post"; path: "/v1/prune/plan"; operationId: "prune_plan"; parameters: { query: Record<string, never>; path: Record<string, never> }; requestBody: components['schemas']['PrunePlanRequest']; responses: { "200": components['schemas']['PrunePlan']; "400": components['schemas']['ErrorBody']; "401": components['schemas']['ErrorBody']; "403": components['schemas']['ErrorBody']; "502": components['schemas']['ErrorBody'] }; security: "bearerAuth" | "oauth2" };
    "prune_get_plan": { method: "get"; path: "/v1/prune/plans/{plan_id}"; operationId: "prune_get_plan"; parameters: { query: Record<string, never>; path: { "plan_id": string } }; requestBody: never; responses: { "200": components['schemas']['StoredPrunePlan']; "401": components['schemas']['ErrorBody']; "403": components['schemas']['ErrorBody']; "404": components['schemas']['ErrorBody'] }; security: "bearerAuth" | "oauth2" };
    "query": { method: "post"; path: "/v1/query"; operationId: "query"; parameters: { query: Record<string, never>; path: Record<string, never> }; requestBody: components['schemas']['RestQueryRequest']; responses: { "200": components['schemas']['SuccessEnvelope_QueryResult']; "400": components['schemas']['ErrorBody']; "401": components['schemas']['ErrorBody']; "403": components['schemas']['ErrorBody']; "502": components['schemas']['ErrorBody'] }; security: "bearerAuth" | "oauth2" };
    "research": { method: "post"; path: "/v1/research"; operationId: "research"; parameters: { query: Record<string, never>; path: Record<string, never> }; requestBody: components['schemas']['RestResearchRequest']; responses: { "200": unknown; "400": components['schemas']['ErrorBody']; "401": components['schemas']['ErrorBody']; "403": components['schemas']['ErrorBody']; "504": components['schemas']['ErrorBody'] }; security: "bearerAuth" | "oauth2" };
    "research_stream": { method: "post"; path: "/v1/research/stream"; operationId: "research_stream"; parameters: { query: Record<string, never>; path: Record<string, never> }; requestBody: components['schemas']['RestResearchRequest']; responses: { "200": string; "400": components['schemas']['ErrorBody']; "401": components['schemas']['ErrorBody']; "403": components['schemas']['ErrorBody'] }; security: "bearerAuth" | "oauth2" };
    "execute_reset": { method: "post"; path: "/v1/reset/exec"; operationId: "execute_reset"; parameters: { query: Record<string, never>; path: Record<string, never> }; requestBody: components['schemas']['ResetExecRequest']; responses: { "200": components['schemas']['ResetResult']; "400": components['schemas']['ErrorBody']; "401": components['schemas']['ErrorBody']; "403": components['schemas']['ErrorBody']; "409": components['schemas']['ErrorBody'] }; security: "bearerAuth" | "oauth2" };
    "plan_reset": { method: "post"; path: "/v1/reset/plan"; operationId: "plan_reset"; parameters: { query: Record<string, never>; path: Record<string, never> }; requestBody: components['schemas']['ResetPlanRequest']; responses: { "200": components['schemas']['ResetPlan']; "400": components['schemas']['ErrorBody']; "401": components['schemas']['ErrorBody']; "403": components['schemas']['ErrorBody'] }; security: "bearerAuth" | "oauth2" };
    "reset_get_plan": { method: "get"; path: "/v1/reset/plans/{plan_id}"; operationId: "reset_get_plan"; parameters: { query: Record<string, never>; path: { "plan_id": string } }; requestBody: never; responses: { "200": components['schemas']['ResetResult']; "401": components['schemas']['ErrorBody']; "403": components['schemas']['ErrorBody']; "404": components['schemas']['ErrorBody'] }; security: "bearerAuth" | "oauth2" };
    "resolve_source": { method: "post"; path: "/v1/resolve"; operationId: "resolve_source"; parameters: { query: Record<string, never>; path: Record<string, never> }; requestBody: components['schemas']['SourceRequest']; responses: { "200": components['schemas']['RoutePlan']; "400": components['schemas']['ErrorBody']; "401": components['schemas']['ErrorBody']; "403": components['schemas']['ErrorBody']; "422": components['schemas']['ErrorBody'] }; security: "bearerAuth" | "oauth2" };
    "retrieve": { method: "post"; path: "/v1/retrieve"; operationId: "retrieve"; parameters: { query: Record<string, never>; path: Record<string, never> }; requestBody: components['schemas']['RestRetrieveRequest']; responses: { "200": components['schemas']['SuccessEnvelope_RetrieveResult']; "400": components['schemas']['ErrorBody']; "401": components['schemas']['ErrorBody']; "403": components['schemas']['ErrorBody']; "502": components['schemas']['ErrorBody'] }; security: "bearerAuth" | "oauth2" };
    "scrapeSources": { method: "post"; path: "/v1/scrape"; operationId: "scrapeSources"; parameters: { query: Record<string, never>; path: Record<string, never> }; requestBody: components['schemas']['ScrapeRequest']; responses: { "200": components['schemas']['BatchResult_SourceResult']; "202": components['schemas']['BatchResult_SourceResult']; "400": components['schemas']['ErrorBody']; "401": components['schemas']['ErrorBody']; "403": components['schemas']['ErrorBody']; "409": components['schemas']['ErrorBody']; "413": components['schemas']['ErrorBody']; "429": components['schemas']['ErrorBody'] }; security: "bearerAuth" | "oauth2" };
    "screenshot": { method: "post"; path: "/v1/screenshot"; operationId: "screenshot"; parameters: { query: Record<string, never>; path: Record<string, never> }; requestBody: components['schemas']['RestScreenshotRequest']; responses: { "200": components['schemas']['ScreenshotResult']; "400": components['schemas']['ErrorBody']; "401": components['schemas']['ErrorBody']; "403": components['schemas']['ErrorBody']; "502": components['schemas']['ErrorBody'] }; security: "bearerAuth" | "oauth2" };
    "search": { method: "post"; path: "/v1/search"; operationId: "search"; parameters: { query: Record<string, never>; path: Record<string, never> }; requestBody: components['schemas']['RestSearchRequest']; responses: { "200": unknown; "400": components['schemas']['ErrorBody']; "401": components['schemas']['ErrorBody']; "403": components['schemas']['ErrorBody']; "502": components['schemas']['ErrorBody'] }; security: "bearerAuth" | "oauth2" };
    "sources": { method: "get"; path: "/v1/sources"; operationId: "sources"; parameters: { query: { "limit"?: number | null; "offset"?: number | null; "domain"?: string | null; "cursor"?: string | null }; path: Record<string, never> }; requestBody: never; responses: { "200": components['schemas']['SourcesResponse']; "401": components['schemas']['ErrorBody']; "403": components['schemas']['ErrorBody']; "502": components['schemas']['ErrorBody'] }; security: "bearerAuth" | "oauth2" };
    "index_source": { method: "post"; path: "/v1/sources"; operationId: "index_source"; parameters: { query: Record<string, never>; path: Record<string, never> }; requestBody: components['schemas']['SourceRequest']; responses: { "200": components['schemas']['SourceResult']; "202": components['schemas']['SourceResult']; "400": components['schemas']['ErrorBody']; "401": components['schemas']['ErrorBody']; "403": components['schemas']['ErrorBody']; "502": components['schemas']['ErrorBody'] }; security: "bearerAuth" | "oauth2" };
    "get_source": { method: "get"; path: "/v1/sources/{source_id}"; operationId: "get_source"; parameters: { query: Record<string, never>; path: { "source_id": string } }; requestBody: never; responses: { "200": components['schemas']['SourceSummary']; "401": components['schemas']['ErrorBody']; "403": components['schemas']['ErrorBody']; "404": components['schemas']['ErrorBody']; "503": components['schemas']['ErrorBody'] }; security: "bearerAuth" | "oauth2" };
    "stats": { method: "get"; path: "/v1/stats"; operationId: "stats"; parameters: { query: Record<string, never>; path: Record<string, never> }; requestBody: never; responses: { "200": unknown; "401": components['schemas']['ErrorBody']; "403": components['schemas']['ErrorBody']; "502": components['schemas']['ErrorBody'] }; security: "bearerAuth" | "oauth2" };
    "status": { method: "get"; path: "/v1/status"; operationId: "status"; parameters: { query: Record<string, never>; path: Record<string, never> }; requestBody: never; responses: { "200": unknown; "401": components['schemas']['ErrorBody']; "403": components['schemas']['ErrorBody']; "502": components['schemas']['ErrorBody'] }; security: "bearerAuth" | "oauth2" };
    "suggest": { method: "post"; path: "/v1/suggest"; operationId: "suggest"; parameters: { query: Record<string, never>; path: Record<string, never> }; requestBody: components['schemas']['RestSuggestRequest']; responses: { "200": unknown; "401": components['schemas']['ErrorBody']; "403": components['schemas']['ErrorBody']; "429": components['schemas']['ErrorBody']; "502": components['schemas']['ErrorBody'] }; security: "bearerAuth" | "oauth2" };
    "summarize": { method: "post"; path: "/v1/summarize"; operationId: "summarize"; parameters: { query: Record<string, never>; path: Record<string, never> }; requestBody: components['schemas']['RestSummarizeRequest']; responses: { "200": unknown; "400": components['schemas']['ErrorBody']; "401": components['schemas']['ErrorBody']; "403": components['schemas']['ErrorBody']; "502": components['schemas']['ErrorBody'] }; security: "bearerAuth" | "oauth2" };
    "summarize_stream": { method: "post"; path: "/v1/summarize/stream"; operationId: "summarize_stream"; parameters: { query: Record<string, never>; path: Record<string, never> }; requestBody: components['schemas']['RestSummarizeRequest']; responses: { "200": string; "400": components['schemas']['ErrorBody']; "401": components['schemas']['ErrorBody']; "403": components['schemas']['ErrorBody'] }; security: "bearerAuth" | "oauth2" };
    "status_openapi_marker": { method: "get"; path: "/v1/synthesis/account"; operationId: "status_openapi_marker"; parameters: { query: Record<string, never>; path: Record<string, never> }; requestBody: never; responses: { "200": components['schemas']['AccountStatus']; "401": components['schemas']['ErrorBody']; "403": components['schemas']['ErrorBody']; "409": components['schemas']['ErrorEnvelope']; "503": components['schemas']['ErrorEnvelope'] }; security: "bearerAuth" | "oauth2" };
    "start_openapi_marker": { method: "post"; path: "/v1/synthesis/account/login"; operationId: "start_openapi_marker"; parameters: { query: Record<string, never>; path: Record<string, never> }; requestBody: components['schemas']['LoginBody']; responses: { "200": components['schemas']['AccountStatus']; "400": components['schemas']['ErrorEnvelope']; "401": components['schemas']['ErrorBody']; "403": components['schemas']['ErrorBody']; "409": components['schemas']['ErrorEnvelope']; "415": components['schemas']['ErrorEnvelope']; "422": components['schemas']['ErrorEnvelope']; "503": components['schemas']['ErrorEnvelope'] }; security: "bearerAuth" | "oauth2" };
    "cancel_openapi_marker": { method: "post"; path: "/v1/synthesis/account/login/cancel"; operationId: "cancel_openapi_marker"; parameters: { query: Record<string, never>; path: Record<string, never> }; requestBody: components['schemas']['CancelBody']; responses: { "200": components['schemas']['AccountStatus']; "400": components['schemas']['ErrorEnvelope']; "401": components['schemas']['ErrorBody']; "403": components['schemas']['ErrorBody']; "404": components['schemas']['ErrorEnvelope']; "415": components['schemas']['ErrorEnvelope']; "422": components['schemas']['ErrorEnvelope']; "503": components['schemas']['ErrorEnvelope'] }; security: "bearerAuth" | "oauth2" };
    "list_uploads": { method: "get"; path: "/v1/uploads"; operationId: "list_uploads"; parameters: { query: { "status"?: components['schemas']['UploadStatusKind']; "limit"?: number; "cursor"?: string }; path: Record<string, never> }; requestBody: never; responses: { "200": components['schemas']['Page_UploadStatus']; "401": components['schemas']['ErrorBody']; "403": components['schemas']['ErrorBody'] }; security: "bearerAuth" | "oauth2" };
    "create_upload": { method: "post"; path: "/v1/uploads"; operationId: "create_upload"; parameters: { query: Record<string, never>; path: Record<string, never> }; requestBody: components['schemas']['UploadCreateRequest']; responses: { "200": components['schemas']['UploadCreateResult']; "400": components['schemas']['ErrorBody']; "401": components['schemas']['ErrorBody']; "403": components['schemas']['ErrorBody'] }; security: "bearerAuth" | "oauth2" };
    "get_upload": { method: "get"; path: "/v1/uploads/{upload_id}"; operationId: "get_upload"; parameters: { query: Record<string, never>; path: { "upload_id": string } }; requestBody: never; responses: { "200": components['schemas']['UploadStatus']; "401": components['schemas']['ErrorBody']; "403": components['schemas']['ErrorBody']; "404": components['schemas']['ErrorBody'] }; security: "bearerAuth" | "oauth2" };
    "abort_upload": { method: "delete"; path: "/v1/uploads/{upload_id}"; operationId: "abort_upload"; parameters: { query: Record<string, never>; path: { "upload_id": string } }; requestBody: components['schemas']['UploadAbortRequest']; responses: { "200": components['schemas']['UploadAbortResult']; "401": components['schemas']['ErrorBody']; "403": components['schemas']['ErrorBody']; "404": components['schemas']['ErrorBody'] }; security: "bearerAuth" | "oauth2" };
    "complete_upload": { method: "post"; path: "/v1/uploads/{upload_id}/complete"; operationId: "complete_upload"; parameters: { query: Record<string, never>; path: { "upload_id": string } }; requestBody: components['schemas']['UploadCompleteRequest']; responses: { "200": components['schemas']['UploadCompleteResult']; "400": components['schemas']['ErrorBody']; "401": components['schemas']['ErrorBody']; "403": components['schemas']['ErrorBody'] }; security: "bearerAuth" | "oauth2" };
    "put_upload_content": { method: "put"; path: "/v1/uploads/{upload_id}/content"; operationId: "put_upload_content"; parameters: { query: Record<string, never>; path: { "upload_id": string } }; requestBody: number[]; responses: { "200": components['schemas']['UploadStatus']; "400": components['schemas']['ErrorBody']; "401": components['schemas']['ErrorBody']; "403": components['schemas']['ErrorBody'] }; security: "bearerAuth" | "oauth2" };
    "watches_list": { method: "get"; path: "/v1/watches"; operationId: "watches_list"; parameters: { query: { "enabled"?: boolean | null; "source_id"?: string | null; "adapter"?: string | null; "limit"?: number | null; "cursor"?: string | null }; path: Record<string, never> }; requestBody: never; responses: { "200": components['schemas']['Page_WatchSummary']; "401": components['schemas']['ErrorBody']; "403": components['schemas']['ErrorBody']; "502": components['schemas']['ErrorBody'] }; security: "bearerAuth" | "oauth2" };
    "watches_create": { method: "post"; path: "/v1/watches"; operationId: "watches_create"; parameters: { query: Record<string, never>; path: Record<string, never> }; requestBody: components['schemas']['WatchRequest']; responses: { "200": components['schemas']['WatchResult']; "401": components['schemas']['ErrorBody']; "403": components['schemas']['ErrorBody']; "502": components['schemas']['ErrorBody'] }; security: "bearerAuth" | "oauth2" };
    "watches_get": { method: "get"; path: "/v1/watches/{watch_id}"; operationId: "watches_get"; parameters: { query: Record<string, never>; path: { "watch_id": string } }; requestBody: never; responses: { "200": components['schemas']['WatchResult']; "401": components['schemas']['ErrorBody']; "403": components['schemas']['ErrorBody']; "404": components['schemas']['ErrorBody']; "502": components['schemas']['ErrorBody'] }; security: "bearerAuth" | "oauth2" };
    "watches_update": { method: "patch"; path: "/v1/watches/{watch_id}"; operationId: "watches_update"; parameters: { query: Record<string, never>; path: { "watch_id": string } }; requestBody: components['schemas']['WatchUpdateRequest']; responses: { "200": components['schemas']['WatchResult']; "401": components['schemas']['ErrorBody']; "403": components['schemas']['ErrorBody']; "404": components['schemas']['ErrorBody']; "502": components['schemas']['ErrorBody'] }; security: "bearerAuth" | "oauth2" };
    "watches_delete": { method: "delete"; path: "/v1/watches/{watch_id}"; operationId: "watches_delete"; parameters: { query: Record<string, never>; path: { "watch_id": string } }; requestBody: never; responses: { "200": components['schemas']['WatchDeleteResponse']; "401": components['schemas']['ErrorBody']; "403": components['schemas']['ErrorBody']; "404": components['schemas']['ErrorBody']; "502": components['schemas']['ErrorBody'] }; security: "bearerAuth" | "oauth2" };
    "watches_exec": { method: "post"; path: "/v1/watches/{watch_id}/exec"; operationId: "watches_exec"; parameters: { query: Record<string, never>; path: { "watch_id": string } }; requestBody: components['schemas']['WatchExecRequest']; responses: { "200": components['schemas']['JobDescriptor']; "401": components['schemas']['ErrorBody']; "403": components['schemas']['ErrorBody']; "404": components['schemas']['ErrorBody']; "502": components['schemas']['ErrorBody'] }; security: "bearerAuth" | "oauth2" };
    "watches_history": { method: "get"; path: "/v1/watches/{watch_id}/history"; operationId: "watches_history"; parameters: { query: { "limit"?: number | null; "cursor"?: string | null; "status"?: components['schemas']['LifecycleStatus'] | null }; path: { "watch_id": string } }; requestBody: never; responses: { "200": components['schemas']['WatchHistoryResult']; "401": components['schemas']['ErrorBody']; "403": components['schemas']['ErrorBody']; "404": components['schemas']['ErrorBody']; "502": components['schemas']['ErrorBody'] }; security: "bearerAuth" | "oauth2" };
    "watches_pause": { method: "post"; path: "/v1/watches/{watch_id}/pause"; operationId: "watches_pause"; parameters: { query: Record<string, never>; path: { "watch_id": string } }; requestBody: never; responses: { "200": components['schemas']['WatchResult']; "401": components['schemas']['ErrorBody']; "403": components['schemas']['ErrorBody']; "404": components['schemas']['ErrorBody']; "502": components['schemas']['ErrorBody'] }; security: "bearerAuth" | "oauth2" };
    "watches_resume": { method: "post"; path: "/v1/watches/{watch_id}/resume"; operationId: "watches_resume"; parameters: { query: Record<string, never>; path: { "watch_id": string } }; requestBody: never; responses: { "200": components['schemas']['WatchResult']; "401": components['schemas']['ErrorBody']; "403": components['schemas']['ErrorBody']; "404": components['schemas']['ErrorBody']; "502": components['schemas']['ErrorBody'] }; security: "bearerAuth" | "oauth2" };
    "watches_status": { method: "get"; path: "/v1/watches/{watch_id}/status"; operationId: "watches_status"; parameters: { query: Record<string, never>; path: { "watch_id": string } }; requestBody: never; responses: { "200": components['schemas']['WatchStatusResponse']; "401": components['schemas']['ErrorBody']; "403": components['schemas']['ErrorBody']; "404": components['schemas']['ErrorBody']; "502": components['schemas']['ErrorBody'] }; security: "bearerAuth" | "oauth2" };
};
