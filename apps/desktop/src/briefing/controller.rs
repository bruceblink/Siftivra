//! Local file operations and profile lifecycle for the briefing state.

use super::*;

impl BriefingState {
    pub(crate) fn setup_worker(&mut self, notify: std::sync::Arc<dyn Fn() + Send + Sync>) {
        self.notify = Some(notify);
        if self.profile_path.is_some() && !self.ensure_worker() {
            self.profile_ready = true;
            self.profile_path = None;
            self.persistence_label = "Session only · local profile worker unavailable".into();
        }
    }

    fn ensure_worker(&mut self) -> bool {
        if self.worker.is_some() {
            return true;
        }
        let Some(notify) = self.notify.clone() else {
            return false;
        };
        match BriefingWorker::spawn(notify, self.profile_path.clone(), self.loaded.scope()) {
            Ok(worker) => {
                self.worker = Some(worker);
                true
            }
            Err(_) => false,
        }
    }

    #[cfg(test)]
    pub(crate) fn request_import(&mut self, path: std::path::PathBuf) {
        if self.profile_busy() || self.has_pending_save() || self.has_failed_save() {
            self.import_notice = Some(
                "Finish or resolve the current progress save before opening another snapshot."
                    .into(),
            );
            return;
        }
        if !self.ensure_worker() {
            self.import_notice = Some("Cannot start the local import worker".into());
            return;
        }
        match self.worker.as_ref().expect("worker started").import(path) {
            Ok(()) => {
                self.import_pending = true;
                self.import_notice = Some("Reading the local snapshot…".into());
            }
            Err(error) => self.import_notice = Some(error.into()),
        }
    }

    pub(super) fn save_reader(&mut self) {
        if self.profile_path.is_none() {
            return;
        }
        let Some(revision) = self.save_revision.checked_add(1) else {
            self.persistence_label = "Local profile · save limit reached".into();
            return;
        };
        self.save_revision = revision;
        self.failed_revision = None;
        let result = self
            .worker
            .as_ref()
            .ok_or("Local profile worker unavailable")
            .and_then(|worker| worker.save(revision, self.reader.state()));
        self.persistence_label = match result {
            Ok(()) => "Local profile · saving…".into(),
            Err(error) => {
                self.failed_revision = Some(revision);
                format!("Local profile · {error}; changes remain in this session")
            }
        };
    }

    pub(crate) fn profile_active(&self) -> bool {
        self.profile_path.is_some() && self.profile_ready
    }

    pub(crate) fn profile_busy(&self) -> bool {
        !self.profile_ready || self.import_pending
    }

    pub(crate) fn has_pending_save(&self) -> bool {
        (self
            .pending_profile
            .as_ref()
            .is_some_and(|(_, _, create)| *create))
            || (self.save_revision > self.confirmed_revision
                && self.failed_revision != Some(self.save_revision))
    }

    pub(crate) fn has_failed_save(&self) -> bool {
        self.failed_profile.is_some()
            || (self.failed_revision == Some(self.save_revision) && self.save_revision != 0)
    }

    pub(crate) fn retry_save(&mut self) {
        if let Some((path, scope)) = self.failed_profile.take() {
            if scope == self.loaded.scope() {
                self.request_profile(path, true);
            }
            return;
        }
        if self.has_failed_save() {
            self.save_reader();
        }
    }

    pub(crate) fn keep_session_only(&mut self) {
        if !self.has_failed_save() {
            return;
        }
        if self.profile_path.take().is_some()
            && let Some(worker) = &self.worker
        {
            worker.deactivate();
        }
        self.discard_unsaved();
        self.persistence_label = "Session only · current choices remain in this session".into();
        self.profile_notice =
            Some("Local saving stopped. Current choices remain in this session.".into());
    }

    /// Called only after a user chooses a path in a save/open dialog. A new
    /// profile never replaces an existing file. Opening never merges choices.
    pub(crate) fn request_profile(&mut self, path: std::path::PathBuf, create: bool) {
        if self.profile_active() || self.profile_busy() {
            self.profile_notice =
                Some("A profile is already active or an operation is pending.".into());
            return;
        }
        if !create && self.reader.state() != Reader::default().state() {
            self.profile_notice =
                Some("Open progress in a fresh session. Current choices were kept.".into());
            return;
        }
        if !self.ensure_worker() {
            self.profile_notice =
                Some("Cannot start the local profile worker. Current choices were kept.".into());
            return;
        }
        let scope = self.loaded.scope();
        let request = worker::ProfileRequest {
            path: path.clone(),
            scope: scope.clone(),
            create,
            reader: self.reader.state(),
        };
        match self
            .worker
            .as_ref()
            .expect("worker started")
            .activate(request)
        {
            Ok(()) => {
                self.failed_profile = None;
                self.pending_profile = Some((path, scope, create));
                self.profile_ready = false;
                self.profile_notice = Some(
                    if create {
                        "Creating a private progress file…"
                    } else {
                        "Opening progress…"
                    }
                    .into(),
                );
            }
            Err(error) => {
                self.profile_notice = Some(format!("{error}. Current choices were kept."))
            }
        }
    }

    pub(crate) fn discard_unsaved(&mut self) {
        self.confirmed_revision = self.save_revision;
        self.failed_revision = None;
        self.failed_profile = None;
    }

    pub(crate) fn report_page(&self) -> siftivra_core::briefing::ReportPage {
        if self.filter != BriefingFilter::default() {
            return siftivra_core::briefing::ReportPage {
                cards: Vec::new(),
                total: 0,
                offset: 0,
            };
        }
        self.loaded
            .snapshot
            .report_page(self.as_of_ms(), self.report_offset, 20)
    }

    pub(crate) fn report_next(&mut self) {
        let page = self.report_page();
        if page.offset + page.cards.len() < page.total {
            self.report_offset = page.offset + page.cards.len();
            self.select_report_first();
        }
    }

    pub(crate) fn report_previous(&mut self) {
        self.report_offset = self.report_offset.saturating_sub(20);
        self.select_report_first();
    }

    fn select_report_first(&mut self) {
        if let Some(card) = self.report_page().cards.first() {
            self.select_update(card.update.key);
        }
    }

    pub(crate) fn poll_worker(&mut self) -> bool {
        let Some(worker) = self.worker.as_ref() else {
            return false;
        };
        let updates = worker.take_updates();
        let changed = updates.profile.is_some()
            || updates.imported.is_some()
            || updates.saved.is_some()
            || updates.activated.is_some();
        if let Some(profile) = updates.profile
            && self.profile_path.is_some()
        {
            self.profile_ready = true;
            match profile {
                Ok(reader) => {
                    if let Some(reader) = reader {
                        self.reader = reader;
                    }
                    self.persistence_label = "Local profile · ready".into();
                }
                Err(error) => {
                    self.profile_path = None;
                    self.persistence_label = format!("Session only · {error}");
                }
            }
        }
        if let Some(imported) = updates.imported {
            self.import_pending = false;
            let imported = imported.and_then(|loaded| {
                // Feed discovery times are generated per import. Reviewed JSON
                // versions, in contrast, must keep the same statement and metadata.
                if self.loaded.scope() == loaded.scope() && !loaded.dataset.starts_with("rss.") {
                    self.loaded
                        .snapshot
                        .validate_update_versions(&loaded.snapshot)
                        .map_err(|_| "A reviewed update changed without a new version")?;
                }
                Ok(loaded)
            });
            match imported {
                Ok(loaded) => {
                    self.replace_loaded(loaded);
                    self.error = None;
                    self.import_notice = Some("Local snapshot opened".into());
                }
                Err(error) => {
                    self.import_notice = Some(format!(
                        "Import failed: {error}. Current snapshot retained."
                    ))
                }
            }
        }
        if let Some((revision, result)) = updates.saved {
            if result.is_ok() {
                self.confirmed_revision = self.confirmed_revision.max(revision);
            }
            if revision == self.save_revision && self.profile_path.is_some() {
                self.persistence_label = match result {
                    Ok(()) => "Local profile · saved".into(),
                    Err(error) => {
                        self.failed_revision = Some(revision);
                        format!("Local profile · {error}; changes remain in this session")
                    }
                };
            }
        }
        if let Some(result) = updates.activated
            && let Some((path, scope, create)) = self.pending_profile.take()
        {
            self.profile_ready = true;
            match result {
                Ok(reader) if scope == self.loaded.scope() => {
                    if let Some(reader) = reader {
                        self.reader = reader;
                    }
                    self.profile_path = Some(path);
                    self.persistence_label = if create {
                        "Local profile · saved"
                    } else {
                        "Local profile · ready"
                    }
                    .into();
                    self.profile_notice = Some(
                        if create {
                            "Progress saved locally."
                        } else {
                            "Local progress opened."
                        }
                        .into(),
                    );
                    self.select_first();
                }
                Ok(_) => {
                    if let Some(worker) = &self.worker {
                        worker.deactivate();
                    }
                    self.profile_notice =
                        Some("The snapshot changed. The profile was left untouched.".into());
                }
                Err(error) => {
                    if create {
                        self.failed_profile = Some((path, scope));
                    }
                    self.profile_notice = Some(format!(
                        "{error}. Current choices were kept in this session."
                    ));
                }
            }
        }
        changed
    }
}
