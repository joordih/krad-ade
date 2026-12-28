use super::{profile, Load, Menu, Model};
use crate::{
    features::notes as live_notes, features::review as live_review,
    features::settings as live_settings, Page,
};
use krad_domain::EnvironmentName;
use rune::Tx;
use std::path::PathBuf;

impl Model {
    fn poll_profile(&mut self, tx: &mut Tx) -> bool {
        let changed = self.profile.poll(tx);
        if changed {
            if let Load::Ready(profile) = &mut self.profile {
                self.creation.restore(profile);
                let initial = self.restore.is_none() && self.page == Page::Session;
                let restore = self.restore.take();
                if let Some((id, _)) = &restore {
                    if let Some(index) = profile.environments.iter().position(|env| &env.id == id) {
                        profile.active = index;
                    }
                }
                if let Some(env) = profile.environments.get(profile.active) {
                    self.group = restore
                        .filter(|(id, _)| *id == env.id)
                        .and_then(|(_, root)| env.groups.iter().position(|g| g.root == root))
                        .unwrap_or(env.selected_group);
                    if initial && env.groups.get(self.group).is_some() {
                        self.new_chat(tx);
                    }
                }
            }
        }
        changed
    }

    fn poll_projects(&mut self, tx: &mut Tx) -> bool {
        self.poll_workspace_close(tx)
            | self.poll_creation(tx)
            | self.poll_new_terminal(tx)
            | self.poll_archive(tx)
            | self.poll_closings(tx)
            | self.poll_cloud(tx)
            | self.poll_transfer(tx)
            | self.poll_activation(tx)
            | self.poll_templates(tx)
    }
    #[cfg(test)]
    pub(crate) fn poll(&mut self, tx: &mut Tx) -> bool {
        self.poll_with_search(tx, false)
    }
    fn poll_panels(&mut self, tx: &mut Tx) -> bool {
        self.poll_subagents(tx) | self.poll_artifacts(tx)
    }

    pub(crate) fn poll_with_search(&mut self, tx: &mut Tx, searching: bool) -> bool {
        if matches!(self.profile, Load::Idle) {
            self.profile.start(profile::load);
        }
        if (matches!(self.page, Page::Settings | Page::Editor) || self.menu == Menu::Attention)
            && matches!(self.settings, Load::Idle)
        {
            self.settings.start(live_settings::load);
        }
        let settings_changed = self.settings.poll(tx) | self.poll_update_check(tx);
        let changed = self.poll_profile(tx);
        if self.page == Page::Session {
            self.settle_selection();
        }
        let created = self.poll_projects(tx) | self.poll_side_panel(tx) | self.poll_folds(tx);
        let key = self.chat_key();
        let live_changed =
            self.bridge
                .poll(&mut self.chat, key, matches!(self.profile, Load::Ready(_)));
        let created = created | self.poll_sessions();
        let live_changed = self.bridge.poll_neighbors(tx) || live_changed;
        let context_changed =
            self.page == Page::Session && self.detail.poll_context(&self.bridge, tx);
        let live_changed = context_changed
            | self.sync_terminal_preferences()
            | self.poll_mark(tx)
            | self.poll_sizes(tx)
            | self.poll_panes(tx)
            | self.sync_chat_folder()
            | self.chat.advance_text(tx)
            | self.chat.expire_copy(std::time::Instant::now())
            | self.poll_voice(tx)
            | self.poll_suggest(tx)
            | self.poll_panels(tx)
            | self.poll_message_edit()
            | self.poll_fork(tx)
            || live_changed;
        let appearance_changed = self.sync_appearance(tx);
        let preferences_changed = self.poll_switch() | self.sync_new_chat();
        let folder_changed = self.poll_folder(tx)
            | self.poll_rename(tx)
            | self.poll_closed_shell(tx)
            | self.poll_removal(tx);
        let inbox_changed = self.poll_inbox();
        let companions_changed = crate::COMPANIONS_ENABLED && self.poll_companions();
        let variants_changed = self.poll_variants(tx);
        if changed || created || folder_changed || companions_changed || variants_changed {
            if let Some(search) = &mut self.search {
                search.invalidate();
            }
        }
        let settings_live = self.sync_settings(tx) | self.sync_usage(tx);
        let notes_changed = self.poll_remote_files(tx, searching)
            | self.poll_browser(tx)
            | self.poll_notes(tx, searching);
        let transcript_changed =
            self.ensure_terminals(tx) | self.poll_detail(tx) | self.poll_panel_shell(tx);
        let scope = self
            .environment()
            .filter(|env| env.local)
            .and_then(|env| self.group().map(|g| (env.id.clone(), g.root.clone())));
        let review_changed = self.poll_review(scope.as_ref(), tx);
        if let Some((project, link)) = self.remote_files.ready() {
            self.drafts.remote_scope(project, link);
        } else {
            self.drafts.scope(scope, self.bridge.connected());
        }
        let editor_synced = self.sync_editor() | self.poll_toolchain(tx);
        if self.page == Page::Editor {
            self.editor.sync_documents(&mut self.drafts);
        } else {
            self.session_file.sync_document(&mut self.drafts);
        }
        let mut saved = Vec::new();
        let edits_changed = self.poll_drafts(&mut saved, tx);
        let editor_changed = self.poll_editor(tx);
        let extensions_changed = self.poll_extension_programs(&saved, tx);
        self.connect_shown_remote();
        live_changed
            || appearance_changed
            || preferences_changed
            || folder_changed
            || inbox_changed
            || variants_changed
            || companions_changed
            || review_changed
            || created
            || edits_changed
            || notes_changed
            || changed
            || editor_changed
            || transcript_changed
            || settings_live
            || extensions_changed
            || settings_changed
            || editor_synced
    }
    fn poll_drafts(&mut self, saved: &mut Vec<PathBuf>, tx: &mut Tx) -> bool {
        let root = self.drafts.project_root().map(std::path::Path::to_owned);
        self.drafts.poll(tx, |path, text| {
            saved.extend(root.as_ref().map(|root| root.join(path)));
            if self.remote_files.ready().is_some() == self.editor.is_remote() {
                self.editor.reload_saved(path, text);
            }
            if let Load::Ready(notes) = &mut self.notes {
                notes.reload_saved(path, text);
            }
        })
    }

    fn poll_editor(&mut self, tx: &mut Tx) -> bool {
        if self.page == Page::Editor && self.editor_project().is_some() {
            let root = self
                .group()
                .map(|g| g.root.clone())
                .filter(|path| krad_domain::is_rooted(path));
            let session = self.session.and_then(|i| self.group()?.sessions.get(i)?.id);
            let link = self.project_files().map(|(_, link)| link);
            root.is_some_and(|path| {
                let moved = self
                    .editor
                    .track_location(&path, session, &mut self.drafts, tx);
                self.editor.poll(&path, tx)
                    | self.editor.finish_fix(&mut self.drafts)
                    | self.editor.poll_mention(link, &self.drafts, tx)
                    | moved
            })
        } else {
            if self.page != Page::Editor {
                self.editor.forget_mention();
            }
            false
        }
    }

    fn sync_terminal_preferences(&mut self) -> bool {
        let mut changed = false;
        let (mode, font) = self.bridge.terminal_preferences();
        for terminal in [&mut self.detail.terminal, &mut self.detail.split.terminal] {
            changed |= terminal.copy_mode != *mode;
            terminal.copy_mode = *mode;
            if &terminal.font != font {
                terminal.font.clone_from(font);
                changed = true;
            }
        }
        changed
    }

    fn sync_settings(&mut self, tx: &mut Tx) -> bool {
        let place = self.library_place();
        let remote = self.environment().and_then(|env| {
            let host = self.bridge.workspace_host(&env.id);
            host.is_remote_shell()
                .then(|| (EnvironmentName::new(env.id.clone()), host.clone()))
        });
        let is_menu_open = self.detail.tools_open();
        let Load::Ready(model) = &mut self.settings else {
            return false;
        };
        model.look_at(remote);
        let requested = self.settings_requested.take();
        if let Some(page) = requested {
            model.show(page);
        }
        let changed = self.bridge.poll_settings(model)
            | requested.is_some()
            | ((is_menu_open || self.page == Page::Settings)
                && model.poll_library(place, is_menu_open, &self.bridge, tx))
            | model.poll_mcp(tx)
            | model.poll_installer(
                self.bridge.profile_dir.as_deref(),
                self.page == Page::Settings,
                tx,
            );
        (self.page == Page::Settings
            && (model.poll_themes(tx) | model.poll_fonts(tx) | model.poll_extensions(tx)))
            || changed
    }
    fn sync_appearance(&mut self, tx: &mut Tx) -> bool {
        self.bridge.apply_fonts(tx);
        let environment = match &self.profile {
            Load::Ready(profile) => profile
                .environments
                .get(profile.active)
                .map(|env| env.id.as_str()),
            _ => None,
        };
        self.display.sync(
            self.bridge.appearance(),
            self.bridge
                .read_only()
                .then_some(crate::runtime::connection::offline_theme),
            environment,
            tx,
        )
    }
    fn poll_review(&mut self, scope: Option<&(String, std::path::PathBuf)>, tx: &mut Tx) -> bool {
        let target = scope
            .filter(|(_, root)| self.page == Page::Review && root.is_absolute())
            .map(|(id, root)| live_review::Target {
                environment: krad_domain::EnvironmentName::new(id.clone()),
                root: root.clone(),
                harness: self.bridge.workspace_harness(id),
            });
        if self.page == Page::Review && self.restore.is_some() {
            self.bridge.pause_review(&mut self.review)
        } else {
            self.bridge.poll_review(&mut self.review, target, tx)
        }
    }
    fn poll_notes(&mut self, tx: &mut Tx, searching: bool) -> bool {
        if self.page != Page::Notes && !searching {
            if matches!(self.notes, Load::Pending(_) | Load::Failed(_)) {
                self.reset_notes();
            }
            return false;
        }
        if matches!(self.notes, Load::Idle) && searching && self.page != Page::Notes {
            if let Some((project, link)) = self.project_files().filter(|(_, l)| !l.is_local()) {
                let visible = std::sync::Arc::downgrade(&self.notes_owner);
                self.notes
                    .start(move || live_notes::load_remote(&link, &project.root, &visible));
            }
        }
        if matches!(self.notes, Load::Idle) && self.environment().is_some_and(|env| env.local) {
            if let Some(group) = self.group().filter(|g| g.root.is_absolute()) {
                let root = group.root.clone();
                let visible = std::sync::Arc::downgrade(&self.notes_owner);
                self.notes
                    .start(move || live_notes::load_visible(&root, &visible));
            }
        }
        self.notes.poll(tx)
            | (self.page == Page::Notes
                && self.notes_mut().is_some_and(|notes| notes.poll_images(tx)))
    }

    pub(super) fn poll_detail(&mut self, tx: &mut Tx) -> bool {
        let git_access = self.changes_access();
        let selected = self.selected();
        let fallback =
            self.bridge.read_only() || self.chat_key().is_none() || self.bridge.chat_failed();
        if self.split_views == 0 || selected.is_none() || !self.bridge.connected() {
            self.detail.split.terminal.disconnect();
        }
        if selected.is_none() && self.detail.terminal.connected() {
            self.detail.terminal.disconnect();
        }
        if let Load::Ready(p) = &self.profile {
            p.environments.get(p.active).is_some_and(|env| {
                env.groups.get(self.group).is_some_and(|group| {
                    selected
                        .and_then(|index| group.sessions.get(index))
                        .is_some_and(|session| {
                            let changed = self.page == Page::Session
                                && self.chat_covers == 0
                                && (self.detail.poll(session, fallback, self.chat.window(), tx)
                                    | self.session_file.poll(tx));
                            let host = self.bridge.workspace_host(&env.id);
                            let connected = self.bridge.connected()
                                && (env.local
                                    || (matches!(self.page, Page::Session | Page::Editor)
                                        && self
                                            .bridge
                                            .ssh_state(env)
                                            .is_some_and(krad_protocol::HostState::is_connected)));
                            if !connected && self.split_views > 0 {
                                self.detail.split.terminal.disconnect();
                            }
                            let split_changed = (self.page == Page::Session
                                || self.detail.split.editor.is_some())
                                && self.split_views > 0
                                && connected
                                && self.detail.poll_split(
                                    host,
                                    env,
                                    group,
                                    session,
                                    |query| self.bridge.terminal(query),
                                    tx,
                                );
                            let terminal_changed = if self.terminal_views > 0 && connected {
                                self.detail.poll_terminal(
                                    host,
                                    env,
                                    group,
                                    session,
                                    |query| self.bridge.terminal(query),
                                    tx,
                                )
                            } else {
                                self.detail.terminal.disconnect();
                                false
                            };
                            let searched = self.terminal_views > 0
                                && self.detail.poll_terminal_search(session, tx);
                            git_access.is_some_and(|access| {
                                self.detail.poll_changes(access, group, session, tx)
                            }) || searched
                                || split_changed
                                || terminal_changed
                                || changed
                        })
                })
            })
        } else {
            false
        }
    }
}
