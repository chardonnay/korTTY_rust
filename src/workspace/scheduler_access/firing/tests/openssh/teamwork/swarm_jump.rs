//! Iterative Teamwork Swarms retain per-target journals and approvals through a bastion.

use super::*;

#[test]
#[ignore = "requires private OpenSSH endpoints, ssh-keygen and a local account"]
fn openssh_teamwork_swarm_preserves_rounds_and_journals_through_a_jump_host() {
    run_iterative_swarm(SWARM_JUMP_TEST, SwarmJournalScenario::WithInput);
}
