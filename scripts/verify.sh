#!/usr/bin/env bash
set -Eeuo pipefail
export PYTHONDONTWRITEBYTECODE=1
export CARGO_NET_OFFLINE=true

ROOT="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"
# Explicit py_compile writes caches even with PYTHONDONTWRITEBYTECODE set.
export PYTHONPYCACHEPREFIX="$ROOT/target/python-cache"

if [[ -t 1 ]]; then
  BLUE='\033[1;34m'; GREEN='\033[1;32m'; YELLOW='\033[1;33m'; RED='\033[1;31m'; RESET='\033[0m'
else
  BLUE=''; GREEN=''; YELLOW=''; RED=''; RESET=''
fi

info() { printf '%b==>%b %s\n' "$BLUE" "$RESET" "$*"; }
ok() { printf '%bOK%b  %s\n' "$GREEN" "$RESET" "$*"; }
warn() { printf '%bWARN%b %s\n' "$YELLOW" "$RESET" "$*"; }
die() { printf '%bERROR%b %s\n' "$RED" "$RESET" "$*" >&2; exit 1; }

command -v python3 >/dev/null 2>&1 || die "python3 is required"
[[ -f architecture/live_admission_ticket_v2.json ]] || die "Protocol-bound V2 admission ticket contract is missing"
[[ -f architecture/local_qualification_receipt_v1.json ]] || die "Local qualification receipt contract is missing"
[[ -f architecture/release_source_custody_v1.json ]] || die "Release source custody contract is missing"
[[ -f architecture/implementation_status_v1.json ]] || die "Implementation-status contract is missing"
[[ -f crates/dfmcp-mcp/src/admission.rs ]] || die "Rust live admission boundary is missing"
[[ -f crates/dwarf-fortress-mcp/tests/live_admission.rs ]] || die "Binary live admission tests are missing"

info "Rejecting corrupted source, symlinks, local-path placeholders, and probe debris"
python3 scripts/check_repository_integrity.py
ok "Repository integrity"

info "Validating HEAD-exact, source-stable local qualification receipts"
python3 scripts/check_local_qualification_receipt.py
ok "Local qualification receipt"

info "Validating machine-checked implementation and evidence status"
python3 scripts/check_implementation_status.py
ok "Implementation status"

info "Validating tracked-source custody through server artifact qualification"
python3 scripts/check_release_source_custody.py
ok "Release source custody"

info "Validating deterministic clean-commit source bundles"
python3 scripts/check_source_bundle.py
ok "Source bundle contract"

info "Validating repository contracts"
python3 scripts/validate_repo.py
python3 scripts/check_workshop_construction.py
python3 scripts/check_tree_harvest.py
python3 scripts/check_manager_appointment.py
python3 scripts/check_manager_v1_23.py
ok "Repository contracts"

info "Validating the agent operating-model contract"
python3 scripts/check_agent_contract.py
ok "Agent operating-model contract"

info "Validating the authenticated protocol-1.0 read-only DFHack bridge"
python3 scripts/check_dfhack_bridge.py
ok "DFHack protocol-1.0 bridge contract"

info "Validating isolated protocol-1.1 announcement reads"
python3 scripts/check_live_announcements.py
ok "Protocol-1.1 announcement contract"

info "Validating native bridge authentication ordering"
python3 scripts/check_bridge_auth_order.py
ok "Bridge authentication ordering"

info "Validating the authenticated live MCP mode"
python3 scripts/check_live_mcp.py
ok "Live MCP contract"

info "Validating the compiled authenticated live-read stack"
python3 scripts/check_live_read_stack.py
ok "Compiled live-read stack contract"

info "Validating the R2-R5 probe, scanner, journal, and evidence contract"
python3 scripts/check_live_acceptance_contract.py
ok "Live-read acceptance contract"

info "Validating the agent-facing live capture plan"
python3 scripts/check_live_capture_plan.py
ok "Live capture plan"

info "Validating exact compatibility promotion"
python3 scripts/check_live_compatibility_registry.py
ok "Exact compatibility promotion"

info "Validating registry-generation-bound compatibility resolution"
python3 scripts/check_live_compatibility_resolution.py
ok "Exact compatibility resolution"

info "Validating owner-private monotonic registry custody"
python3 scripts/check_live_compatibility_floor.py
ok "Live compatibility floor"

info "Validating authority-free live-admission diagnosis"
python3 scripts/check_live_admission_doctor.py
ok "Live admission doctor"

info "Validating protocol-, source-, floor-, receipt-, ticket-, and descriptor-bound live execution"
python3 scripts/check_live_server_artifact.py
ok "Live server artifact admission"

info "Enforcing closed dependency universe"
python3 scripts/check_dependency_policy.py
ok "Dependency policy"

info "Checking bead-graph coverage"
python3 scripts/check_bead_coverage.py
ok "Bead coverage"

info "Running Python contract tests"
python3 scripts/test_repository_integrity.py
python3 scripts/test_validate_repo_rust.py
python3 scripts/test_dfhack_bridge_contract.py
python3 scripts/test_live_mcp.py
python3 scripts/test_read_stable_repository_file.py
python3 scripts/test_read_stable_repository_file_loader.py
python3 scripts/test_source_bundle.py
python3 scripts/test_source_bundle_output_location.py
python3 scripts/test_local_qualification_receipt.py
python3 scripts/test_implementation_status.py
python3 scripts/test_release_source_custody.py
python3 scripts/test_live_announcement_contract.py
python3 scripts/test_announcement_source_custody.py
python3 scripts/test_live_mcp_v1_1.py
python3 scripts/test_live_announcement_acceptance.py
python3 scripts/test_live_announcement_evidence_journal.py
python3 scripts/test_dfhack_plugin_receipt_v1_1.py
python3 scripts/test_live_read_acceptance.py
python3 scripts/test_live_read_evidence_journal.py
python3 scripts/test_scan_live_read_secrets.py
python3 scripts/test_live_read_capture_guidance.py
python3 scripts/test_live_compatibility_registry.py
python3 scripts/test_live_compatibility_resolution.py
python3 scripts/test_live_compatibility_floor.py
python3 scripts/test_doctor_live_admission.py
python3 scripts/test_qualify_live_server_binary.py
python3 scripts/test_live_server_binary_receipt.py
python3 scripts/test_admitted_live_launcher.py
python3 scripts/test_live_admission_ticket.py
python3 scripts/test_workshop_source_inventory.py
python3 scripts/test_workshop_native.py --mutations
python3 scripts/test_tree_harvest_source_inventory.py
python3 scripts/test_manager_source_inventory.py
python3 scripts/test_manager_native.py --mutations
python3 scripts/test_manager_v1_23_source_inventory.py
python3 scripts/test_manager_v1_23_native.py --mutations
python3 scripts/test_tree_harvest_native.py --mutations
python3 scripts/test_job_suspension_native.py --ubsan
for job_mutant in witness idempotency eligibility job-list job-policy; do
  python3 scripts/test_job_suspension_native.py --ubsan --mutant "$job_mutant"
done
python3 scripts/test_job_control_sdk_guard.py
ok "Python contract tests"

info "Running read-only excavation and blueprint goal regressions"
PYTHONPATH=scripts python3 -m unittest \
  test_excavation_observer test_track_excavation \
  test_excavation_blueprint test_track_excavation_blueprint -v
ok "Excavation and blueprint goal regressions"

info "Running versioned room handoff and durable execution regressions"
PYTHONPATH=scripts python3 -W error -m unittest \
  test_room_route_handoff test_room_route_workflow test_room_route_delivery \
  test_room_route_frontier test_room_route_batch test_room_route_sequenced_batch -v
ok "Room handoff and durable execution regressions"

info "Running read-only native Tree discovery regressions"
PYTHONPATH=scripts python3 -W error -m unittest \
  test_tree_harvest_capture test_locate_tree_harvest -v
ok "Native Tree discovery regressions"

info "Checking script syntax"
python3 -m py_compile \
  scripts/announcement_source_custody.py \
  scripts/test_announcement_source_custody.py \
  scripts/validate_repo.py \
  scripts/test_validate_repo_rust.py \
  scripts/test_dfhack_bridge_contract.py \
  scripts/test_live_mcp.py \
  scripts/read_stable_repository_file.py \
  scripts/check_repository_integrity.py \
  scripts/test_repository_integrity.py \
  scripts/test_read_stable_repository_file.py \
  scripts/test_read_stable_repository_file_loader.py \
  scripts/create_source_bundle.py \
  scripts/verify_source_bundle.py \
  scripts/check_source_bundle.py \
  scripts/test_source_bundle.py \
  scripts/test_source_bundle_output_location.py \
  scripts/write_local_qualification_receipt.py \
  scripts/check_local_qualification_receipt.py \
  scripts/test_local_qualification_receipt.py \
  scripts/check_implementation_status.py \
  scripts/test_implementation_status.py \
  scripts/check_release_source_custody.py \
  scripts/test_release_source_custody.py \
  scripts/check_agent_contract.py \
  scripts/check_dfhack_bridge.py \
  scripts/check_live_announcements.py \
  scripts/check_live_announcements_core.py \
  scripts/check_live_announcement_publication.py \
  scripts/check_live_announcement_bootstrap.py \
  scripts/test_live_announcement_contract.py \
  scripts/check_live_mcp_v1_1.py \
  scripts/test_live_mcp_v1_1.py \
  scripts/verify_live_announcement_acceptance.py \
  scripts/test_live_announcement_acceptance.py \
  scripts/live_announcement_evidence_journal.py \
  scripts/test_live_announcement_evidence_journal.py \
  scripts/issue_dfhack_plugin_receipt_v1_1.py \
  scripts/test_dfhack_plugin_receipt_v1_1.py \
  scripts/check_bridge_auth_order.py \
  scripts/check_live_mcp.py \
  scripts/check_live_read_stack.py \
  scripts/check_live_acceptance_contract.py \
  scripts/check_live_capture_plan.py \
  scripts/verify_live_read_acceptance.py \
  scripts/test_live_read_acceptance.py \
  scripts/live_read_evidence_journal.py \
  scripts/test_live_read_evidence_journal.py \
  scripts/scan_live_read_secrets.py \
  scripts/test_scan_live_read_secrets.py \
  scripts/live_read_capture_guidance.py \
  scripts/test_live_read_capture_guidance.py \
  scripts/promote_live_compatibility.py \
  scripts/check_live_compatibility_registry.py \
  scripts/test_live_compatibility_registry.py \
  scripts/resolve_live_compatibility.py \
  scripts/check_live_compatibility_resolution.py \
  scripts/test_live_compatibility_resolution.py \
  scripts/live_compatibility_floor.py \
  scripts/check_live_compatibility_floor.py \
  scripts/test_live_compatibility_floor.py \
  scripts/doctor_live_admission.py \
  scripts/check_live_admission_doctor.py \
  scripts/test_doctor_live_admission.py \
  scripts/verify_live_server_binary_receipt.py \
  scripts/test_qualify_live_server_binary.py \
  scripts/test_live_server_binary_receipt.py \
  scripts/serve_admitted_live.py \
  scripts/check_live_server_artifact.py \
  scripts/test_admitted_live_launcher.py \
  scripts/test_live_admission_ticket.py \
  scripts/check_dependency_policy.py
python3 -m py_compile scripts/check_workshop_construction.py scripts/test_workshop_source_inventory.py scripts/test_workshop_native.py tests/stdio/workshop.py tests/stdio/workshop_tree_material.py tests/stdio/workshop_clock.py
python3 -m py_compile scripts/check_tree_harvest.py scripts/test_tree_harvest_source_inventory.py scripts/test_tree_harvest_native.py tests/stdio/tree_harvest.py tests/stdio/tree_clock_runtime_peer.py
python3 -m py_compile scripts/check_manager_appointment.py scripts/test_manager_source_inventory.py scripts/test_manager_native.py scripts/check_manager_v1_23.py scripts/test_manager_v1_23_source_inventory.py scripts/test_manager_v1_23_native.py tests/stdio/manager_appointment.py
python3 -m py_compile scripts/test_job_suspension_native.py scripts/test_job_control_sdk_guard.py
python3 -m py_compile tests/stdio/combined_production.py tests/stdio/combined_workshop_runtime_peer.py tests/stdio/combined_stock_target_runtime_peer.py
bash -n \
  scripts/bootstrap_github_repo.sh \
  scripts/create_source_bundle.sh \
  scripts/qualify_dfhack_plugin.sh \
  scripts/qualify_dfhack_plugin_v1_1.sh \
  scripts/qualify_live_read.sh \
  scripts/qualify_live_announcements.sh \
  scripts/qualify_live_announcement_source.sh \
  scripts/qualify_live_server_binary.sh \
  scripts/qualify_local.sh \
  scripts/verify.sh
ok "Script syntax"

if ! command -v cargo >/dev/null 2>&1; then
  if [[ "${DFMCP_ALLOW_MISSING_RUST:-0}" == "1" ]]; then
    warn "Rust toolchain unavailable; static validation passed, Rust gates were explicitly skipped"
    exit 0
  fi
  die "latest nightly cargo is required (set DFMCP_ALLOW_MISSING_RUST=1 only for non-release static checks)"
fi

info "Checking Rust formatting"
cargo fmt --all -- --check
ok "Rust formatting"

info "Running Clippy with warnings denied"
cargo clippy --locked --workspace --all-targets --all-features -- -D warnings
ok "Clippy"

info "Running workspace tests"
cargo test --locked --workspace --all-targets --all-features
ok "Workspace tests"

info "Running release-mode workspace tests"
cargo test --locked --release --workspace --all-targets --all-features
ok "Release workspace tests"

info "Building warning-free API documentation"
RUSTDOCFLAGS="-D warnings" cargo doc --locked --workspace --all-features --no-deps
ok "API documentation"

info "Running executable contract checks"
cargo run --locked --quiet --bin dwarf-fortress-mcp -- contract >/dev/null
cargo run --locked --quiet --bin dwarf-fortress-mcp -- doctor >/dev/null
cargo run --locked --quiet --bin dwarf-fortress-mcp -- demo >/dev/null
cargo run --locked --quiet --bin dfmcp-live-probe -- help >/dev/null
cargo run --locked --quiet --bin dfmcp-live-announcement-probe -- help >/dev/null
ok "Executable contract checks"

printf '%bAll verification gates passed.%b\n' "$GREEN" "$RESET"
