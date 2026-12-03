//! Material acquisition before the immutable workshop intent is written.
use super::{
    CONNECT_BYTES, Config, ErrorCode, PlanInput, Runtime, Work, WorkshopMode, WorkshopSource,
    anchor, denied, digest, error, invalid, material, site_search, tree_material,
};
use dfmcp_core::Result;

impl Config {
    pub(super) fn discover_material_site(
        &self,
        donor: Option<&mut tree_material::Owner>,
        work: &mut Work,
        mode: WorkshopMode,
    ) -> Result<site_search::Outcome> {
        match donor {
            None => self.discover_site(work, mode),
            Some(donor) => {
                let material = donor.refresh(self, work)?;
                let mut outcome = if self.has_joint_material_search() {
                    let materials = donor.site_material_ids()?;
                    self.discover_site_for_materials(
                        &materials,
                        work,
                        mode,
                        &mut |capture, current| donor.qualify_site_capture(capture, current),
                    )?
                } else {
                    self.discover_site_for_material(
                        material.item_id(),
                        work,
                        mode,
                        &mut |capture, current| donor.qualify_site_capture(capture, current),
                    )?
                };
                donor.qualify_site_outcome(&mut outcome, work)?;
                Ok(outcome)
            }
        }
    }
}

impl Runtime {
    pub(super) fn observe_material(&mut self, work: &mut Work) -> Result<()> {
        if self.config.site_search.is_some() {
            self.observation = None;
            self.site_search = None;
            self.guard.selection = None;
            let outcome =
                self.config
                    .discover_material_site(self.tree_material.as_mut(), work, self.mode);
            self.authority_tick = self.authority_tick.max(work.context.anchor.tick.get());
            let outcome = outcome?;
            self.anchor = Some(
                outcome
                    .selected
                    .as_ref()
                    .map_or_else(|| anchor(&outcome.anchor), anchor),
            );
            self.guard.selection = outcome.selected.as_ref().map(|capture| capture.selection());
            self.observation = outcome.selected;
            self.site_search = Some(outcome.report);
            return Ok(());
        }
        let selection = match &mut self.tree_material {
            Some(donor) => donor.refresh(&self.config, work)?,
            None => self
                .config
                .selection
                .ok_or_else(|| denied("recovery cannot discover a new workshop material"))?,
        };
        let mut source = self
            .config
            .source(&work.reserve(CONNECT_BYTES)?, self.mode)?;
        let current = work.reserve(CONNECT_BYTES)?;
        let capture = source.observe(
            selection,
            &current,
            std::time::Duration::from_millis(current.budget.max_wall_millis),
        )?;
        self.config.capture(&capture)?;
        self.authority_tick = self.authority_tick.max(capture.tick());
        work.advance_authorization_tick(self.authority_tick);
        if let Some(donor) = &mut self.tree_material {
            donor.check_capture_clock(&capture)?;
            donor.verify(work)?;
        }
        if capture.tick()
            < self
                .anchor
                .map_or(0, |a| a.tick.get())
                .max(work.context.anchor.tick.get())
        {
            return Err(error(
                ErrorCode::StaleAnchor,
                "workshop observation clock regressed",
            ));
        }
        self.anchor = Some(anchor(&capture));
        self.guard.selection = Some(capture.selection());
        self.observation = Some(capture);
        Ok(())
    }

    pub(super) fn select_material(&mut self, request: &PlanInput, work: &mut Work) -> Result<bool> {
        if self.config.tree_material.is_some() {
            if request.kind != "carpenters_from_tree_supply" {
                return Err(invalid(
                    "Tree material policy requires kind=carpenters_from_tree_supply",
                ));
            }
            let donor = self
                .tree_material
                .as_mut()
                .ok_or_else(|| denied("the exact Tree material owner is unavailable"))?;
            let (selection, handle) = donor.select(
                &self.config,
                &request.expected_observation,
                &request.material,
                work,
            )?;
            let capture = if self.config.site_search.is_some() {
                let outcome = self.config.discover_site_for_material(
                    selection.item_id(),
                    work,
                    self.mode,
                    &mut |capture, current| donor.qualify_site_capture(capture, current),
                );
                self.authority_tick = self.authority_tick.max(work.context.anchor.tick.get());
                let mut outcome = outcome?;
                donor.qualify_site_outcome(&mut outcome, work)?;
                self.site_search = Some(outcome.report);
                match outcome.selected {
                    Some(capture) => capture,
                    None => {
                        self.anchor = Some(anchor(&outcome.anchor));
                        self.observation = None;
                        self.guard.selection = None;
                        // A complete negative search is a useful read result,
                        // not a new original or reason to erase other offers.
                        return Ok(false);
                    }
                }
            } else {
                let mut source = self
                    .config
                    .source(&work.reserve(CONNECT_BYTES)?, self.mode)?;
                let current = work.reserve(CONNECT_BYTES)?;
                source.observe(
                    selection,
                    &current,
                    std::time::Duration::from_millis(current.budget.max_wall_millis),
                )?
            };
            self.config.capture(&capture)?;
            self.authority_tick = self.authority_tick.max(capture.tick());
            work.advance_authorization_tick(self.authority_tick);
            donor.qualify(handle, &capture, work)?;
            donor.verify(work)?;
            if capture.tick()
                < self
                    .anchor
                    .map_or(0, |anchor| anchor.tick.get())
                    .max(work.context.anchor.tick.get())
            {
                return Err(error(
                    ErrorCode::StaleAnchor,
                    "workshop observation clock regressed",
                ));
            }
            self.guard.selection = Some(capture.selection());
            self.anchor = Some(anchor(&capture));
            self.observation = Some(capture);
        } else {
            let before = self
                .observation
                .as_ref()
                .ok_or_else(|| invalid("observe the original workshop offer first"))?;
            if request.kind != "carpenters"
                || digest(&request.expected_observation)? != before.witness()
                || request.material != material(before)
            {
                return Err(error(
                    ErrorCode::StaleAnchor,
                    "workshop request must select the exact observed Carpenter/log offer",
                ));
            }
            if self.config.approach.is_some() {
                let before = before.clone();
                // Retain the explicitly selected pair. A fresh Map bracket is
                // required immediately before creating its immutable intent;
                // native footprint revalidation alone cannot see route drift.
                let outcome = self
                    .config
                    .recheck_approach_selection(&before, work, self.mode);
                self.authority_tick = self.authority_tick.max(work.context.anchor.tick.get());
                let outcome = outcome?;
                self.anchor = Some(
                    outcome
                        .selected
                        .as_ref()
                        .map_or_else(|| anchor(&outcome.anchor), anchor),
                );
                self.guard.selection = outcome.selected.as_ref().map(|capture| capture.selection());
                self.observation = outcome.selected;
                self.site_search = Some(outcome.report);
                if self.observation.is_none() {
                    return Ok(false);
                }
            }
        }
        Ok(true)
    }
}
