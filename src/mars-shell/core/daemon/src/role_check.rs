use mars_core_proto::Role;

use crate::options::Profile;
use crate::util::viewers;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum RoleCheck {
    AsClaimed,
    ShellUnitOnly,
}

impl RoleCheck {
    #[must_use]
    pub(super) fn for_profile(profile: Profile) -> RoleCheck {
        match profile {
            Profile::Live => RoleCheck::ShellUnitOnly,
            Profile::Dev | Profile::Test => RoleCheck::AsClaimed,
        }
    }

    pub(super) async fn allows(self, role: Role, peer_pid: Option<u32>) -> bool {
        match (self, role) {
            (RoleCheck::AsClaimed, _) | (RoleCheck::ShellUnitOnly, Role::Ctl) => true,
            (RoleCheck::ShellUnitOnly, Role::Ui | Role::Locker) => {
                peer_pid.is_some() && viewers::shell_pid().await == peer_pid
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn dev_and_test_cores_take_every_role_as_claimed() {
        for profile in [Profile::Dev, Profile::Test] {
            let check = RoleCheck::for_profile(profile);
            assert!(check.allows(Role::Ui, None).await);
            assert!(check.allows(Role::Locker, None).await);
        }
    }

    #[tokio::test]
    async fn a_live_core_lets_anyone_be_a_ctl_but_no_unknown_peer_the_shell() {
        let check = RoleCheck::for_profile(Profile::Live);
        assert!(check.allows(Role::Ctl, None).await);
        assert!(!check.allows(Role::Ui, None).await);
        assert!(!check.allows(Role::Locker, None).await);
    }
}
