use std::time::{Duration, Instant};

use iced::{Task, window};
use kortty_ssh::{Endpoint, HostKey, TrustStore};

use super::{KeySnapshots, SavedSshProfile, SshTarget, Stage, Workspace, WorkspaceMessage};
use crate::connection_store::{ActiveAuth, Connection};
use crate::session::{SessionId, Status};
use crate::ssh_connection::trust_store;
use crate::ssh_dialog::{Authentication, LoginRequest, Request};
use crate::workspace::reconnect::ReconnectTarget;

const RETRY_SECONDS: [u64; 6] = [3, 5, 10, 20, 30, 60];

#[derive(Clone)]
pub(in crate::workspace) struct ReconnectRoute {
    pub(super) saved: SavedSshProfile,
    endpoints: Vec<Endpoint>,
    pins: Vec<(Endpoint, HostKey)>,
    pub(super) keys: KeySnapshots,
}

impl ReconnectRoute {
    pub(super) fn capture(
        target: &SshTarget,
        connection: &Connection,
        request: &Request,
    ) -> Option<Self> {
        fn same_login(request: &LoginRequest, login: &crate::connection_store::SavedLogin) -> bool {
            if request.endpoint != login.endpoint {
                return false;
            }
            match (&request.auth, login.auth.active()) {
                (Authentication::VaultPassword(actual), ActiveAuth::VaultPassword(expected)) => {
                    actual == expected
                }
                (
                    Authentication::PrivateKey(actual),
                    ActiveAuth::KeyFile {
                        path,
                        passphrase: None,
                    },
                ) => actual == path,
                (
                    Authentication::VaultKey(actual, id),
                    ActiveAuth::KeyFile {
                        path,
                        passphrase: Some(expected),
                    },
                ) => actual == path && id == expected,
                (Authentication::StoredKey { id, .. }, ActiveAuth::StoredKey(expected)) => {
                    *id == expected
                }
                _ => false,
            }
        }

        if target.saved_id() != Some(connection.id)
            || !same_login(&request.target, &connection.login)
            || match (&request.jump, &connection.jump) {
                (None, None) => false,
                (Some(request), Some(saved)) => !same_login(request, saved),
                _ => true,
            }
        {
            return None;
        }
        let mut endpoints = std::iter::once(&request.target)
            .chain(request.jump.iter())
            .map(|login| Endpoint::new(&login.endpoint.host, login.endpoint.port))
            .collect::<std::io::Result<Vec<_>>>()
            .ok()?;
        endpoints.sort_unstable();
        endpoints.dedup();
        let pins = trust_store().ok()?.selected_pins(&endpoints).ok()?;
        if pins.len() != endpoints.len() {
            return None;
        }
        Some(Self {
            saved: SavedSshProfile::snapshot(connection.clone()).ok()?,
            endpoints,
            pins,
            keys: KeySnapshots::default(),
        })
    }

    pub(super) fn trust(&self) -> Option<TrustStore> {
        TrustStore::from_pins(self.pins.clone()).ok()
    }

    pub(super) fn matches_terminal_key(&self, target: &SshTarget, key: Option<&HostKey>) -> bool {
        Endpoint::new(&target.login.host, target.login.port)
            .ok()
            .zip(key)
            .is_some_and(|(endpoint, key)| {
                self.pins
                    .iter()
                    .any(|(stored, pin)| stored == &endpoint && pin == key)
            })
    }

    pub(in crate::workspace) fn is_current(&self) -> bool {
        self.saved.is_current()
            && self.keys.is_current()
            && trust_store()
                .and_then(|store| store.selected_pins(&self.endpoints))
                .is_ok_and(|pins| pins == self.pins)
    }
}

pub(in crate::workspace) struct Retry {
    generation: u64,
    deadline: Option<Instant>,
    backoff: usize,
}

impl Retry {
    fn new(generation: u64, now: Instant) -> Self {
        Self {
            generation,
            deadline: Some(now + Duration::from_secs(RETRY_SECONDS[0])),
            backoff: 0,
        }
    }

    fn wait_again(&mut self, now: Instant) {
        self.backoff = (self.backoff + 1).min(RETRY_SECONDS.len() - 1);
        self.deadline = Some(now + Duration::from_secs(RETRY_SECONDS[self.backoff]));
    }
}

impl Workspace {
    pub(in crate::workspace) fn arm_ssh_auto_reconnect(&mut self, source: SessionId, now: Instant) {
        if self.window_settings.ssh_auto_reconnect_enabled
            && let Some(pane) = self.sessions.get(&source)
            && pane.ssh_reconnect_route.is_some()
            && matches!(pane.frame.status, Status::SshTransportLost(_))
        {
            self.ssh_auto_retries
                .entry(source)
                .or_insert_with(|| Retry::new(pane.stream_generation, now));
        }
    }

    pub(in crate::workspace) fn poll_ssh_auto_reconnects(
        &mut self,
        now: Instant,
    ) -> Task<WorkspaceMessage> {
        if !self.window_settings.ssh_auto_reconnect_enabled {
            self.disable_ssh_auto_reconnects();
            return Task::none();
        }
        let interrupted: Vec<_> = self
            .ssh_auto_retries
            .iter()
            .filter_map(|(&source, retry)| {
                (retry.deadline.is_none()
                    && !self.reconnect_worker_pending_for_source(source)
                    && !self.windows.values().any(|window| {
                        window
                            .pending_ssh
                            .as_ref()
                            .and_then(|pending| pending.reconnect.as_ref())
                            .is_some_and(|launch| {
                                launch.transport_loss && launch.target.source == source
                            })
                    }))
                .then_some(source)
            })
            .collect();
        for source in interrupted {
            self.ssh_auto_retries.remove(&source);
        }
        let due: Vec<_> = self
            .ssh_auto_retries
            .iter()
            .filter_map(|(&source, retry)| {
                retry
                    .deadline
                    .is_some_and(|deadline| deadline <= now)
                    .then_some((source, retry.generation))
            })
            .collect();
        Task::batch(
            due.into_iter()
                .map(|(source, generation)| self.poll_ssh_auto_reconnect(source, generation)),
        )
    }

    fn poll_ssh_auto_reconnect(
        &mut self,
        source: SessionId,
        generation: u64,
    ) -> Task<WorkspaceMessage> {
        let owner = self.windows.iter().find_map(|(&owner, window)| {
            let (index, _) = window.pane_location(source)?;
            let tab = window.tabs.get(index)?.terminal()?;
            Some((
                owner,
                ReconnectTarget {
                    source,
                    tab: tab.id,
                },
            ))
        });
        let Some((owner, target)) = owner else {
            self.ssh_auto_retries.remove(&source);
            return Task::none();
        };
        let valid = self
            .reconnect_target(owner, target)
            .is_some_and(|(_, pane)| {
                pane.stream_generation == generation
                    && matches!(pane.frame.status, Status::SshTransportLost(_))
                    && pane.ssh_reconnect_route.is_some()
            });
        if !valid {
            self.ssh_auto_retries.remove(&source);
            return Task::none();
        }
        if !self.palette_can_open(owner)
            || self.quick_connect.is_some()
            || self.reconnect_sftp_busy(source)
            || self.reconnect_worker_pending(owner, target)
        {
            return Task::none();
        }
        self.ssh_auto_retries
            .get_mut(&source)
            .expect("due SSH reconnect")
            .deadline = None;
        let task = self.start_loss_ssh_reconnect(owner, target);
        if self.pending_ssh(owner).is_some_and(|pending| {
            pending
                .reconnect
                .as_ref()
                .is_some_and(|launch| launch.transport_loss && launch.target == target)
                && matches!(pending.stage, Stage::Dialing { .. })
        }) {
            task
        } else {
            self.cancel_ssh_auto_reconnect(source);
            Task::none()
        }
    }

    pub(in crate::workspace) fn retry_ssh_after_loss(&mut self, source: SessionId) {
        if let Some(retry) = self.ssh_auto_retries.get_mut(&source) {
            retry.wait_again(Instant::now());
        }
    }

    pub(in crate::workspace) fn cancel_ssh_auto_reconnect(&mut self, source: SessionId) {
        if self.ssh_auto_retries.remove(&source).is_none() {
            return;
        }
        for window in self.windows.values_mut() {
            window.pending_ssh.take_if(|pending| {
                pending
                    .reconnect
                    .as_ref()
                    .is_some_and(|launch| launch.transport_loss && launch.target.source == source)
            });
        }
        self.cancel_reconnect_source(source);
    }

    pub(in crate::workspace) fn disable_ssh_auto_reconnects(&mut self) {
        let sources: Vec<_> = self.ssh_auto_retries.keys().copied().collect();
        for source in sources {
            self.cancel_ssh_auto_reconnect(source);
        }
    }

    pub(super) fn loss_ssh_target(&self, owner: window::Id) -> Option<ReconnectTarget> {
        let launch = self.pending_ssh(owner)?.reconnect.as_ref()?;
        launch.transport_loss.then_some(launch.target)
    }

    pub(in crate::workspace) fn ssh_background_dial(&self, owner: window::Id) -> bool {
        self.project_ssh_target(owner).is_some() || self.loss_ssh_target(owner).is_some()
    }

    pub(in crate::workspace) fn ssh_auto_reconnect_status(
        &self,
        source: SessionId,
    ) -> Option<String> {
        let retry = self.ssh_auto_retries.get(&source)?;
        Some(match retry.deadline {
            Some(deadline) => {
                let seconds = deadline
                    .saturating_duration_since(Instant::now())
                    .as_secs_f64()
                    .ceil() as u64;
                if seconds > 0 {
                    format!("Reconnecting in {seconds} s")
                } else {
                    "Waiting to reconnect".into()
                }
            }
            None => "Reconnecting…".into(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reconnect_backoff_starts_at_three_seconds_and_caps_at_one_minute() {
        let mut now = Instant::now();
        let mut retry = Retry::new(4, now);
        for seconds in [3, 5, 10, 20, 30, 60, 60] {
            let deadline = retry.deadline.unwrap();
            assert_eq!(deadline - now, Duration::from_secs(seconds));
            assert_eq!(retry.generation, 4);
            now = deadline;
            retry.deadline = None;
            retry.wait_again(now);
        }
    }

    #[test]
    fn reconnect_timer_disarms_when_the_pane_is_gone_or_reconnect_is_disabled() {
        let mut workspace = Workspace::default();
        let source = SessionId(1);
        let now = Instant::now();
        workspace
            .ssh_auto_retries
            .insert(source, Retry::new(0, now));
        let _ = workspace.poll_ssh_auto_reconnects(now + Duration::from_secs(3));
        assert!(workspace.ssh_auto_retries.is_empty());

        workspace
            .ssh_auto_retries
            .insert(source, Retry::new(0, now));
        workspace.window_settings.ssh_auto_reconnect_enabled = false;
        let _ = workspace.poll_ssh_auto_reconnects(now);
        assert!(workspace.ssh_auto_retries.is_empty());
    }

    #[test]
    fn login_and_host_key_failures_do_not_restart_the_timer() {
        use kortty::ssh_runtime::wire::retryable_dial_error as retryable;
        use kortty_ssh::ConnectError;
        use std::io::{Error, ErrorKind};
        for kind in [
            ErrorKind::ConnectionRefused,
            ErrorKind::TimedOut,
            ErrorKind::ConnectionReset,
        ] {
            assert!(retryable(&ConnectError::Io(Error::from(kind))));
        }
        for kind in [
            ErrorKind::PermissionDenied,
            ErrorKind::InvalidInput,
            ErrorKind::Interrupted,
        ] {
            assert!(!retryable(&ConnectError::Io(Error::from(kind))));
        }
        let endpoint = Endpoint::new("127.0.0.1", 22).unwrap();
        let key = HostKey::from_openssh(
            "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIKuSNsxvt1EJ0ELnEMXiOgkaExGvVly+uWvDAKyIGKcX",
        )
        .unwrap();
        assert!(!retryable(&ConnectError::UnknownHostKey {
            endpoint,
            offered: key
        }));
    }
}
