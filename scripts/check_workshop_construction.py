#!/usr/bin/env python3
"""Static workshop/1.20 wiring gate; not Rust, SDK, game or admission proof.

Consumed by both mandatory verification commands. Rejects missing or drifted
registered consumer, fixed input inventory, acknowledgement-before-writer and
modern tool contracts. Remove only when this development profile is removed.
"""
from pathlib import Path
import ast
import json
import re
from read_stable_repository_file import read_stable_regular_file

ROOT = Path(__file__).resolve().parents[1]
ADAPTER = "crates/dfmcp-adapter/src/workshop_construction/"
TREE = "crates/dfmcp-adapter/src/tree_harvest/"
MCP = "crates/dfmcp-mcp/src/"
METHODS = ["Handshake", "ReadWorkshop", "PrepareWorkshop", "CommitWorkshop", "QueryWorkshop", "CancelWorkshop", "ReadWorkshopProgress"]
TOOLS = ["fortress_" + name for name in ("open_session", "observe", "query", "plan", "commit", "wait", "cancel", "checkpoint", "restore", "explain", "doctor")]
SOURCES = [
    "architecture/workshop_construction_v1_20.json", "bridge/common/retained_snapshot.h", "bridge/common/workshop_construction.h", "bridge/common/one_attempt_native.h",
    "bridge/dfhack-workshop-v1_20/CMakeLists.txt", "bridge/dfhack-workshop-v1_20/DfmcpWorkshopV1_20.proto",
    "bridge/dfhack-workshop-v1_20/dfmcp_workshop_v1_20.cpp", "crates/dfmcp-adapter/src/lib.rs",
    "crates/dfmcp-adapter/src/build_placement/rpc/codec.rs", "crates/dfmcp-adapter/src/build_placement/rpc/link.rs",
    *[ADAPTER + name for name in ("mod.rs", "acknowledgement.rs", "journal.rs", "journal_tests.rs", "rpc.rs", "rpc_tests.rs", "tests.rs")],
    ADAPTER + "production_origin.rs", ADAPTER + "production_origin_tests.rs",
    ADAPTER + "clock.rs", ADAPTER + "clock/tests.rs",
    ADAPTER + "tree_material.rs", ADAPTER + "tree_material_tests.rs",
    ADAPTER + "approach.rs", ADAPTER + "approach_tests.rs",
    *[TREE + name for name in ("mod.rs", "journal.rs", "material_origin.rs", "rpc.rs", "tests.rs", "journal_tests.rs")],
    *[TREE + name for name in ("approach.rs", "approach_tests.rs", "map_rpc.rs", "map_rpc_tests.rs")],
    "crates/dfmcp-adapter/src/live_map.rs", "crates/dfmcp-world/src/map_region.rs", "crates/dfmcp-world/src/map_reachability.rs",
    "tests/native/tree_harvest/vectors.json",
    MCP + "lib.rs", MCP + "workshop_construction_server.rs",
    *[MCP + "workshop_construction_server/" + name for name in ("runtime.rs", "project.rs", "project_tests.rs", "project_template.rs", "project_template_tests.rs", "production_handoff.rs", "production_handoff_tests.rs", "presentation.rs", "tests.rs", "clock.rs", "clock_config_tests.rs", "clock_presentation_tests.rs", "material_selection.rs", "site_search.rs", "site_search_tests.rs", "tree_material.rs", "tree_material_tests.rs")],
    *[MCP + "workshop_construction_server/" + name for name in ("approach.rs", "approach_tests.rs", "site_approach_tests.rs")],
    MCP + "tree_harvest_server.rs",
    *[MCP + "tree_harvest_server/" + name for name in ("runtime.rs", "root_search.rs", "root_search_tests.rs", "staging.rs", "staging_tests.rs", "clock.rs", "project.rs", "project_handoff.rs", "project_tests.rs")],
    MCP + "bin/dfmcp-workshop-v1-20-dev-server.rs", "crates/dfmcp-mcp/tests/workshop_construction_stdio.rs",
    *["tests/native/workshop/" + name for name in ("stubs.h", "handler.cpp", "vectors.json", "continuity_vectors.json")],
    "tests/stdio/workshop.py", "tests/stdio/workshop_tree_material.py", "tests/stdio/workshop_clock.py", "tests/stdio/tree_harvest.py",
    "scripts/read_stable_repository_file.py", "scripts/test_workshop_native.py",
    "scripts/test_workshop_source_inventory.py", "scripts/check_workshop_construction.py", "scripts/verify.sh",
    "scripts/qualify_local.sh", "docs/WORKSHOP_CONSTRUCTION_MCP.md", "docs/TREE_HARVEST_MCP.md",
    "docs/WORKSHOP_CLOCK.md",
    "crates/dfmcp-mcp/src/workshop_construction_server/parent_config.rs",
    "crates/dfmcp-mcp/src/workshop_construction_server/parent_owner.rs",
    "crates/dfmcp-mcp/src/workshop_production_config.rs",
    "crates/dfmcp-mcp/src/workshop_production_config_tests.rs",
    "crates/dfmcp-mcp/src/workshop_production_runtime.rs",
    "crates/dfmcp-mcp/src/workshop_production_runtime_tests.rs",
    "crates/dfmcp-mcp/src/workshop_production_server.rs",
    "crates/dfmcp-mcp/src/workshop_production_server_tests.rs",
    "crates/dfmcp-mcp/src/live_production_runtime.rs",
    "crates/dfmcp-mcp/src/live_production_runtime/config.rs",
    "crates/dfmcp-mcp/src/live_production_runtime/parent_config_tests.rs",
    "crates/dfmcp-mcp/src/live_production_runtime/workshop_parent.rs",
    "crates/dfmcp-mcp/src/live_production_server.rs",
    "crates/dfmcp-mcp/src/live_production_presentation.rs",
    "crates/dwarf-fortress-mcp/src/main.rs",
    "tests/stdio/gameplay_cli.py",
    "crates/dwarf-fortress-mcp/tests/gameplay_cli.rs",
    "docs/WORKSHOP_PRODUCTION_MCP.md",
    "docs/COMBINED_PRODUCTION_MCP.md",
    "docs/WORKSHOP_APPROACH_MCP.md",
    "docs/NATIVE_RESOURCE_PROJECT_MCP.md",
    "architecture/native_resource_project_v1.json",
    MCP + "native_resource_project/config.rs",
    MCP + "native_resource_project/runtime.rs",
]


def check(root: Path = ROOT) -> dict:
    text = {}
    hashes = {}
    for name in SOURCES:
        value = read_stable_regular_file(root / name, 4 * 1024 * 1024, name)
        text[name] = value.content.decode("utf-8", errors="strict")
        if "\0" in text[name]:
            raise ValueError(f"NUL in workshop source: {name}")
        hashes[name] = value.sha256
    contract = json.loads(text[SOURCES[0]])
    if contract["source_paths"] != SOURCES or contract["methods"] != METHODS:
        raise ValueError("workshop exact source inventory or method list differs")
    if contract["status"] != "implemented_unadmitted_development_only" or contract["production_admitted"] is not False:
        raise ValueError("workshop development source cannot grant admission")
    if contract["mcp_consumer"]["tool_names"] != TOOLS or contract["mcp_consumer"]["canonical_world_adapter"] is not False:
        raise ValueError("workshop tool or canonical continuity contract differs")
    compact = {name: re.sub(r"\s+", "", value) for name, value in text.items()}
    required = {
        "crates/dfmcp-adapter/src/lib.rs": ["pubmodworkshop_construction;"],
        MCP + "lib.rs": ["pubmodworkshop_construction_server;"],
        MCP + "bin/dfmcp-workshop-v1-20-dev-server.rs": ["dfmcp_mcp::workshop_construction_server::run_stdio();"],
        ADAPTER + "mod.rs": ["pubmodacknowledgement;", "pubmodjournal;", "pubmodrpc;", "modtree_material;", "WorkshopMaterialDiscovery,WorkshopMaterialOffer", "pubusejournal::production_origin;", "pubfnfrom_source_pins("],
        ADAPTER + "journal.rs": ["pubmodproduction_origin;"],
        ADAPTER + "acknowledgement.rs": ["fnverify_workshop_offline(&mutself,context:&OperationContext)->Result<()>{check(self.offline)?;self.verify_workshop(context)}", "fnverify_workshop(&mutself,context:&OperationContext)->Result<()>{check(matches!(self.protocol,Protocol::Workshop)&&self.scope.is_none())?;self.verify(context)}"],
        ADAPTER + "production_origin.rs": ["pubfnproduction_origin<", "ifself.mode!=WorkshopMode::Offline", "pubfnhandoff_checkpoint<", "acknowledgement.verify_workshop(", "origin_bytes(&self.binding,self.pin(),&record,high_tick,high_building)", "self.production_floors(key,&mutwork)?", "acknowledgement.verify_workshop_offline(", "pubfnretain_recovery_floor(", "pubfnfence(&mutself)", "pubfnretain_source_manifest(", "self.high_tick=self.high_tick.max(progress.tick());", "ifgoal!=WorkshopGoal::Complete"],
        TREE + "journal.rs": ["modmaterial_origin;", "pubusematerial_origin::TreeMaterialOrigin;"],
        TREE + "material_origin.rs": ["pubfnmaterial_origin<", "check(self.mode==Mode::Offline)?;self.material_checkpoint(acknowledgement,context)", "pubfnmaterial_checkpoint<", "acknowledgement.verify_tree(", "self.material_projection(&self.raw"],
        ADAPTER + "tree_material.rs": ["pubconstMAX_OFFERS:usize=64;", "Progress::decode(progress.bytes(),&origin.original().plan)?!=progress", "capture.tick()!=self.progress.tick"],
        ADAPTER + "rpc.rs": ["self.prepared.take().as_ref()==Some(permit.plan())"],
        MCP + "workshop_construction_server/runtime.rs": ["open_private_acknowledgements(", "acks.latest()", "self.withdraw();", "modtree_material;", "modmaterial_selection;", "self.tree_material=None;", "advance_authorization_tick", "modproduction_handoff;", "Action::ProductionHandoff", "modproject;", "parent_check()?;", "validate_family_environment()?;", "self.config.project_effect_deadline(c.anchor.tick.get())?;", "capability==Capability::Construct"],
        MCP + "workshop_construction_server/project.rs": ["pub(crate)fnfrom_resource_project_environment(","pub(crate)fnvalidate_project_recovery(","self.pin!=Some(retained.decode()?)","&configured[\"recovery\"]!=retained","pub(crate)fnretain_project_recovery(","owner.fence_advancement();","self.high_generation=self.high_generation.max(frontier.high_generation)","self.high_building=self.high_building.max(frontier.high_next_building_id)",".max(self.clock.as_ref().map_or(0,clock::Owner::high_tick))","original.remove(\"review_seal\")","pub(crate)fnperform_project(","narrow_current(ceiling,remaining,started)?","pub(crate)fnproject_handoff(","owner.production_handoff(self.journal.binding(),&inventory,&current)","letsource_changed=manifest.endpoint!=binding.endpoint()","self.config.capture(checkpoint.record().plan().before())?;","ifgoal!=WorkshopGoal::Complete","self.withdraw();"],
        MCP + "workshop_construction_server/project_template.rs": [
            "pub(crate)structProjectWorkshopTemplate",
            "config.policy[\"clock\"][\"initialize\"]!=json!(config.input.initialize)",
            "pub(crate)fnactivate(", "self.config.current()?",
            "handoff.binding()!=&expected.binding",
            "handoff.project_deadline_tick()!=expected.deadline",
            "tree_material::Config::from_project_handoff(handoff,&config.input,)?",
            "config.project_tree_pending=false",
            "tree.project_root_search_domain()",
            "recovered_root:(!tree.project_initializing()).then(||tree.project_root())",
            "None=>root==self.root",
            "search.recovered_root.is_none_or(|selected|selected==root)",
            "coordinate>=origin&&coordinate<origin+u64::from(search.extent[axis])",
            "pub(crate)fnactivate_with_tree_checkpoint(",
            "pub(crate)fnvalidate_tree_handoff(",
            "!expected.allows_root(handoff.root())",
            "expected.validate_selected_checkpoint(handoff,checkpoint)",
            "ifself.search.is_none(){returnOk(());}",
            "checkpoint[\"selected_root\"]!=json!(handoff.root())",
            "checkpoint[\"acknowledged\"]!=acknowledged",
            "checkpoint[\"original\"][\"key\"]!=handoff.original_key()",
            "checkpoint[\"original\"][\"plan_digest\"]!=handoff.original_plan_digest().to_hex()",
            "checkpoint[\"original\"][\"deadline_tick\"]!=handoff.project_deadline_tick()",
            "checkpoint[\"original\"][\"dispatch_started\"]!=true",
            "checkpoint[\"original\"][\"unresolved\"]!=false",
            "self.validate_tree_handoff(handoff,checkpoint)?;",
        ],
        MCP + "tree_harvest_server/project.rs": [
            "pub(crate)fnproject_root_search_domain(",
            "reference.get(\"selected_root\")!=Some(&json!(self.input.root))",
            "self.external!=Some(pin(&reference[\"acknowledged\"])?)",
        ],
        MCP + "workshop_construction_server/project_template_tests.rs": [
            "fndiscovered_tree_template_accepts_later_selected_root_with_exact_parent_checkpoint(",
            "fndiscovered_tree_material_refuses_another_selection_or_unacknowledged_original(",
            "fndiscovered_tree_recovery_cannot_select_another_in_domain_donor(",
            "fndiscovered_tree_domain_rejects_outside_roots_without_changing_legacy_templates(",
            "fndiscovered_tree_material_composes_with_bounded_workshop_site_selection(",
        ],
        MCP + "workshop_construction_server/production_handoff.rs": ["pub(crate)structProductionHandoff", "fncomplete_original(", "entry.goal_complete()", "entry.needs_reconciliation()", "acknowledgements.latest()!=Some(pin)", "self.handoff_ack(pin,", "pub(crate)fnproduction_handoff(", "pub(crate)fnproduction_handoff_view(", "\"current_completion_proven\":false", "\"production_ready\":false", "\"native_calls\":0", "self.withdraw();"],
        MCP + "workshop_construction_server/clock.rs": ["retained_tick_floor", "journal.cached_records().fold(", "pub(super)fnproduction_handoff(", "self.prepared_seal().is_some()", "view.pending", "view.unresolved", "self.advancement_fenced"],
        MCP + "workshop_construction_server/tree_material.rs": ["WorkshopMode::Offline", "self.journal.material_origin(", "source.progress(", "self.high_tick=self.high_tick.max(progress.tick)", "self.verify(work)?;", "handoff.verify_origin(&origin)?", "source.require_progress_at_or_after(self.high_tick)", "self.fenced|=self.config.project_handoff.is_some()"],
        MCP + "workshop_construction_server/material_selection.rs": ["donor.qualify(handle,&capture,work)?;", "donor.verify(work)?;", "self.guard.selection=Some(capture.selection());"],
        MCP + "workshop_construction_server/presentation.rs": ["spine(operation,session,request)", "canonical_world_anchor_available", "\"fortress_commit\"", "\"fortress_plan\"", "\"fortress_observe\""],
    }
    for name, tokens in required.items():
        if any(token not in compact[name] for token in tokens):
            raise ValueError(f"required workshop consumer boundary missing: {name}")
    server = text[MCP + "workshop_construction_server.rs"]
    handlers = re.findall(r"pub fn (fortress_\w+)\(", server)
    if len(handlers) != len(TOOLS) or set(handlers) != set(TOOLS):
        raise ValueError("registered workshop handler list differs")
    query = re.search(r"pub fn fortress_query\s*\(\s*session_id\s*:\s*String\s*,\s*mode\s*:\s*Option<String>\s*,?\s*\)", server)
    if query is None or any(token not in compact[MCP + "workshop_construction_server.rs"] for token in
                            ("\"production_handoff\"", "Action::ProductionHandoff", "\"inspect\"")):
        raise ValueError("Workshop Query must retain optional closed inspect/production_handoff routing")
    for handler in ("OpenSession", "Observe", "Query", "Plan", "Commit", "Wait", "Cancel", "Checkpoint", "Restore", "Explain", "Doctor"):
        if f".tool(Fortress{handler})" not in compact[MCP + "workshop_construction_server.rs"]:
            raise ValueError("workshop handler is not registered")
    journal = compact[ADAPTER + "journal.rs"]
    dispatch = journal.index("entry.state=WorkshopState::DispatchStarted;")
    writer = journal.index("source.commit(", dispatch)
    acknowledge = journal.find("guard.acknowledge(self.pin(),", dispatch, writer)
    if acknowledge < 0:
        raise ValueError("independent acknowledgement missing before native writer")
    if "generation>=self.generation" not in compact[ADAPTER + "mod.rs"]:
        raise ValueError("workshop source fencing missing")
    for wrapper in ("scripts/verify.sh", "scripts/qualify_local.sh"):
        if any(name not in text[wrapper] for name in ("check_workshop_construction.py", "test_workshop_source_inventory.py", "test_workshop_native.py --mutations", "tests/stdio/workshop.py", "tests/stdio/workshop_tree_material.py", "tests/stdio/workshop_clock.py")):
            raise ValueError("workshop static/component/syntax gates missing from mandatory wrapper")
    native = ast.parse(text["scripts/test_workshop_native.py"])
    constants = {}
    inputs = None
    mutants = None
    for node in native.body:
        if isinstance(node, ast.Assign) and len(node.targets) == 1 and isinstance(node.targets[0], ast.Name):
            name = node.targets[0].id
            if isinstance(node.value, ast.Constant) and isinstance(node.value.value, str):
                constants[name] = node.value.value
            if name == "INPUTS" and isinstance(node.value, ast.List):
                inputs = [constants[value.id] if isinstance(value, ast.Name) else ast.literal_eval(value) for value in node.value.elts]
            if name == "MUTATIONS" and isinstance(node.value, ast.Dict):
                mutants = [ast.literal_eval(key) for key in node.value.keys]
    if inputs != contract["native_component_source_paths"] or not mutants or len(mutants) != 12 or len(set(mutants)) != 12:
        raise ValueError("native required inventory or individual mutant list differs")
    if not {"missing_worker_labor_validity", "missing_worker_job_availability"} <= set(mutants):
        raise ValueError("independent worker guards lack individual mutants")
    actual_counts = {
        "adapter_rust_cases": sum(text[ADAPTER + name].count("#[test]") for name in ("tests.rs", "journal_tests.rs", "rpc_tests.rs")),
        "clock_adapter_rust_cases": text[ADAPTER + "clock/tests.rs"].count("#[test]"),
        "tree_material_adapter_rust_cases": text[ADAPTER + "tree_material_tests.rs"].count("#[test]"),
        "approach_adapter_rust_cases": text[ADAPTER + "approach_tests.rs"].count("#[test]"),
        "production_origin_adapter_rust_cases": text[ADAPTER + "production_origin_tests.rs"].count("#[test]"),
        "mcp_unit_cases": text[MCP + "workshop_construction_server/tests.rs"].count("#[test]"),
        "site_search_mcp_cases": text[MCP + "workshop_construction_server/site_search_tests.rs"].count("#[test]"),
        "approach_mcp_cases": text[MCP + "workshop_construction_server/approach_tests.rs"].count("#[test]"),
        "site_approach_mcp_cases": text[MCP + "workshop_construction_server/site_approach_tests.rs"].count("#[test]"),
        "production_handoff_mcp_cases": text[MCP + "workshop_construction_server/production_handoff_tests.rs"].count("#[test]"),
        "project_mcp_cases": text[MCP + "workshop_construction_server/project_tests.rs"].count("#[test]"),
        "project_template_mcp_cases": text[MCP + "workshop_construction_server/project_template_tests.rs"].count("#[test]"),
        "staged_config_cases": text[MCP + "workshop_production_config_tests.rs"].count("#[test]"),
        "staged_production_child_config_cases": text[MCP + "live_production_runtime/parent_config_tests.rs"].count("#[test]"),
        "staged_runtime_cases": text[MCP + "workshop_production_runtime_tests.rs"].count("#[test]"),
        "staged_server_cases": text[MCP + "workshop_production_server_tests.rs"].count("#[test]"),
        "gameplay_cli_python_cases": len(re.findall(r"^    def test_", text["tests/stdio/gameplay_cli.py"], re.MULTILINE)),
        "clock_mcp_config_cases": text[MCP + "workshop_construction_server/clock_config_tests.rs"].count("#[test]"),
        "clock_mcp_presentation_cases": text[MCP + "workshop_construction_server/clock_presentation_tests.rs"].count("#[test]"),
        "clock_python_stdio_cases": len(re.findall(r"^    def test_", text["tests/stdio/workshop_clock.py"], re.MULTILINE)),
        "tree_material_mcp_unit_cases": text[MCP + "workshop_construction_server/tree_material_tests.rs"].count("#[test]"),
        "rust_stdio_cases": text["crates/dfmcp-mcp/tests/workshop_construction_stdio.rs"].count("#[test]"),
        "python_stdio_cases": len(re.findall(r"^    def test_", text["tests/stdio/workshop.py"], re.MULTILINE)),
        "tree_material_python_stdio_cases": len(re.findall(r"^    def test_", text["tests/stdio/workshop_tree_material.py"], re.MULTILINE)),
        "python_inventory_cases": len(re.findall(r"^    def test_", text["scripts/test_workshop_source_inventory.py"], re.MULTILINE)),
        "native_scenarios": len(re.findall(r'run\("[^"]+",', text["tests/native/workshop/handler.cpp"])),
        "compiled_mutants": len(mutants),
    }
    if any(contract["focused_test_contract"][key] != value for key, value in actual_counts.items()):
        raise ValueError(f"workshop exact registered test count differs: {actual_counts}")
    expected_approach = {
        "policy": "observed-material-to-workshop-outer-perimeter/1",
        "path_policy": "material-rooted-bfs-steps-then-stable-tile-index/1",
        "maximum_tiles": 4096,
        "maximum_protected_cuboids": 32,
        "maximum_route_steps": 4095,
        "maximum_cumulative_work": 20000000,
        "map_and_workshop_generations_independent": True,
        "shared_paused_frontier_required": True,
        "shared_footprint_and_material_fields_joined": True,
        "whole_future_footprint_excluded": True,
        "target": "one of twelve cardinal outside construction stances",
        "unknown_or_unsafe_tiles_traversable": False,
        "complete_path_and_source_witnesses": True,
        "caller_control_errors_preserved": True,
        "native_hauling_or_worker_assignment_proven": False,
        "native_write_authority_granted": False,
    }
    if contract.get("approach_adapter") != expected_approach:
        raise ValueError("Workshop observed approach contract differs")
    expected_approach_consumer = {
        "configuration_schemas": [
            "dfmcp.workshop-site-approach-mcp-development/1",
            "dfmcp.workshop-tree-material-pair-approach-mcp-development/1",
            "dfmcp.workshop-project-tree-material-pair-approach-mcp-development/1",
        ],
        "opt_in": "DFMCP_ALLOW_UNADMITTED_WORKSHOP_APPROACH=1",
        "credential": "DFMCP_MAP_TOKEN",
        "fields": ["map_generation", "region_origin", "region_size", "max_route_steps", "max_model_work"],
        "same_pinned_workshop_endpoint": True,
        "extra_prepaid_byte_work": 37748736,
        "maximum_observed_entities": 4096,
        "maximum_native_pairs": 128,
        "maximum_complete_report_bytes": 32768,
        "maximum_path_preview_vertices": 256,
        "complete_path_verified_and_witnessed": True,
        "preview_completeness_explicit": True,
        "map_workshop_map_equal_paused_endpoint_bracket": True,
        "bracket_required_for_negative_result": True,
        "explicit_plan_rechecks_exact_pair": True,
        "tree_plan_rechecks_selected_material_domain": True,
        "native_prepare_requires_successful_fresh_bracket": True,
        "original_key_binds_journal_and_normalized_host_policy": True,
        "legacy_original_keys_preserved": True,
        "recovery_replaces_approach_policy": False,
        "recovery_rescans_or_contacts_map": False,
        "decoded_error_ticks_retained": True,
        "atomic_snapshot_or_continuous_stability_proven": False,
        "native_hauling_or_assignment_proven": False,
        "native_write_authority_granted": False,
        "production_admitted": False,
    }
    if contract.get("approach_consumer") != expected_approach_consumer:
        raise ValueError("Workshop approach MCP consumer contract differs")
    expected_site_search = {
        "configuration_schema": "dfmcp.workshop-site-search-mcp-development/1",
        "report_schema": "dfmcp.workshop-site-search/1",
        "maximum_centers": 64,
        "domain": "operator center plus positive center_extent; complete footprints inside pinned map and host scope",
        "candidate_order": "z_then_y_then_x",
        "material": "one operator-pinned log; no Tree donor search",
        "native_search_methods": [
            "Handshake",
            "ReadWorkshop"
        ],
        "native_connections_per_search": 1,
        "complete_allowance": "(center_count + 2) MiB prepaid before native contact",
        "default_request_bytes": 134217728,
        "shrinking_deadline_and_allowance": True,
        "source_frontier": [
            "fortress",
            "software",
            "generation",
            "map_dimensions",
            "paused_tick",
            "intervention_sequence",
            "next_building_id",
            "next_job_id",
            "building_count",
            "zone_count",
            "native_retention_summary"
        ],
        "selected_confirmation": "exact complete capture repeated on the same connection",
        "host_qualification": [
            "scope",
            "protected footprints and material",
            "eligible carpenter inside scope"
        ],
        "full_negative": "no_eligible_site_observed within the exact configured domain and pinned material only",
        "plan_kind": "carpenters",
        "plan_and_native_prepare_revalidation_unchanged": True,
        "recovery_selection": "retained immutable original, within the configured domain and pinned material",
        "recovery_rediscovery": False,
        "search_prepares_or_dispatches_game_mutation": False,
        "native_protocols_unchanged": True,
        "public_tools_added": False,
        "production_admitted": False
    }
    if contract.get("site_search_consumer") != expected_site_search:
        raise ValueError("Workshop bounded site-search contract differs")
    expected_tree_site_search = {
        "configuration_schema": "dfmcp.workshop-tree-material-site-search-mcp-development/1",
        "project_configuration_schema": "dfmcp.workshop-project-tree-material-site-search-mcp-development/1",
        "donor_policy": "same exact acknowledged Tree original and independent source pins as fixed-center import",
        "maximum_centers": 64,
        "maximum_materials_per_search": 1,
        "domain_handle_api": "WorkshopMaterialDiscovery::for_site_search",
        "candidate_material_join_api": "WorkshopMaterialDiscovery::qualify_material",
        "candidate_join": "every candidate and repeated winner must match the fresh Tree item identity and paused source tick",
        "candidate_join_bytes": 16384,
        "candidate_join_within_prepaid_read_allowance": True,
        "host_offer_filter": "at least one configured center permits the exact log outside its footprint",
        "search_before_original": ["Control opening", "Observe", "Tree material Plan"],
        "plan_kind": "carpenters_from_tree_supply",
        "negative_result": "selected log and bounded center domain only; retain other offers; no original or preparation",
        "all_tree_materials_examined": False,
        "default_request_bytes": 268435456,
        "default_with_clock_bytes": 402653184,
        "selection_latch": "confirmed complete Workshop capture in the ordinary immutable original",
        "recovery_rediscovery": False,
        "parent_activation_requires_exact_typed_tree_handoff": True,
        "parent_domain_policy_identity_preserved": True,
        "separate_review_and_commit_required": True,
        "native_protocols_unchanged": True,
        "public_tools_added": False,
        "production_admitted": False
    }
    if contract.get("tree_material_site_search_consumer") != expected_tree_site_search:
        raise ValueError("Workshop Tree-material site-search composition contract differs")
    expected_tree_pair_search = {'configuration_schema': 'dfmcp.workshop-tree-material-pair-search-mcp-development/1',
     'project_configuration_schema': 'dfmcp.workshop-project-tree-material-pair-search-mcp-development/1',
     'report_schema': 'dfmcp.workshop-material-site-search/1',
     'maximum_centers': 64,
     'maximum_materials': 64,
     'maximum_pairs': 128,
     'candidate_order': 'z_then_y_then_x_then_item_id',
     'material_inventory': 'all exact fresh Tree offers, strictly increasing IDs; no truncated prefix',
     'complete_allowance': '(pair_count + 2) MiB prepaid before Workshop contact',
     'default_request_bytes': 536870912,
     'automatic_discovery': ['Control opening', 'Observe'],
     'explicit_plan_material': 'only the selected opaque Tree material handle; no replacement log',
     'candidate_join': 'every candidate and repeated winner joins the exact Tree item at the same paused source '
                       'frontier',
     'winner_confirmation': 'independent exact complete capture; drift aborts without replacement',
     'all_tree_materials_examined': 'complete pair coverage and exact full fresh offer inventory equality',
     'complete_negative': 'complete pair coverage, no winner and no unknown footprint, material or worker-census '
                          'evidence',
     'unknown_readiness_is_negative': False,
     'post_capture_authority': 'remaining wall budget and Observe grant rechecked at every decoded tick',
     'plan_kind': 'carpenters_from_tree_supply',
     'recovery_rediscovery': False,
     'native_protocols_unchanged': True,
     'public_tools_added': False,
     'production_admitted': False}
    if contract.get("tree_material_pair_search_consumer") != expected_tree_pair_search:
        raise ValueError("Workshop joint material/site search contract differs")
    for path, tokens in {
        MCP + "workshop_construction_server/site_search.rs": [
            "letjoin=work.current(16*1024)?;", "join.authorize(Capability::Observe,RiskTier::ReadOnly,&[],None)?;", "qualify(&capture,&join)?;"
        ],
        MCP + "workshop_construction_server/material_selection.rs": [
            "donor.qualify_site_capture(capture,current)", "returnOk(false);"
        ],
        MCP + "workshop_construction_server/tree_material.rs": [
            "WorkshopMaterialDiscovery::for_site_search(",
            "discovery.qualify_material(offer.handle(),capture,current)?;",
            "host_material_candidate(", "\"all_tree_materials_examined\""
        ],
        MCP + "workshop_construction_server/runtime.rs": [
            "site_search::TREE_SCHEMA", "site_search::PROJECT_TREE_SCHEMA", "384*1024*1024",
            "site_search::TREE_PAIR_SCHEMA", "site_search::PROJECT_TREE_PAIR_SCHEMA", "512*1024*1024"
        ]
    }.items():
        if any(token not in compact[path] for token in tokens):
            raise ValueError("Workshop joined material/domain, negative result or bounded budget guard missing")
    search = compact[MCP + "workshop_construction_server/site_search.rs"]
    if any(token in search for token in ("source.prepare(", "source.commit(", "source.cancel(", "source.progress(")):
        raise ValueError("Workshop site search may only read native candidate captures")
    for token in ("constMAX_CENTERS:u32=64;", "constMAX_MATERIALS:usize=64;", "constMAX_PAIRS:u32=128;",
                  "domain.pair_allowance(items,work)?",
                  "work.reserve(allowance.checked_add(config.approach_work_bytes()).ok_or_else(exhausted)?,)?",
                  "scan_with_sources(", "source.fence();",
                  "confirmed!=capture", "source.native_summary()!=summary", "same_frontier(anchor,&capture)",
                  "work.advance_authorization_tick(capture.tick());"):
        if token not in search:
            raise ValueError("Workshop site-search source, budget or exact confirmation boundary missing")
    expected_staged = {
        "profile": ["serve-gameplay-dev", "workshop-production"],
        "configuration_schema": "dfmcp.workshop-production-development/1",
        "recovery_schema": "dfmcp.workshop-production-recovery/1",
        "owner": "workshop_production_runtime::Runtime",
        "stages": ["workshop", "transition", "production"],
        "public_tools_added": False,
        "native_protocols_unchanged": True,
        "production_admitted": False,
        "one_session": True,
        "monotone_parent_request_ids": True,
        "all_operator_configurations_checked_before_initial_owner_open": True,
        "empty_production_custody_opened_before_workshop": True,
        "exact_completed_handoff_required": True,
        "configured_workshop_clock_must_be_settled": True,
        "transition_entry": "Runtime::begin_production",
        "transition_request": {"kind": "begin_production"},
        "handoff_native_calls": 0,
        "construction_writer_released_before_import": True,
        "donor_import_mode": "offline",
        "transition_reinitializes_native_custody": False,
        "transition_failure_retains_stage_and_handoff": True,
        "transition_retry": "read-only import of the same retained original",
        "transition_prepaid_work_bytes": 1342177280,
        "construction_clock_and_production_reviews_separate": True,
        "authority_tick_floor_distinct_from_canonical_anchor": True,
        "cached_handoff_verification_is_historical": True,
        "fresh_workshop_prerequisite_before_production_effect": True,
        "cross_stage_canonical_continuity": "unknown",
        "current_workshop_completion_proven_by_handoff": False,
        "complete_cross_stage_goal_proven": False,
        "automatic_redispatch": False,
        "parent_journal": False,
        "external_checkpoint_required": True,
        "recovery_references": ["parent", "workshop", "production", "production_handoff"],
    }
    if contract.get("staged_production_consumer") != expected_staged:
        raise ValueError("staged Workshop/production ownership or recovery contract differs")
    staged = compact[MCP + "workshop_production_runtime.rs"]
    attach = compact[MCP + "live_production_runtime/workshop_parent.rs"]
    parent_config = compact[MCP + "workshop_production_config.rs"]
    if any(token not in staged for token in (
        "production::Runtime::open_for_parent(", "workshop::Runtime::open_for_parent(",
        "pub(crate)fnbegin_production(", "self.stage=Stage::Transition;",
        "drop(self.workshop.take());", "self.production.attach_parent_workshop(",
        "self.stage=Stage::Production;", "self.issued=Some((self.stage,c.clone()));",
        "\"cross_stage_canonical_continuity\":\"unknown\"",
        "\"parent_journal\":false", "\"external_checkpoint_required\":true",
    )):
        raise ValueError("staged parent owner or caller-held recovery wiring missing")
    if any(token not in attach for token in (
        "config.parent_configuration_digest()", "config.require_parent_workshop(",
        "selected.acknowledged!=handoff.pin()", "SharedWorkshop::open(",
        "self.retain_parent_authority_floor(handoff.authority_tick_floor());",
        "self.workshop=Some(workshop);",
    )):
        raise ValueError("staged production attachment lost exact original custody")
    if any(token in attach for token in (
        ".open_control(", "open_private_", ".prepare_next(", ".commit(", ".plan_run(",
    )):
        raise ValueError("staged attachment cannot initialize or dispatch native work")
    if any(token not in parent_config for token in (
        "DFMCP_ALLOW_UNADMITTED_WORKSHOP_PRODUCTION", "current.digest()!=pinned",
        "disjoint_directories(&directories)", "self.recovery",
        "ProductionConfig::from_parent_environment(",
    )):
        raise ValueError("staged operator union or exact configuration guard missing")
    staged_server = text[MCP + "workshop_production_server.rs"]
    handlers = re.findall(r"pub fn (fortress_\w+)\(", staged_server)
    if len(handlers) != len(TOOLS) or set(handlers) != set(TOOLS):
        raise ValueError("staged parent must register the same eleven public handlers")
    if "\"workshop-production\"" not in text["crates/dwarf-fortress-mcp/src/main.rs"]:
        raise ValueError("staged parent startup profile is not wired into the CLI")
    expected_project_parent_seam = {
        "module": "workshop_construction_server::runtime::project",
        "handoff_schema": "dfmcp.workshop-project-handoff/1",
        "handoff_max_bytes": 32768,
        "parent_configuration_guard_required": True,
        "standalone_environment_isolation_unchanged": True,
        "original_project_deadline_renewed": False,
        "query_and_clock_safety_host_expiry_preserved": True,
        "parent_budget_only_narrows": True,
        "handoff_fresh_complete_required": True,
        "handoff_replays_full_original_and_ack_history": True,
        "decoded_source_floors_retained_before_later_refusal": True,
        "source_manifest_rechecked_after_progress": True,
        "configured_clock": "typed settled handoff with no unresolved history, live preparation or advancement fence",
        "recovery_pins": "exact parent Workshop ACK journal_id/head/frames and clock journal_id/head before child open",
        "recovery_frontier": "maximum with verified child descendants; sticky source and clock fences are never cleared",
        "import_requirement": "persist parent transition, release Workshop owner, reopen exact donor Offline and independently refresh before production effects",
        "handoff_grants_mutation_authority": False,
        "native_protocols_unchanged": True,
        "public_tools_added": False,
    }
    if contract.get("project_parent_seam") != expected_project_parent_seam:
        raise ValueError("Workshop project parent seam contract differs")
    expected_template = {
        "schema": "dfmcp.workshop-project-tree-material-mcp-development/1",
        "module": "workshop_construction_server::runtime::project_template",
        "standalone_schema_accepted": False, "item_id_or_preexisting_donor_selector": False,
        "pending_template_can_open_child": False,
        "source_scope_clock_and_deadline_preflight_before_tree": True,
        "parent_child_and_clock_initialization_policy_must_match": True,
        "activation_requires_exact_typed_tree_handoff": True,
        "activation_changes_original_policy_identity": False,
        "independent_offline_origin_verification_before_native_contact": True,
        "carried_tick_sequence_item_floors_seeded_before_native_contact": True,
        "parent_injected_donor_connection_or_progress_failure_stickily_fences": True,
        "workshop_material_qualification_and_selection_latch_unchanged": True,
        "original_tree_descriptor_is_current_supply_or_permission": False,
        "bounded_tree_root_selection": {
            "tree_configuration_schema": "dfmcp.tree-harvest-search-mcp-development/1",
            "maximum_roots": 32,
            "domain_fields": ["root", "root_extent"],
            "domain_retained_before_tree_open": True,
            "activation_checkpoint": "parent acknowledged Tree checkpoint",
            "handoff_match_fields": [
                "selected_root", "acknowledged.journal_id", "acknowledged.head",
                "acknowledged.frames", "original.key", "original.plan_digest",
                "original.deadline_tick",
            ],
            "requires_dispatched_resolved_original": True,
            "recovery_selector": "selected_root",
            "recovery_requires_same_selected_root": True,
            "recovery_reselects": False,
            "workshop_center_forms": ["fixed", "bounded_search"],
            "activation_expands_authority": False,
            "fixed_root_behavior_preserved": True,
        },
    }
    if contract.get("project_tree_material_template") != expected_template:
        raise ValueError("deferred project Tree material template contract differs")
    project = compact[MCP + "workshop_construction_server/project.rs"]
    if project.count("self.project_checkpoint(&mutwork,&key,digest)?") != 2:
        raise ValueError("Workshop project handoff requires both complete custody verification brackets")
    if project.count("self.project_clock_settled(&mutwork)?") != 2:
        raise ValueError("Workshop project handoff requires both settled-clock checks")
    progress = project.index("letprogress=source.progress(")
    manifest = project.index("letmanifest=source.manifest();", progress)
    generation = project.index("self.project.high_generation=self.project.high_generation.max(manifest.generation);", manifest)
    fence = project.index("source.fence();", manifest)
    floor = project.index("self.authority_tick=self.authority_tick.max(progress.tick());", fence)
    refusal = project.index("ifsource_changed", floor)
    if not progress < manifest < generation < fence < floor < refusal:
        raise ValueError("Workshop project handoff must consume decoded source frontiers before later refusal")
    expected_handoff = {
        "api": "workshop_construction_server::runtime::Runtime::production_handoff",
        "schema": "dfmcp.workshop-production-handoff/1",
        "query_mode": "production_handoff",
        "query_default": "inspect",
        "modes": [
            "control",
            "recover",
            "offline"
        ],
        "original": "one resolved continuous original Placed Carpenter receipt with a retained Complete observation",
        "historical_completion_required": True,
        "exact_independent_ack_required": True,
        "custody_reverified_after_clock_inspection": True,
        "configured_clock_must_be": "verified, settled, without unresolved history, live preparation or advancement fence",
        "recovered_clock_floor": "maximum of every retained Run plan and native receipt tick, preserved before target binding and later refusal",
        "descriptor_max_bytes": 16384,
        "descriptor_binds": [
            "private directory",
            "exact Workshop source binding",
            "independent ACK",
            "original key and plan digest",
            "Placed receipt",
            "original building and material IDs",
            "historical completion tick and witness",
            "settled clock identity"
        ],
        "moving_authority_tick_floor_in_digest": False,
        "current_completion_proven": False,
        "current_pause_proven": False,
        "production_ready": False,
        "mutation_authority": False,
        "native_calls": 0,
        "native_credentials_read": False,
        "donor_writes": False,
        "creates_production_session": False,
        "closes_workshop_session": False,
        "import_requirement": "release the Workshop owner, reopen exact donor custody Offline and freshly qualify original completion before every production effect",
        "native_protocols_unchanged": True,
        "public_tools_added": False
    }
    if contract.get("production_handoff_consumer") != expected_handoff:
        raise ValueError("Workshop production handoff contract differs")
    handoff = compact[MCP + "workshop_construction_server/production_handoff.rs"]
    if any(token in handoff for token in
           ("source.prepare(", "source.commit(", "source.cancel(", "source.progress(",
            "self.journal.sample(", ".acknowledge(", "open_private_")):
        raise ValueError("Workshop production handoff cannot contact native sources or repair custody")
    expected_production_origin = {
        "api": "workshop_construction::production_origin",
        "origin": "exact original Placed receipt and independently acknowledged private Offline Workshop custody",
        "historical_completion_required": False,
        "fresh_complete_required": True,
        "donor_reverified_around_native_reads": True,
        "donor_writes": False,
        "native_methods_added": False,
        "public_tools_added": False,
        "canonical_world_fact": False,
        "original_descriptor_immutable": True,
        "owner_cloneable": False,
        "consumed_floors": ["tick", "native_generation", "next_building_id", "sticky_fence"],
        "recovery_floor_custody": "externally retained by the importing host; not a local durable acknowledgement of fresh reads",
        "connection_failure": "host invokes one-way fence before any future qualification",
        "decoded_manifest_consumed_before_refresh_preconditions": True,
        "read_reservations_bytes": {"import": 100663296, "verify": 25165824, "refresh": 67108864},
        "association_max_bytes": 65536,
        "association_create_authority": ["Query", "Plan"],
        "association_reopen_mode": "Offline",
        "combined_host_integration": "tracked separately from this embedding API",
        "manager_material_or_causal_production_proof": False,
    }
    if contract.get("production_origin_adapter") != expected_production_origin:
        raise ValueError("Workshop production origin adapter contract differs")
    if any(token in compact[ADAPTER + "production_origin.rs"] for token in
           ("source.prepare(", "source.commit(", "source.cancel(", "journal.sample(")):
        raise ValueError("Workshop production importer cannot mutate or advance donor custody")
    expected_tree_material_adapter = {
        "source_profile": "tree_harvest/1.21",
        "origin": "exact original designation and independently acknowledged private Offline custody",
        "donor_writes": False,
        "arbitrary_native_item_selector": False,
        "maximum_offers": 64,
        "complete_supply_required": True,
        "origin_goal_completion_required": False,
        "original_deadline_renewed": False,
        "causal_provenance_known": False,
        "handle_binding": ["original custody", "complete fresh Tree progress", "session", "workshop center", "item"],
        "independent_workshop_qualification": ["fortress", "map dimensions", "same paused game tick", "selected log position and material", "workshop eligibility"],
        "generations_independently_pinned": True,
        "selection_latch": "original Workshop Intent capture",
        "recovery_rediscovery": False,
    }
    if contract.get("tree_material_adapter") != expected_tree_material_adapter:
        raise ValueError("Tree material adapter contract differs")
    expected_site_material_adapter = {
        "discovery_api": "WorkshopMaterialDiscovery::for_site_search",
        "candidate_join_api": "WorkshopMaterialDiscovery::qualify_material",
        "winning_join_api": "WorkshopMaterialDiscovery::qualify",
        "maximum_centers": 64,
        "center_domain": "positive checked extents; all 3x3 footprints fit the pinned map",
        "handle_binding": [
            "exact original custody",
            "canonical fresh Tree supply",
            "session",
            "complete center domain",
            "item"
        ],
        "distinct_search_digest_domain": True,
        "fixed_center_handle_identity_preserved": True,
        "candidate_join": [
            "exact selected item",
            "fortress",
            "map dimensions",
            "same paused game tick",
            "visible ground WOOD",
            "position",
            "material",
            "material index",
            "eligible item flags"
        ],
        "candidate_site_blockers_allowed": True,
        "winner_requires_complete_workshop_eligibility": True,
        "generations_independently_pinned": True,
        "native_write_authority_granted": False
    }
    if contract.get("tree_material_site_search_adapter") != expected_site_material_adapter:
        raise ValueError("Tree material site-search adapter contract differs")
    expected_tree_material_consumer = {
        "schema": "dfmcp.workshop-tree-material-mcp-development/1",
        "opt_in": "DFMCP_ALLOW_UNADMITTED_WORKSHOP_TREE_MATERIAL=1",
        "read_credential": "DFMCP_TREE_HARVEST_TOKEN",
        "operator_item_id": False,
        "donor_config_fields": ["directory", "endpoint", "generation", "root", "scope", "read_scope", "acknowledged"],
        "read_scope": "complete loaded map",
        "donor_mode": "offline exclusive private custody",
        "donor_reverified_around_native_reads": True,
        "original_tree_mutation_authority": False,
        "native_protocols_unchanged": True,
        "plan_kind": "carpenters_from_tree_supply",
        "plan_fields": ["kind", "expected_observation", "material"],
        "handle_prefix": "tree-workshop-material:",
        "maximum_offers": 64,
        "default_request_bytes": 268435456,
        "legacy_default_request_bytes": 134217728,
        "host_selection_allowed": "operator scope, protected regions and footprint only; no native eligibility claim",
        "consumed_authority_tick_survives_failure": True,
        "donor_released_after": "immutable Workshop Intent and native preparation",
        "recovery_material_source": "original Workshop Intent capture only",
        "recovery_tree_files_opened": False,
        "recovery_tree_credential_read": False,
        "recovery_tree_native_calls": False,
        "harvest_goal_completion_proven": False,
        "causal_provenance_known": False,
    }
    if contract.get("tree_material_consumer") != expected_tree_material_consumer:
        raise ValueError("Tree material MCP consumer contract differs")
    expected_review_budget = {
        "bead": "dfmcp-reality-wiring-proof-4bf.14.3",
        "default_wall_millis": 60000, "maximum_wall_millis": 60000,
        "connection_deadline_renewal": False,
        "pre_dispatch_expiry": "reject before durable dispatch; consume local permission; retain original preparation custody for reconciliation",
        "after_dispatch_failure": "indeterminate original effect; no automatic retry",
    }
    if contract.get("prepared_review_budget") != expected_review_budget:
        raise ValueError("prepared review budget contract differs")
    if "unwrap_or(60000)" not in text["crates/dfmcp-mcp/src/workshop_construction_server.rs"]:
        raise ValueError("prepared review default differs")
    if journal.index("ifletErr(e)=self.fresh(source,&entry.plan,&mutwork,guard)") >= dispatch:
        raise ValueError("fresh read must precede durable dispatch")
    return {"status": "passed_static_only", "source_sha256": hashes, "rust_executed": False,
            "sdk_or_game_executed": False, "production_admitted": False}


if __name__ == "__main__":
    print(json.dumps(check(), sort_keys=True, indent=2))
