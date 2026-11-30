//! Closed, read-only site discovery before an immutable Workshop original exists.
//! Every candidate and its confirmation share one paused native source frontier.
use super::{
    CONNECT_BYTES, Config, ErrorCode, Work, WorkshopCapture, WorkshopMode, WorkshopSelection,
    WorkshopSource, area, cuboids_intersect, denied, error, exhausted, invalid,
};
use dfmcp_adapter::workshop_construction::rpc::WorkshopManifest;
use dfmcp_core::{MapCoord, MapCuboid, OperationContext, Result};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::time::Duration;

pub(super) const SCHEMA: &str = "dfmcp.workshop-site-search-mcp-development/1";
pub(super) const TREE_SCHEMA: &str = "dfmcp.workshop-tree-material-site-search-mcp-development/1";
pub(super) const PROJECT_TREE_SCHEMA: &str =
    "dfmcp.workshop-project-tree-material-site-search-mcp-development/1";
const MAX_CENTERS: u32 = 64;

#[derive(Clone, Debug)]
pub(super) struct Domain {
    origin: [u32; 3],
    extent: [u32; 3],
    last: [u32; 3],
    count: u32,
}
impl Domain {
    pub(super) fn new(
        origin: [u32; 3],
        extent: [u32; 3],
        dimensions: [u32; 3],
        scope: MapCuboid,
    ) -> Result<Self> {
        let count = extent
            .iter()
            .try_fold(1u32, |total, n| total.checked_mul(*n))
            .filter(|n| (1..=MAX_CENTERS).contains(n))
            .ok_or_else(|| {
                invalid("workshop site search requires 1..64 positive center combinations")
            })?;
        let mut last = origin;
        for axis in 0..3 {
            last[axis] = origin[axis]
                .checked_add(extent[axis] - 1)
                .ok_or_else(|| invalid("workshop site search center range overflow"))?;
        }
        WorkshopSelection::new(0, origin)?;
        WorkshopSelection::new(0, last)?;
        let footprint = area(
            [
                origin[0] - 1,
                origin[1] - 1,
                origin[2],
                last[0] + 1,
                last[1] + 1,
                last[2],
            ],
            dimensions,
        )?;
        if !scope.contains_cuboid(footprint) {
            return Err(invalid(
                "the complete workshop site-search footprint domain must fit the operator scope",
            ));
        }
        Ok(Self {
            origin,
            extent,
            last,
            count,
        })
    }
    pub(super) fn contains(&self, center: [u32; 3]) -> bool {
        (0..3).all(|axis| (self.origin[axis]..=self.last[axis]).contains(&center[axis]))
    }
    pub(super) fn extent(&self) -> [u32; 3] {
        self.extent
    }
    pub(super) fn centers(&self) -> impl Iterator<Item = [u32; 3]> + '_ {
        (self.origin[2]..=self.last[2]).flat_map(move |z| {
            (self.origin[1]..=self.last[1])
                .flat_map(move |y| (self.origin[0]..=self.last[0]).map(move |x| [x, y, z]))
        })
    }
    fn allowance(&self, work: &Work) -> Result<u64> {
        if self.count > work.context.budget.max_entities {
            return Err(exhausted());
        }
        // Handshake, each candidate, then an independent repeat of the winner.
        // Reserve the complete allowance before any source contact.
        Ok((u64::from(self.count) + 2) * CONNECT_BYTES)
    }
}

pub(super) struct Outcome {
    pub(super) anchor: WorkshopCapture,
    pub(super) selected: Option<WorkshopCapture>,
    pub(super) report: Value,
}

impl Config {
    pub(super) fn discover_site(&self, work: &mut Work, mode: WorkshopMode) -> Result<Outcome> {
        let item = self
            .input
            .item_id
            .ok_or_else(|| invalid("site search requires one selected log"))?;
        self.discover_site_for_material(item, work, mode, &mut |_, _| Ok(()))
    }

    pub(super) fn discover_site_for_material(
        &self,
        item: u32,
        work: &mut Work,
        mode: WorkshopMode,
        qualify: &mut impl FnMut(&WorkshopCapture, &OperationContext) -> Result<()>,
    ) -> Result<Outcome> {
        let domain = self
            .site_search
            .as_ref()
            .ok_or_else(|| invalid("workshop site search is not configured"))?;
        if !self.input.initialize || mode != WorkshopMode::Control {
            return Err(denied("recovery cannot search for another workshop site"));
        }
        let allowance = domain.allowance(work)?;
        let connect = work.reserve(allowance)?;
        let mut source = self.source(&connect, mode)?;
        let result = scan(
            self, domain, item, &mut source, work, allowance - CONNECT_BYTES, qualify,
        );
        source.fence();
        result
    }
}

fn same_frontier(first: &WorkshopCapture, next: &WorkshopCapture) -> bool {
    first.fortress() == next.fortress()
        && first.generation() == next.generation()
        && first.dimensions() == next.dimensions()
        && first.sequence() == next.sequence()
        && first.tick() == next.tick()
        && first.paused() == next.paused()
        && first.next_building_id() == next.next_building_id()
        && first.next_job_id() == next.next_job_id()
        && first.building_count() == next.building_count()
        && first.zone_count() == next.zone_count()
}

fn host_blockers(config: &Config, capture: &WorkshopCapture) -> Result<Vec<&'static str>> {
    let mut blockers = Vec::new();
    let [x1, y1, x2, y2, z] = capture.selection().footprint();
    let footprint = area([x1, y1, z, x2, y2, z], config.input.map_dimensions)?;
    if !config.scope.contains_cuboid(footprint) {
        blockers.push("footprint_outside_host_scope");
    }
    if config
        .protected
        .iter()
        .any(|p| cuboids_intersect(p, &footprint))
    {
        blockers.push("footprint_intersects_protected_region");
    }
    if let Some(p) = capture.item_position() {
        let material = area(
            [p[0], p[1], p[2], p[0], p[1], p[2]],
            config.input.map_dimensions,
        )?;
        if !config.scope.contains_cuboid(material) {
            blockers.push("material_outside_host_scope");
        }
        if config
            .protected
            .iter()
            .any(|p| cuboids_intersect(p, &material))
        {
            blockers.push("material_intersects_protected_region");
        }
    }
    if !capture.workers().iter().any(|worker| {
        worker.eligible()
            && config.scope.contains(MapCoord::new(
                worker.position()[0] as i32,
                worker.position()[1] as i32,
                worker.position()[2] as i32,
            ))
    }) {
        blockers.push("no_observed_eligible_carpenter_in_host_scope");
    }
    Ok(blockers)
}

fn observe(
    config: &Config,
    source: &mut impl WorkshopSource,
    selection: WorkshopSelection,
    work: &mut Work,
    remaining: &mut u64,
    qualify: &mut impl FnMut(&WorkshopCapture, &OperationContext) -> Result<()>,
) -> Result<WorkshopCapture> {
    let current = work.current(*remaining)?;
    *remaining = remaining.checked_sub(CONNECT_BYTES).ok_or_else(exhausted)?;
    let capture = source.observe(
        selection,
        &current,
        Duration::from_millis(current.budget.max_wall_millis),
    )?;
    // Consume every decoded clock before any later qualification can fail.
    work.advance_authorization_tick(capture.tick());
    config.capture(&capture)?;
    if capture.selection() != selection {
        return Err(denied("workshop site search returned another candidate"));
    }
    if capture.tick() < current.anchor.tick.get() {
        return Err(error(
            ErrorCode::StaleAnchor,
            "workshop site search clock regressed",
        ));
    }
    if !capture.paused() {
        return Err(denied("workshop site search requires a paused source"));
    }
    // The prepaid per-read allowance covers this bounded 16 KiB join as well
    // as the <=8 KiB native reply. Never allocate a fresh 1 MiB projection for
    // every candidate: a maximum-size domain must fit the request ceiling.
    let mut join = current;
    join.budget.max_bytes = 16 * 1024;
    qualify(&capture, &join)?;
    Ok(capture)
}

fn scan(
    config: &Config,
    domain: &Domain,
    item: u32,
    source: &mut impl WorkshopSource,
    work: &mut Work,
    mut remaining: u64,
    qualify: &mut impl FnMut(&WorkshopCapture, &OperationContext) -> Result<()>,
) -> Result<Outcome> {
    let manifest: WorkshopManifest = source.manifest().clone();
    let summary = source.native_summary();
    let mut first: Option<WorkshopCapture> = None;
    let mut selected = None;
    let mut checked = 0u32;
    let mut reads = 0u32;
    let mut rejected: BTreeMap<&'static str, u32> = BTreeMap::new();
    for center in domain.centers() {
        let capture = observe(
            config,
            source,
            WorkshopSelection::new(item, center)?,
            work,
            &mut remaining,
            qualify,
        )?;
        reads += 1;
        checked += 1;
        if source.manifest() != &manifest
            || source.native_summary() != summary
            || first
                .as_ref()
                .is_some_and(|anchor| !same_frontier(anchor, &capture))
        {
            return Err(error(
                ErrorCode::StaleAnchor,
                "workshop source frontier changed during site search",
            ));
        }
        if first.is_none() {
            first = Some(capture.clone());
        }
        let mut blockers: Vec<_> = capture.blockers().iter().map(|b| b.as_str()).collect();
        blockers.extend(host_blockers(config, &capture)?);
        if !summary.prepare_available() {
            blockers.push("native_preparation_unavailable");
        }
        if !blockers.is_empty() {
            for blocker in blockers {
                *rejected.entry(blocker).or_default() += 1;
            }
            continue;
        }
        // Native ReadWorkshop is the sole search operation. Repeat the complete
        // winning witness; neither a search nor a cached offer prepares a build.
        let confirmed = observe(config, source, capture.selection(), work, &mut remaining, qualify)?;
        reads += 1;
        if source.manifest() != &manifest
            || source.native_summary() != summary
            || confirmed != capture
        {
            return Err(error(
                ErrorCode::StaleAnchor,
                "selected workshop site changed before confirmation",
            ));
        }
        selected = Some(confirmed);
        break;
    }
    let anchor = first.ok_or_else(|| invalid("empty workshop site-search domain"))?;
    let report = json!({
        "schema":"dfmcp.workshop-site-search/1", "profile":"workshop/1.20",
        "status":if selected.is_some() {"site_found"} else {"no_eligible_site_observed"},
        "center_origin":domain.origin, "center_extent":domain.extent,
        "order":"z_then_y_then_x", "item_id":item, "total_centers":domain.count,
        "centers_checked":checked, "native_capture_reads":reads,
        "complete_negative":selected.is_none() && checked == domain.count,
        "rejected_center_counts":rejected,
        "selected_center":selected.as_ref().map(|c| c.selection().center()),
        "selected_witness":selected.as_ref().map(|c| c.witness().to_hex()),
        "source":{"endpoint":manifest.endpoint.to_string(), "df_version":manifest.df_version,
            "dfhack_version":manifest.dfhack_version, "world_folder":anchor.folder(),
            "site_id":anchor.site(), "generation":anchor.generation(),
            "map_dimensions":anchor.dimensions(), "tick":anchor.tick(),
            "intervention_sequence":anchor.sequence(), "next_building_id":anchor.next_building_id(),
            "next_job_id":anchor.next_job_id(), "building_count":anchor.building_count(),
            "zone_count":anchor.zone_count(), "paused_at_anchor":true,
            "native_unresolved":summary.unresolved(), "native_retained_records":summary.retained_records()},
        "read_only":true, "game_mutation_dispatched":false,
        "assignment_or_scheduling_proven":false, "construction_completion_proven":false,
        "negative_scope":"only the configured center domain and pinned material at this source frontier"
    });
    Ok(Outcome {
        anchor,
        selected,
        report,
    })
}

#[cfg(test)]
#[path = "site_search_tests.rs"]
mod tests;
