//! Choose the declared furniture intake after one trusted inventory acquisition.
//! A supplied exact plan is validated in place; it never enters the matcher or
//! produces a global shortage claim. Both paths retain the same bounded custody.
use dfmcp_adapter::furniture_batch::FurniturePlan;
use dfmcp_adapter::furniture_handoff::{AllocationOutcome, FurnitureRequest, Handoff};
use dfmcp_adapter::live_operations::LiveOperationsState;
use dfmcp_core::{OperationContext, Result};
use std::net::SocketAddr;

#[derive(Debug)]
pub(super) enum Outcome {
    Complete(Box<Handoff>),
    Shortage(Box<AllocationOutcome>),
}

pub(super) fn select(
    state: &LiveOperationsState,
    context: &OperationContext,
    endpoint: SocketAddr,
    request: &FurnitureRequest,
    fixed: Option<&FurniturePlan>,
    maximum_work: u64,
    check: &mut dyn FnMut() -> Result<()>,
) -> Result<Outcome> {
    if let Some(plan) = fixed {
        return Handoff::from_fixed_plan_with_check(
            state,
            context,
            endpoint,
            request,
            plan,
            maximum_work,
            check,
        )
        .map(|handoff| Outcome::Complete(Box::new(handoff)));
    }
    let mut outcome =
        Handoff::allocate_with_check(state, context, endpoint, request, maximum_work, check)?;
    Ok(match outcome.handoff.take() {
        Some(handoff) => Outcome::Complete(Box::new(handoff)),
        None => Outcome::Shortage(Box::new(outcome)),
    })
}

#[cfg(test)]
mod tests;
