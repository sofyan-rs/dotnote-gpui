//! `VaultLock`: whether the open vault's locked notes are unlocked, holding
//! the unlocked vault key in memory while they are (see `dotnote_core::lock`).
//!
//! - Unlocking takes the vault password (or sets it the first time).
//!   The password can be changed later (File → Change Notes Password…).
//! - The key is forgotten 5 minutes after locked notes were last used, when
//!   the user locks them (`secondary-shift-l`), when another vault opens, and
//!   when the app quits (memory is gone with the process).
//! - Touch ID (macOS, see `biometric.rs`) can stand in for the password: the
//!   vault key is kept in the Keychain and read back after a fingerprint. It
//!   is a per-vault setting, only ever offered on top of the password, and a
//!   failure just leaves the password dialog as it was.
//! - Open locked notes watch this entity: they show their text while it has a
//!   key, and save, then clear their editors, when it forgets it.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use dotnote_core::lock::{self, VaultKey};
use gpui_kit::{AppContext as _, Context, Entity, Subscription, Task};

use crate::biometric::{self, Failure};
use crate::settings_store::SettingsStore;
use crate::vault_store::VaultStore;

/// Lock again after this long without using a locked note.
const IDLE_LOCK: Duration = Duration::from_secs(5 * 60);

pub struct VaultLock {
    vault: Entity<VaultStore>,
    root: Option<PathBuf>,
    key: Option<Arc<VaultKey>>,
    last_used: Instant,
    /// Checks every few seconds whether it's time to lock again.
    idle_check: Option<Task<()>>,
    _subscription: Subscription,
}

impl VaultLock {
    pub fn new(vault: Entity<VaultStore>, cx: &mut Context<Self>) -> Self {
        let subscription = cx.observe(&vault, |lock, _, cx| lock.follow_vault(cx));
        let root = vault.read(cx).root().map(|root| root.to_path_buf());
        migrate_old_key_file(root.as_deref());
        VaultLock {
            vault,
            root,
            key: None,
            last_used: Instant::now(),
            idle_check: None,
            _subscription: subscription,
        }
    }

    /// The unlocked vault key, if locked notes are unlocked.
    pub fn key(&self) -> Option<Arc<VaultKey>> {
        self.key.clone()
    }

    pub fn is_unlocked(&self) -> bool {
        self.key.is_some()
    }

    /// True if the vault has a password already (else unlocking sets one).
    pub fn has_password(&self) -> bool {
        self.root.as_deref().is_some_and(lock::has_password)
    }

    /// A locked note was used (opened, edited): restart the idle countdown.
    pub fn touch(&mut self) {
        self.last_used = Instant::now();
    }

    /// Unlocks with `password`, or sets it as the vault password if there is
    /// none yet. The slow part runs in the background; the task's result is
    /// the error to show, if any.
    pub fn unlock(&mut self, password: String, cx: &mut Context<Self>) -> Task<Result<(), String>> {
        let Some(root) = self.root.clone() else {
            return Task::ready(Err("No workspace is open.".into()));
        };
        let create = !lock::has_password(&root);
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move {
                    if create {
                        lock::create_password(&root, &password)
                    } else {
                        lock::unlock(&root, &password)
                    }
                })
                .await;
            let key = result.map_err(|error| error.to_string())?;
            this.update(cx, |lock, cx| lock.set_key(key, cx))
                .map_err(|_| "The window was closed.".to_string())
        })
    }

    /// Changes the vault password. Locked notes don't change (they use the
    /// vault key, which stays the same), and they're unlocked afterwards.
    /// The task's result is the error to show, if any.
    pub fn change_password(
        &mut self,
        current: String,
        new: String,
        cx: &mut Context<Self>,
    ) -> Task<Result<(), String>> {
        let Some(root) = self.root.clone() else {
            return Task::ready(Err("No workspace is open.".into()));
        };
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move { lock::change_password(&root, &current, &new) })
                .await;
            let key = result.map_err(|error| error.to_string())?;
            this.update(cx, |lock, cx| lock.set_key(key, cx))
                .map_err(|_| "The window was closed.".to_string())
        })
    }

    /// True if Touch ID can be used on this computer at all.
    pub fn touch_id_available(&self) -> bool {
        biometric::is_available()
    }

    /// True if Touch ID is turned on for the open vault.
    pub fn touch_id_enabled(&self, cx: &gpui_kit::App) -> bool {
        self.root
            .as_ref()
            .is_some_and(|root| SettingsStore::get(cx).biometric_vaults.contains(root))
    }

    /// Unlocks with a fingerprint and the key from the Keychain. If the key
    /// is gone or the fingerprint is refused the result says why; a cancelled
    /// prompt is `Failure::Cancelled`, which isn't an error to show.
    pub fn unlock_with_touch_id(&mut self, cx: &mut Context<Self>) -> Task<Result<(), Failure>> {
        let Some(root) = self.root.clone() else {
            return Task::ready(Err(Failure::Other("No workspace is open.".into())));
        };
        cx.spawn(async move |this, cx| {
            let key = cx
                .background_spawn(async move {
                    biometric::load(&root, "unlock the locked notes in this workspace")
                })
                .await?;
            this.update(cx, |lock, cx| lock.set_key(key, cx))
                .map_err(|_| Failure::Other("The window was closed.".into()))
        })
    }

    /// Turns Touch ID on (needs the vault unlocked: asks for a fingerprint to
    /// confirm, then keeps the key in the Keychain) or off (deletes it).
    /// The task's result is the error to show, if any.
    pub fn set_touch_id(
        &mut self,
        enabled: bool,
        cx: &mut Context<Self>,
    ) -> Task<Result<(), String>> {
        let Some(root) = self.root.clone() else {
            return Task::ready(Err("No workspace is open.".into()));
        };
        let key = self.key.clone();
        if enabled && key.is_none() {
            return Task::ready(Err("Unlock the notes first.".into()));
        }
        cx.spawn(async move |_, cx| {
            let saved = root.clone();
            // Ok(false): the fingerprint prompt was cancelled, change nothing.
            let done = cx
                .background_spawn(async move {
                    match key {
                        Some(key) if enabled => {
                            match biometric::authenticate("turn on Touch ID for this workspace") {
                                Ok(()) => biometric::store(&root, &key).map(|()| true),
                                Err(Failure::Cancelled) => Ok(false),
                                Err(Failure::Other(message)) => Err(message),
                            }
                        }
                        _ => biometric::forget(&root).map(|()| true),
                    }
                })
                .await?;
            if !done {
                return Ok(());
            }
            cx.update(|cx| {
                SettingsStore::update(cx, |settings| {
                    settings.biometric_vaults.retain(|path| path != &saved);
                    if enabled {
                        settings.biometric_vaults.push(saved.clone());
                    }
                });
            });
            Ok(())
        })
    }

    fn set_key(&mut self, key: VaultKey, cx: &mut Context<Self>) {
        self.key = Some(Arc::new(key));
        self.touch();
        self.start_idle_check(cx);
        cx.notify();
    }

    /// Locks all locked notes now (open ones save first, see `EditorPane`).
    pub fn lock_now(&mut self, cx: &mut Context<Self>) {
        if self.key.take().is_some() {
            self.idle_check = None;
            cx.notify();
        }
    }

    fn follow_vault(&mut self, cx: &mut Context<Self>) {
        let root = self.vault.read(cx).root().map(|root| root.to_path_buf());
        if root != self.root {
            migrate_old_key_file(root.as_deref());
            self.root = root;
            self.lock_now(cx);
        }
    }

    fn start_idle_check(&mut self, cx: &mut Context<Self>) {
        self.idle_check = Some(cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(Duration::from_secs(5)).await;
                let done = this.update(cx, |lock, cx| {
                    if lock.last_used.elapsed() >= IDLE_LOCK {
                        lock.lock_now(cx);
                        true
                    } else {
                        false
                    }
                });
                if done.unwrap_or(true) {
                    break;
                }
            }
        }));
    }
}

/// Keeps vaults locked by KuNotes (before the rename) unlockable: see
/// `lock::migrate_old_key_file`. A failure only means the old key isn't found.
fn migrate_old_key_file(root: Option<&std::path::Path>) {
    if let Some(root) = root
        && let Err(error) = lock::migrate_old_key_file(root)
    {
        log::warn!("Couldn't rename the old vault key file: {error}");
    }
}
