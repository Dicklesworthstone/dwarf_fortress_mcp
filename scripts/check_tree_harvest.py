#!/usr/bin/env python3
"""Mandatory static Tree/1.21 consumer/input gate, never execution or admission.

Both qualification wrappers consume this check. It detects missing consumer,
custody-before-writer, test registration and source inventory. Delete it only
with removal of this isolated development feature.
"""
from pathlib import Path
import ast
import hashlib
import json
import re
from read_stable_repository_file import read_stable_regular_file

ROOT = Path(__file__).resolve().parents[1]
A = "crates/dfmcp-adapter/src/"
M = "crates/dfmcp-mcp/"
METHODS = ["Handshake", "ReadTreeHarvest", "PrepareTreeHarvest", "CommitTreeHarvest", "QueryTreeHarvest", "CancelTreeHarvest", "ReadTreeHarvestProgress"]
TOOLS = ["fortress_" + name for name in ("open_session", "observe", "query", "plan", "commit", "wait", "cancel", "checkpoint", "restore", "explain", "doctor")]
SOURCES = [
    "architecture/tree_harvest_v1_21.json", "architecture/tree_clock_v1.json",
    "bridge/common/tree_harvest.h", "bridge/common/one_attempt_native.h",
    "bridge/common/workshop_construction.h", "bridge/common/retained_snapshot.h",
    *["bridge/dfhack-tree-harvest-v1_21/" + n for n in ("CMakeLists.txt", "DfmcpTreeHarvestV1_21.proto", "dfmcp_tree_harvest_v1_21.cpp")],
    A + "lib.rs", *[A + "bounded_run/" + n for n in ("mod.rs", "journal.rs", "rpc.rs", "private_file.rs")], A + "order_run/mod.rs",
    *[A + "build_placement/rpc/" + n for n in ("codec.rs", "link.rs")],
    A + "build_placement/journal/private_file.rs", A + "workshop_construction/acknowledgement.rs",
    *[A + "tree_harvest/" + n for n in ("mod.rs", "rpc.rs", "journal.rs", "material_origin.rs", "tests.rs", "rpc_tests.rs", "journal_tests.rs")],
    *[A + "tree_harvest/" + n for n in ("clock.rs", "clock/tests.rs", "journal/clock_origin.rs", "journal/clock_origin_tests.rs")],
    *[A + "tree_harvest/" + n for n in ("approach.rs", "approach_tests.rs", "map_rpc.rs", "map_rpc_tests.rs")],
    A + "live_map.rs", "crates/dfmcp-world/src/map_region.rs", "crates/dfmcp-world/src/map_reachability.rs",
    M + "src/native_resource_project/config.rs", "docs/NATIVE_RESOURCE_PROJECT_MCP.md",
    M + "src/lib.rs", M + "src/tree_harvest_server.rs", M + "src/tree_harvest_server/runtime.rs",
    *[M + "src/tree_harvest_server/" + n for n in ("root_search.rs", "root_search_tests.rs", "staging.rs", "staging_tests.rs")],
    *[M + "src/tree_harvest_server/" + n for n in ("project.rs", "project_handoff.rs", "project_tests.rs")],
    M + "src/tree_harvest_server/presentation.rs",
    M + "src/tree_harvest_server/server_tests.rs",
    *[M + "src/tree_harvest_server/" + n for n in ("clock.rs", "clock_config_tests.rs", "clock_presentation.rs", "clock_presentation_tests.rs", "clock_runtime_tests.rs")],
    M + "src/bin/dfmcp-tree-harvest-v1-21-dev-server.rs",
    M + "tests/tree_harvest_stdio.rs", "tests/native/workshop/stubs.h",
    *["tests/native/tree_harvest/" + n for n in ("stubs.h", "handler.cpp", "vectors.json")],
    "tests/stdio/tree_harvest.py", "tests/stdio/tree_clock_runtime_peer.py",
    "tests/stdio/workshop.py", "tests/stdio/workshop_clock.py", "tests/native/workshop/vectors.json", "scripts/bounded_run_client.py",
    "scripts/read_stable_repository_file.py", "scripts/test_tree_harvest_native.py",
    "scripts/check_tree_harvest.py", "scripts/test_tree_harvest_source_inventory.py",
    "scripts/verify.sh", "scripts/qualify_local.sh", "docs/TREE_HARVEST_MCP.md", "docs/TREE_HARVEST_CLOCK.md",
]


def check(root: Path = ROOT) -> dict:
    texts, hashes = {}, {}
    for name in SOURCES:
        value = read_stable_regular_file(root / name, 4 * 1024 * 1024, name)
        texts[name] = value.content.decode("utf-8", errors="strict")
        if "\0" in texts[name]:
            raise ValueError(f"NUL in tree source: {name}")
        hashes[name] = value.sha256
    contract = json.loads(texts[SOURCES[0]])
    if contract["source_paths"] != SOURCES or contract["native_methods"] != METHODS:
        raise ValueError("tree exact source/method inventory differs")
    if contract["status"] != "implemented_unadmitted_development_only" or contract["production_admitted"] is not False:
        raise ValueError("tree development status cannot grant admission")
    if contract["mcp_consumer"]["tool_names"] != TOOLS or contract["plant_stable_id"] is not None:
        raise ValueError("tree waist or unknown identity differs")
    compact = {p: re.sub(r"\s+", "", t) for p, t in texts.items()}
    required = {
        A + "lib.rs": ["pubmodtree_harvest;"],
        M + "src/lib.rs": ["pubmodtree_harvest_server;"],
        A + "tree_harvest/mod.rs": ["pubmodapproach;", "pubmodmap_rpc;", "pubmodclock;", "pubmodjournal;", "pubmodrpc;", "pub(crate)modtests;"],
        A + "tree_harvest/journal.rs": ["pub(crate)modjournal_tests;", "modclock_origin;", "pubuseclock_origin::{CLOCK_ORIGIN_BYTES,TreeClockOrigin};", "ack.acknowledge(self.pin(),&w.reserve(crate::workshop_construction::acknowledgement::WORK_BYTESasusize)?,)?;", "letpermitted=self.dispatchable();self.permit=false;"],
        A + "tree_harvest/material_origin.rs": ["check(self.mode==Mode::Offline)?;self.material_checkpoint(acknowledgement,context)", "pubfnmaterial_checkpoint<", "work.charge(raw.len())?;", "acknowledgement.verify_tree(", "check(raw==self.raw)?;", "sample.generation==self.binding.generation", "last_state==State::Terminalasu8&&!pending_sample", "require(record.phase==2,", "pubconstfnachieved_tick(&self)->Option<u64>", "&&credit&&sample.tick<=original.deadline_tick&&sample.supply_observed()"],
        A + "tree_harvest/rpc.rs": ["modrpc_tests;", "self.prepared.take().as_ref()==Some(p)", "progress.generation==self.binding.generation", "consumed_tree_tick", "pubfnrequire_progress_at_or_after(", "self.progress_tick_floor=self.progress_tick_floor.max(tick);", "self.consumed_progress=Some(progress.clone());ifprogress.tick<self.progress_tick_floor"],
        A + "tree_harvest/clock.rs": ["modtests;", "pubfnnew(origin:TreeClockOrigin)", "self.original.deadline_tick", "self.journal.prepare_guarded(", "self.journal.commit_guarded(", "letreview=self.review.take();", "checked.supply_observed()", "target.authorize(&canonical_check", "self.binding.read_scope()"],
        A + "tree_harvest/journal/clock_origin.rs": ["pubfnclock_origin<", "pubfnrequire_capacity(", "self.samples.checked_add(count)", "self.pin.frames.checked_add(frames)", "self.retained_bytes.checked_add(bytes)", "acknowledgement.verify_tree(", "check(raw==self.raw)?;", "letorigin=self.clock_projection(&mutwork)?;", "modtests;"],
        M + "src/tree_harvest_server.rs": ["modserver_tests;", "modpresentation;", "modclock_presentation;", "spine(operation,session,request)", "\"fortress_plan\"", "\"fortress_commit\"", "reference[\"uncertain_effect\"]==true", "Action::ClockPlan(request)", "Action::ClockCommit(review_seal,confirmed)", "Action::ClockWait", "Action::ClockCancel", "presentation::publishable(&raw)", "runtime.withdraw_permission();"],
        M + "src/tree_harvest_server/presentation.rs": ["constCHUNK_BYTES:usize=24_000;", "ResultMeta::empty()", "CoreResult::Final(FinalCoreResult::ToolsCall{", ".encode()", "ENVELOPE_BYTES", ".len()+4096+", "\"dfmcp.tree-native-capture/1\"", "Digest32::of_bytes(chunk)", "overflow_packet(", "withdraw_unpublished_review("],
        M + "src/tree_harvest_server/runtime.rs": ["modclock;", "modclock_runtime_tests;", "self.withdraw();", "acks.latest()", "work.reserve(&current,32*1024*1024)", "journal::open_private(", "c.authorize(Capability::Query,RiskTier::ReadOnly,&[],Some(area))?;", "nonce(c,self.scope)?", "nonce(&work.reserve(&current,32)?,config.scope)?", "c.budget.max_bytes<32", "self.clock_allows_goal_sample(work,c)?;", "source.require_progress_at_or_after("],
        M + "src/tree_harvest_server/root_search.rs": ["constMAX_ROOTS:u32=32;", "work.left<allowance+after", "work.reserve(context,allowance)?", "source.fence();", "Capture::decode(capture.bytes())?!=capture", "self.source.registry()!=self.registry", "same_frontier(first,&capture)", "confirmed!=capture", "retain_tick(cause,scanner.high_tick)", "modtests;"],
        A + "tree_harvest/map_rpc.rs": ["Link::connect_tree_map(", "link.fence();", "consumed_tree_tick", "LiveMapObservation::decode_payload(", "value.map.region==region", "value.paused", "value.tick().get()>=work.context.anchor.tick.get()", "current.authorize(Capability::Query", "current.authorize(Capability::Observe"],
        A + "tree_harvest/approach.rs": ["pubconstMAX_TILES:usize=4096;", "pubconstMAX_WORK:u64=1_000_000;", "Capture::decode(capture.bytes())?!=*capture", "pubfnverify(", "pubfnselected(", "pubfnblocker("],
        M + "src/tree_harvest_server/staging.rs": ["DFMCP_ALLOW_UNADMITTED_TREE_STAGING", "DFMCP_MAP_TOKEN", "serde(deny_unknown_fields)", "map_rpc::acquire(", "current.authorize(Capability::Plan", "self.project_effect_deadline(current.anchor.tick.get())?", "!before.paused||before!=after", "root_search::retain_tick(cause,current.anchor.tick.get())", "modtests;"],
        M + "src/tree_harvest_server/clock.rs": ["modclock_config_tests;", "DFMCP_ALLOW_UNADMITTED_TREE_CLOCK", "DFMCP_RUN_ALLOW_CLOCK", "DFMCP_RUN_TOKEN", "Target::new(origin)?", "origin.require_capacity(ifmatches!(action,Action::Plan(_)){3}else{2})?;", "CLOCK_ORIGIN_BYTES+6*VIEW_BYTES+GUARD_BYTES+OPERATION_BYTES+CONNECT_BYTES+TREE_LOCAL_BYTES", "clock.prepare_guarded(", "clock.commit_guarded(", "journal.begin_sample(", "journal.consume_uncredited(", "journal.sample(", "before.require_capacity(1)?;", "owner.fence_advancement();"],
        M + "src/tree_harvest_server/clock_presentation.rs": [
            "modtests;", "args[\"scope\"]=json!(\"clock\");", "turn[\"briefing\"][\"clock_advanced\"]=Value::Null;",
            "\"current_pause_proven\"", "\"harvest_goal_proven\"",
            "letunattempted=matches!(run_state,Some(\"intent_recorded\"|\"prepared\"));",
            "letreconcilable=matches!(run_state,Some(\"dispatch_started\"|\"tracking\"|\"cancel_requested\"));",
            "run_state==Some(\"prepared\")", "elseifunsettled&&run_state==Some(\"terminal\")",
            "elseifunsettled&&unattempted", "elseifunsettled&&reconcilable",
            "ifreconcilable&&clock[\"unresolved\"]==true",
        ],
        M + "src/tree_harvest_server/clock_runtime_tests.rs": ["tree_clock_runtime_peer.py", "Command::new(\"python3\")"],
        M + "src/tree_harvest_server/project.rs": ["pub(crate)fnfrom_resource_project_environment(", "parent_check()?;", "pub(crate)fnvalidate_project_recovery(", "self.external!=Some(pin(&reference[\"acknowledged\"])?", "pub(crate)fnretain_project_recovery(", "pub(crate)fnvalidate_project_original_policy(", "Some(original.deadline_tick)!=self.config.project_deadline", "self.withdraw();self.validate_project_original_policy()", "self.project.fenced|=frontier.fenced", "original_review_seal", "native_capture_commitment", "\"raw_bytes_inline\":false", "\"current_tree_owner\"", "\"original_tree_journal\"", "pub(crate)fnperform_project("],
        M + "src/tree_harvest_server/project_handoff.rs": ["pub(crate)structTreeProjectHandoff", "serde(deny_unknown_fields)", "pub(crate)fnverify_origin(", "pub(crate)fnproject_handoff(", "source.require_progress_at_or_after(self.high_tick)", "self.retain_project_progress(&progress)", "self.project.fenced=true", "origin.achieved_tick()!=Some(self.achieved_tick)", "handoff.verify_origin(&origin)?", "TreeProjectHandoff::from_json(&handoff.to_json())?"],
        M + "src/bin/dfmcp-tree-harvest-v1-21-dev-server.rs": ["dfmcp_mcp::tree_harvest_server::run_stdio();", "std::process::ExitCode::FAILURE"],
    }
    for name, tokens in required.items():
        if any(token not in compact[name] for token in tokens):
            raise ValueError(f"tree required boundary missing: {name}")
    search = compact[M + "src/tree_harvest_server/root_search.rs"]
    if any(token in search for token in ("source.prepare(", "source.commit(", "source.cancel(", "source.progress(")):
        raise ValueError("Tree root search may only read candidate captures")
    if any(token not in compact[M + "src/tree_harvest_server/runtime.rs"] for token in (
            "modroot_search;", "config.discover_root(", "config.input.root=capture.root;",
            "root_search::retain_opening_failure(cause,retained_search.as_ref())")):
        raise ValueError("Tree selection must precede immutable custody and retain opening failures")
    if "config.has_clock()||config.has_root_search()" not in compact[M + "src/tree_harvest_server.rs"]:
        raise ValueError("Tree search default must fit its prepaid opening inside the unchanged ceiling")
    if any(token not in search for token in (
            "scan_with_approach(", "self.staging_map(work,&current)?", "model.blocker(&capture)?",
            "model.selected(capture)?", "super::staging::verify_bracket(model.observation(),&after)?",
            "scanner.guard_work()?;", "check_report_size(&outcome.report)?;")):
        raise ValueError("Tree staging selection must retain the route, complete Map bracket and current work guards")
    if any(token in compact[A + "tree_harvest/map_rpc.rs"] for token in (
            "PrepareTreeHarvest", "CommitTreeHarvest", "ControlClock", "WriteCommand")):
        raise ValueError("Tree staging Map reader must remain read-only")
    server = texts[M + "src/tree_harvest_server.rs"]
    handlers = re.findall(r"pub fn (fortress_\w+)\(", server)
    if len(handlers) != 11 or set(handlers) != set(TOOLS):
        raise ValueError("tree eleven handlers differ")
    if server.count("-> McpResult<CompleteResult<FinalCallToolResult>>") != 11:
        raise ValueError("tree tools must return explicit typed modern results")
    packaging = {
        "schema": "dfmcp.tree-native-capture/1", "content_zero": "complete_agent_turn_ack_and_descriptors",
        "encoding": "hex", "raw_chunk_bytes": 24000, "result_string_bytes_max": 65536,
        "complete_jsonrpc_bytes_max": 524288, "jsonrpc_encoded_string_id_bytes_max": 256, "jsonrpc_numeric_id_bytes_max": 4096,
        "binding": ["field_path", "byte_length", "sha256", "ordered_content_index", "offset_bytes", "chunk_byte_length", "chunk_sha256"],
        "consumer_must_verify_all_blocks": True, "transport_limits_changed": False,
    }
    if contract.get("mcp_result_packaging") != packaging:
        raise ValueError("tree result packaging contract differs")
    for name in ("OpenSession", "Observe", "Query", "Plan", "Commit", "Wait", "Cancel", "Checkpoint", "Restore", "Explain", "Doctor"):
        if f".tool(Fortress{name})" not in compact[M + "src/tree_harvest_server.rs"]:
            raise ValueError("unregistered tree tool")
    journal = compact[A + "tree_harvest/journal.rs"]
    dispatch = journal.index("self.append_work(State::Dispatched,")
    writer = journal.index("letrecord=writer(", dispatch)
    if not dispatch < journal.index("guard(&work.current()?)?;", dispatch) < writer:
        raise ValueError("tree pre-dispatch ACK/guard ordering differs")
    native = ast.parse(texts["scripts/test_tree_harvest_native.py"])
    constants = {}
    for node in native.body:
        if isinstance(node, ast.Assign) and len(node.targets) == 1 and isinstance(node.targets[0], ast.Name):
            try:
                constants[node.targets[0].id] = ast.literal_eval(node.value)
            except (ValueError, TypeError):
                pass
            if node.targets[0].id == "INPUTS":
                constants["INPUTS"] = [constants[v.id] if isinstance(v, ast.Name) else ast.literal_eval(v) for v in node.value.elts]
            if node.targets[0].id == "MUTATIONS":
                constants["MUTATION_NAMES"] = [ast.literal_eval(k) for k in node.value.keys]
    if constants.get("INPUTS") != contract["native_component_source_paths"] or constants.get("MUTATION_NAMES") != contract["native_mutants"]:
        raise ValueError("tree native source/mutant inventory differs")
    cpp = texts["tests/native/tree_harvest/handler.cpp"]
    if re.findall(r'run\("([^"]+)",', cpp) != contract["native_scenarios"]:
        raise ValueError("tree native scenarios differ")
    if hashlib.sha256(texts["tests/native/tree_harvest/vectors.json"].encode()).hexdigest() != contract["native_vectors_sha256"]:
        raise ValueError("original tree vectors changed")
    rust = [A + "tree_harvest/" + n for n in ("tests.rs", "journal_tests.rs", "rpc_tests.rs", "clock/tests.rs", "journal/clock_origin_tests.rs", "approach_tests.rs", "map_rpc_tests.rs")]
    unit = [M + "src/tree_harvest_server/" + n for n in ("server_tests.rs", "clock_config_tests.rs", "clock_presentation_tests.rs", "clock_runtime_tests.rs", "project_tests.rs", "root_search_tests.rs", "staging_tests.rs")] + [M + "src/native_resource_project/config.rs"]
    integration = [M + "tests/tree_harvest_stdio.rs"]
    actual = {
        "adapter_rust_cases": [name for p in rust for name in re.findall(r"#\[test\]\s*fn (\w+)", texts[p])],
        "mcp_unit_cases": [name for p in unit for name in re.findall(r"#\[test\]\s*fn (\w+)", texts[p])],
        "rust_stdio_cases": [name for p in integration for name in re.findall(r"#\[test\]\s*fn (\w+)", texts[p])],
        "python_stdio_cases": re.findall(r"^    def (test_\w+)\(", texts["tests/stdio/tree_harvest.py"], re.MULTILINE),
        "python_inventory_cases": re.findall(r"^    def (test_\w+)\(", texts["scripts/test_tree_harvest_source_inventory.py"], re.MULTILINE),
    }
    if actual != contract["focused_test_cases"]:
        raise ValueError(f"registered tree test names differ: {actual}")
    for wrapper in ("scripts/verify.sh", "scripts/qualify_local.sh"):
        if any(name not in texts[wrapper] for name in ("check_tree_harvest.py", "test_tree_harvest_source_inventory.py", "test_tree_harvest_native.py --mutations", "tests/stdio/tree_harvest.py", "tests/stdio/tree_clock_runtime_peer.py")):
            raise ValueError("tree mandatory gate wiring absent")
    expected_root_selection = {
        "legacy_schema": "dfmcp.tree-harvest-mcp-development/1",
        "search_schema": "dfmcp.tree-harvest-search-mcp-development/1",
        "origin_field": "root",
        "extent_field": "root_extent",
        "maximum_roots": 32,
        "order": "z_then_y_then_x",
        "recovery_selector": "selected_root",
        "fresh_selection_selector_allowed": False,
        "selection_before_root_bound_custody": True,
        "independent_exact_winner_reread": True,
        "same_paused_source_and_registry_frontier": True,
        "full_computed_effect_scope_and_protected_policy_required": True,
        "hidden_or_incomplete_evidence_is_unknown": True,
        "negative_scope": "examined host domain at the observed source frontier",
        "native_search_methods": [
            "ReadTreeHarvest"
        ],
        "complete_opening_work_reserved_before_contact": True,
        "single_shrinking_wall_deadline": True,
        "default_byte_work": 536870912,
        "maximum_byte_work_unchanged": True,
        "consumed_tick_retained_on_search_failure": True,
        "observe_or_recovery_reselects": False,
        "offline_recovery_native_contact": False,
        "separate_plan_and_commit_required": True,
        "new_native_protocol": False,
        "new_public_tool": False,
        "production_admitted": False
    }
    if contract["mcp_consumer"].get("root_selection") != expected_root_selection:
        raise ValueError("Tree bounded root-selection contract differs")
    expected_staging = {'schema': 'dfmcp.tree-harvest-staging-mcp-development/1', 'enabled_by_default': False, 'opt_in': 'DFMCP_ALLOW_UNADMITTED_TREE_STAGING=1', 'credential': 'DFMCP_MAP_TOKEN', 'native_map_profile': 'map/1.5', 'independent_map_generation': True, 'same_pinned_endpoint': True, 'fields': ['map_generation', 'region_origin', 'region_size', 'from'], 'maximum_map_tiles': 4096, 'maximum_roots': 32, 'maximum_model_work': 1000000, 'maximum_complete_report_bytes': 16384, 'route_policy': 'observed-cardinal-floor-stairs-to-tree-chopping-side/1', 'path_policy': 'staging-rooted-bfs-stable-tile-index/1', 'path_witness_schema': 'dfmcp-tree-staging-approach-rust/1', 'map_tree_map_equal_paused_endpoint_bracket': True, 'bracket_required_for_negative_result': True, 'complete_path_required': True, 'silent_path_truncation': False, 'source_overlap_must_agree': True, 'native_game_pathfinding_proven': False, 'haul_route_proven': False, 'atomic_snapshot_proven': False, 'recovery_rescans_or_contacts_map': False, 'route_retained_as_current_precondition': False, 'original_tree_custody_and_native_effects_unchanged': True, 'production_admitted': False}
    if contract["mcp_consumer"].get("staging_selection") != expected_staging:
        raise ValueError("Tree bounded staging-selection contract differs")
    expected_clock = {
        "contract": "architecture/tree_clock_v1.json",
        "enabled_by_default": False,
        "default_session_game_ticks": 0,
        "native_protocol": "run/1.13",
        "plan_kind": "run_tree",
        "commit_wait_cancel_scope": "clock",
        "opt_in": "DFMCP_ALLOW_UNADMITTED_TREE_CLOCK=1",
        "permission": "DFMCP_RUN_ALLOW_CLOCK=1",
        "credential": "DFMCP_RUN_TOKEN",
        "independent_named_and_native_authority": True,
        "deadline": "inherited original Tree deadline; never renewed",
        "clock_receipt_proves_harvest": False,
        "recovery_restores_control": False,
    }
    if (contract.get("clock_implementation_added") is not True
            or contract.get("native_clock_implementation_added") is not False
            or contract["mcp_consumer"].get("clock_control") is not True
            or contract["mcp_consumer"].get("clock_control_policy") != expected_clock):
        raise ValueError("optional independent Tree clock contract differs")
    clock = json.loads(texts["architecture/tree_clock_v1.json"])
    if (clock.get("schema") != "dfmcp.tree-clock/1"
            or clock.get("tree_protocol") != "tree-harvest/1.21"
            or clock.get("clock_protocol") != "run/1.13"
            or any(clock.get(key) is not False for key in
                   ("new_native_protocol", "new_public_tool", "production_admission_added"))
            or not set(clock.get("source_paths", [])) <= set(SOURCES)):
        raise ValueError("Tree clock cannot widen native protocols, tools or admission")
    expected_material_import = {
        "consumer": "workshop/1.20 material discovery",
        "owner_mode": "offline",
        "requires_current_independent_tree_ack": True,
        "original_designation_receipt_required": True,
        "pending_or_indeterminate_history_accepted": False,
        "retained_source_floors": "derive from exact privately retained original and every consumed progress frame",
        "canonical_history_rewritten": False,
        "native_calls_or_custody_writes": False,
        "restores_preparation_or_dispatch_permission": False,
        "current_material_or_causal_provenance_proved": False,
    }
    if contract.get("read_only_material_import") != expected_material_import:
        raise ValueError("Tree read-only material import contract differs")
    expected_project = {
        "module": "tree_harvest_server::runtime::project",
        "handoff_schema": "dfmcp.tree-project-handoff/1", "handoff_max_bytes": 16384,
        "parent_guard_required": True, "standalone_isolation_unchanged": True,
        "original_deadline_renewed": False, "native_horizon_ticks_max": 12000,
        "historical_credited_completion_required": True, "fresh_continuous_supply_required": True,
        "custody_verified_before_and_after_fresh_read": True,
        "clock_settled_without_preparation_or_uncertainty": True,
        "entered_source_failure_stickily_fences": True,
        "exact_parent_ack_and_clock_recovery_pins_required": True,
        "recovered_original_deadline_matches_immutable_parent_before_checkpoint": True,
        "recovery_restores_permission": False, "unacknowledged_opening_adopts_old_history": False,
        "compact_review_capsule": "SHA256 and byte length; current owner or original journal identified; raw bytes not inline",
        "import": "parent freezes handoff, releases Tree owner, Workshop independently reopens exact original Offline and freshly qualifies material",
        "handoff_is_current_supply_or_mutation_authority": False,
        "new_native_protocol": False, "new_public_tool": False,
    }
    if contract.get("project_parent_seam") != expected_project:
        raise ValueError("Tree parent transfer or compact review contract differs")
    handoff = compact[M + "src/tree_harvest_server/project_handoff.rs"]
    if handoff.count(".material_checkpoint(") != 2 or handoff.count("clock.project_handoff(") != 2:
        raise ValueError("Tree handoff requires both exact custody and settled-clock brackets")
    expected_review_budget = {
        "bead": "dfmcp-reality-wiring-proof-4bf.14.3",
        "default_wall_millis": 60000, "maximum_wall_millis": 60000,
        "connection_deadline_renewal": False,
        "pre_dispatch_expiry": "reject before durable dispatch; consume local permission; retain original preparation custody for reconciliation",
        "after_dispatch_failure": "indeterminate original effect; no automatic retry",
    }
    if contract.get("prepared_review_budget") != expected_review_budget:
        raise ValueError("prepared review budget contract differs")
    if "unwrap_or(60000)" not in texts["crates/dfmcp-mcp/src/tree_harvest_server.rs"]:
        raise ValueError("prepared review default differs")
    runtime = texts["crates/dfmcp-mcp/src/tree_harvest_server/runtime.rs"]
    if runtime.index("source.preflight_commit(") >= runtime.index("let record = self.journal.dispatch("):
        raise ValueError("prepared connection preflight must precede durable dispatch")
    return {"status": "passed_static_only", "source_sha256": hashes, "rust_executed": False, "sdk_or_game_executed": False, "production_admitted": False}


if __name__ == "__main__":
    print(json.dumps(check(), sort_keys=True, indent=2))
