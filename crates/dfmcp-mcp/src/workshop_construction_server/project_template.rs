//! Deferred material policy for the optional parent-owned Tree stage. Parsing
//! validates every Workshop source/scope/clock pin without inventing an item or
//! acknowledgement for a Tree original which does not yet exist.
use super::*;
use crate::tree_harvest_server::{ProjectTreeConfig, TreeProjectHandoff};
use dfmcp_adapter::tree_harvest::rpc::Binding as TreeBinding;
use std::path::Path;

pub(super) const SCHEMA: &str = "dfmcp.workshop-project-tree-material-mcp-development/1";

#[derive(Clone)]
struct ExpectedTree {
    directory: PathBuf,
    binding: TreeBinding,
    root: [u32; 3],
    search: Option<ExpectedTreeSearch>,
    deadline: u64,
}

#[derive(Clone)]
struct ExpectedTreeSearch {
    origin: [u32; 3],
    extent: [u32; 3],
    recovered_root: Option<[u32; 3]>,
}

impl ExpectedTree {
    fn new(
        config: &Config,
        directory: &Path,
        binding: &TreeBinding,
        root: [u32; 3],
        deadline: u64,
    ) -> Result<Self> {
        if !config.project_tree_pending
            || binding.source != config.identity
            || binding.dimensions != config.input.map_dimensions
            || binding.df_version != config.input.df_version
            || binding.dfhack_version != config.input.dfhack_version
            || directory == config.project_directory()
        {
            return Err(invalid(
                "Tree and Workshop project source/software or custody policy differs",
            ));
        }
        binding.validate()?;
        Ok(Self {
            directory: directory.to_owned(),
            binding: binding.clone(),
            root,
            search: None,
            deadline,
        })
    }

    fn allows_root(&self, root: [u32; 3]) -> bool {
        match &self.search {
            None => root == self.root,
            Some(search) => {
                search
                    .recovered_root
                    .is_none_or(|selected| selected == root)
                    && (0..3).all(|axis| {
                        let coordinate = u64::from(root[axis]);
                        let origin = u64::from(search.origin[axis]);
                        coordinate >= origin && coordinate < origin + u64::from(search.extent[axis])
                    })
            }
        }
    }

    /// A domain only bounds selection; it cannot identify the Tree which the
    /// parent actually opened. Join the typed donor to the acknowledged child
    /// checkpoint before the importer's independent Offline custody checks.
    fn validate_selected_checkpoint(
        &self,
        handoff: &TreeProjectHandoff,
        checkpoint: Option<&Value>,
    ) -> Result<()> {
        if self.search.is_none() {
            return Ok(());
        }
        let checkpoint = checkpoint.ok_or_else(|| {
            denied("discovered Tree material requires its acknowledged parent checkpoint")
        })?;
        let pin = handoff.acknowledged();
        let acknowledged = json!({
            "journal_id":pin.journal_id.to_hex(),
            "head":pin.head.to_hex(),
            "frames":pin.frames,
        });
        if checkpoint["selected_root"] != json!(handoff.root())
            || checkpoint["acknowledged"] != acknowledged
            || checkpoint["original"]["key"] != handoff.original_key()
            || checkpoint["original"]["plan_digest"] != handoff.original_plan_digest().to_hex()
            || checkpoint["original"]["deadline_tick"] != handoff.project_deadline_tick()
            || checkpoint["original"]["dispatch_started"] != true
            || checkpoint["original"]["unresolved"] != false
        {
            return Err(denied(
                "discovered Tree donor differs from the parent's retained selection or original custody",
            ));
        }
        Ok(())
    }
}

#[derive(Clone)]
pub(crate) struct ProjectWorkshopTemplate {
    config: Config,
    tree: Option<ExpectedTree>,
}

impl ProjectWorkshopTemplate {
    pub(crate) fn from_resource_project_environment(
        parent_check: Arc<dyn Fn() -> Result<()> + Send + Sync>,
        tree: Option<&ProjectTreeConfig>,
    ) -> Result<Self> {
        runtime_io()?;
        parent_check()?;
        validate_family_environment()?;
        let raw = std::env::var(CONFIG)
            .map_err(|_| denied("operator Workshop configuration is missing"))?;
        let result = Self::parse(&raw, tree, parent_check)?;
        result.config.current()?;
        // Retain the parsed object; no Tree files, native source or credential
        // is accessed until the parent persists WorkshopOpening and activates.
        Ok(result)
    }

    fn parse(
        raw: &str,
        tree: Option<&ProjectTreeConfig>,
        parent_check: Arc<dyn Fn() -> Result<()> + Send + Sync>,
    ) -> Result<Self> {
        let mut config = Config::parse_project_template(raw, tree.is_some())?;
        config.parent_check = Some(parent_check);
        if config.clock.is_some()
            && config.policy["clock"]["initialize"] != json!(config.input.initialize)
        {
            return Err(invalid(
                "project Workshop and clock must share initialization or retained recovery",
            ));
        }
        let expected = tree
            .map(|tree| -> Result<ExpectedTree> {
                if !config.project_tree_pending {
                    return Err(invalid(
                        "automatic Tree harvest requires the deferred Workshop material schema",
                    ));
                }
                let mut expected = ExpectedTree::new(
                    &config,
                    tree.project_directory(),
                    tree.project_binding(),
                    tree.project_root(),
                    tree.project_deadline_tick().ok_or_else(|| {
                        invalid("Tree project deadline must be fixed before Workshop preflight")
                    })?,
                )?;
                if let Some((origin, extent)) = tree.project_root_search_domain() {
                    expected.search = Some(ExpectedTreeSearch {
                        origin,
                        extent,
                        recovered_root: (!tree.project_initializing()).then(|| tree.project_root()),
                    });
                }
                Ok(expected)
            })
            .transpose()?;
        Ok(Self {
            config,
            tree: expected,
        })
    }

    pub(crate) fn with_project_deadline(mut self, deadline: u64) -> Result<Self> {
        if self
            .tree
            .as_ref()
            .is_some_and(|tree| tree.deadline != deadline)
        {
            return Err(invalid(
                "Tree and Workshop must retain the same original project deadline",
            ));
        }
        self.config = self.config.with_project_deadline(deadline)?;
        Ok(self)
    }
    pub(crate) fn project_identity(&self) -> Digest32 {
        self.config.project_identity()
    }
    pub(crate) fn project_binding(&self) -> Result<WorkshopBinding> {
        self.config.project_binding()
    }
    pub(crate) fn project_directory(&self) -> &Path {
        self.config.project_directory()
    }
    pub(crate) fn project_initializing(&self) -> bool {
        self.config.project_initializing()
    }
    pub(crate) fn project_clock_configured(&self) -> bool {
        self.config.project_clock_configured()
    }
    pub(crate) fn project_approach_work_bytes(&self) -> u64 {
        self.config.approach_work_bytes()
    }
    pub(crate) fn project_context(
        &self,
        mode: WorkshopMode,
        session: SessionId,
        request: RequestId,
        budget: WorkBudget,
    ) -> Result<OperationContext> {
        self.config.project_context(mode, session, request, budget)
    }

    pub(crate) fn activate(&self, handoff: Option<&TreeProjectHandoff>) -> Result<Config> {
        self.config.current()?;
        self.activate_verified_policy(handoff)
    }

    pub(crate) fn activate_with_tree_checkpoint(
        &self,
        handoff: Option<&TreeProjectHandoff>,
        checkpoint: Option<&Value>,
    ) -> Result<Config> {
        self.config.current()?;
        self.activate_verified_policy_with_checkpoint(handoff, checkpoint)
    }

    /// Pure parent-policy and retained-selection join. This does not verify
    /// donor files or prove current supply; the actual material importer does.
    pub(crate) fn validate_tree_handoff(
        &self,
        handoff: &TreeProjectHandoff,
        checkpoint: Option<&Value>,
    ) -> Result<()> {
        let expected = self
            .tree
            .as_ref()
            .ok_or_else(|| denied("project Workshop has no original Tree material policy"))?;
        if handoff.directory() != expected.directory
            || handoff.binding() != &expected.binding
            || !expected.allows_root(handoff.root())
            || handoff.project_deadline_tick() != expected.deadline
            || Some(expected.deadline) != self.config.project_deadline
        {
            return Err(denied(
                "completed Tree handoff differs from the preflighted project policy",
            ));
        }
        expected.validate_selected_checkpoint(handoff, checkpoint)
    }

    fn activate_verified_policy(&self, handoff: Option<&TreeProjectHandoff>) -> Result<Config> {
        self.activate_verified_policy_with_checkpoint(handoff, None)
    }

    fn activate_verified_policy_with_checkpoint(
        &self,
        handoff: Option<&TreeProjectHandoff>,
        checkpoint: Option<&Value>,
    ) -> Result<Config> {
        let mut config = self.config.clone();
        match (&self.tree, handoff) {
            (None, None) if !config.project_tree_pending => Ok(config),
            (Some(_), Some(handoff)) => {
                self.validate_tree_handoff(handoff, checkpoint)?;
                config.tree_material = Some(tree_material::Config::from_project_handoff(
                    handoff,
                    &config.input,
                )?);
                config.project_tree_pending = false;
                Ok(config)
            }
            _ => Err(denied(
                "project Workshop material requires exactly its original Tree handoff",
            )),
        }
    }
}

#[cfg(test)]
#[path = "project_template_tests.rs"]
mod tests;
