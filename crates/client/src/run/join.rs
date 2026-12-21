use blocking::unblock;
use model::{Failure, FailureKind, Install, Launch, Live, Match, Plan, Process};

use super::{Result, Stage, rule, wait_for_rival};

/// Attach to the pinned process only. A join must never discover or launch a replacement.
pub async fn join(process: Process, install: Install, matched: Option<Match>, plan: Plan, mut stage: impl FnMut(Stage)) -> Result<Live> {
    if plan.launch == Launch::Required {
        return Err(Failure::new(FailureKind::Restart));
    }
    let build = matched.and_then(|matched| matched.build);
    stage(Stage::Preparing);
    let prepared = plan.runner.prepare().await?;
    wait_for_rival(plan.rival.as_ref(), &mut stage).await?;
    let rule = rule(&plan.target, &install);
    stage(Stage::WaitingForGame);
    agent::wait_pinned(&process, &rule).await?;
    let found = process.clone();
    if unblock(move || agent::needs_elevation(&found)).await {
        return Err(Failure::new(FailureKind::Elevation));
    }
    stage(Stage::Attaching);
    let trainer = prepared.attach(process.clone(), build).await?;
    agent::wait_pinned(&process, &rule).await?;
    Ok(trainer)
}
