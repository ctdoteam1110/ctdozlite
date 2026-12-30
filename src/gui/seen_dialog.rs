//! "Seen by" dialog opened by clicking the seen status label or viewer avatar strip.

use super::*;
use std::collections::HashSet;

struct SeenRow {
    name: String,
    avatar: Option<String>,
    time_label: Option<String>,
}

fn format_seen_time_hhmm(seen_ts_ms: i64) -> Option<String> {
    if seen_ts_ms <= 0 {
        return None;
    }
    let dt = chrono::DateTime::from_timestamp_millis(seen_ts_ms)?;
    Some(dt.with_timezone(&chrono::Local).format("%H:%M").to_string())
}

impl ZaloGuiApp {
    /// Renders the dialog listing users who have seen (and, for groups, not yet seen) a message.
    pub(super) fn render_seen_dialog(&mut self, ctx: &egui::Context, pal: &ThemePalette) {
        let Some((thread_id, msg_id)) = self.seen_dialog.clone() else {
            return;
        };
        if !crate::seen_state::should_display_seen_ui(
            self.settings.show_seen_status,
            self.settings.block_seen,
        ) {
            self.seen_dialog = None;
            return;
        }
        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            self.seen_dialog = None;
            return;
        }
        let Some(thread_idx) = self.threads.iter().position(|t| t.id == thread_id) else {
            self.seen_dialog = None;
            return;
        };
        let is_group = self.threads[thread_idx].is_group;
        let thread_name = self.threads[thread_idx].name.clone();
        let thread_avatar = self.threads[thread_idx].avatar.clone();
        let Some(msg) = self.threads[thread_idx]
            .messages
            .iter()
            .find(|m| m.id == msg_id)
            .cloned()
        else {
            self.seen_dialog = None;
            return;
        };

        if is_group
            && !self.group_members_map.contains_key(&thread_id)
            && self.fetching_group_members.insert(thread_id.clone())
        {
            if let Some(tx) = WORKER_TX.get() {
                let _ = tx.send(WorkerCmd::FetchGroupMembers {
                    group_id: thread_id.clone(),
                });
            }
        }

        let lang = self.ui_lang();
        let names = self.member_name_map_for_thread(&thread_id);
        let avatars = self.member_avatar_map_for_thread(&thread_id);

        let mut viewers = self.seen_tracker.viewers_for_message(&thread_id, msg.ts);
        if !is_group
            && viewers.is_empty()
            && msg.delivery == crate::message_model::DeliveryState::Read
        {
            viewers.push((thread_id.clone(), 0));
        }

        let mut seen_ids: HashSet<String> = HashSet::new();
        let mut seen_rows: Vec<SeenRow> = Vec::new();
        for (uid, seen_ts_ms) in viewers {
            seen_ids.insert(uid.clone());
            let (name, avatar) = if !is_group && uid == thread_id {
                let display = if thread_name.trim().is_empty() {
                    lang.seen_unknown_user().to_string()
                } else {
                    thread_name.clone()
                };
                (display, thread_avatar.clone())
            } else {
                let display = names
                    .get(&uid)
                    .cloned()
                    .unwrap_or_else(|| lang.seen_unknown_user().to_string());
                let ava = avatars.get(&uid).cloned();
                (display, ava)
            };
            seen_rows.push(SeenRow {
                name,
                avatar,
                time_label: format_seen_time_hhmm(seen_ts_ms),
            });
        }

        let mut unseen_rows: Vec<SeenRow> = Vec::new();
        if is_group {
            let mut unseen_ids: HashSet<String> = HashSet::new();
            let cached_members = self.group_members_map.get(&thread_id);
            let presentation_members = &self.threads[thread_idx].presentation.members;
            for m in cached_members
                .into_iter()
                .flatten()
                .chain(presentation_members.iter())
            {
                if m.id.is_empty()
                    || m.id == "0"
                    || (!self.user_uin.is_empty() && m.id == self.user_uin)
                    || seen_ids.contains(&m.id)
                    || !unseen_ids.insert(m.id.clone())
                {
                    continue;
                }
                let display = if !m.name.trim().is_empty() && m.name != m.id {
                    m.name.clone()
                } else {
                    names
                        .get(&m.id)
                        .cloned()
                        .unwrap_or_else(|| lang.seen_unknown_user().to_string())
                };
                unseen_rows.push(SeenRow {
                    name: display,
                    avatar: m.avatar.clone().or_else(|| avatars.get(&m.id).cloned()),
                    time_label: None,
                });
            }
            unseen_rows.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
        }

        let screen = ctx.content_rect();
        let dlg_w = (screen.width() - 24.0).max(240.0).min(340.0);
        let dlg_h = (screen.height() - 32.0).max(240.0).min(400.0);
        let mut open = true;
        egui::Window::new(lang.seen_dialog_title())
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .fixed_size(Vec2::new(dlg_w, dlg_h))
            .show(ctx, |ui| {
                egui::ScrollArea::vertical()
                    .max_height((dlg_h - 48.0).max(160.0))
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.label(
                            RichText::new(lang.seen_section_seen(seen_rows.len()))
                                .size(12.5)
                                .strong()
                                .color(pal.text_secondary),
                        );
                        ui.add_space(4.0);
                        if seen_rows.is_empty() {
                            ui.label(
                                RichText::new(lang.seen_no_detail_note())
                                    .size(12.0)
                                    .color(pal.text_muted),
                            );
                        } else {
                            for row in &seen_rows {
                                ui.horizontal(|ui| {
                                    let (av_rect, _) =
                                        ui.allocate_exact_size(Vec2::splat(30.0), Sense::hover());
                                    paint_user_avatar(
                                        ui.painter(),
                                        av_rect.center(),
                                        15.0,
                                        &row.name,
                                        false,
                                        row.avatar.as_deref(),
                                        &self.sticker_textures,
                                        &mut self.loading_stickers,
                                    );
                                    ui.add_space(6.0);
                                    ui.label(
                                        RichText::new(&row.name)
                                            .size(13.0)
                                            .color(pal.text_primary),
                                    );
                                    if let Some(ref ts_str) = row.time_label {
                                        ui.with_layout(
                                            Layout::right_to_left(Align::Center),
                                            |ui| {
                                                ui.label(
                                                    RichText::new(ts_str)
                                                        .size(11.5)
                                                        .color(pal.text_muted),
                                                );
                                            },
                                        );
                                    }
                                });
                                ui.add_space(4.0);
                            }
                        }

                        if is_group && !unseen_rows.is_empty() {
                            ui.add_space(6.0);
                            ui.separator();
                            ui.add_space(4.0);
                            ui.label(
                                RichText::new(lang.seen_section_unseen(unseen_rows.len()))
                                    .size(12.5)
                                    .strong()
                                    .color(pal.text_secondary),
                            );
                            ui.add_space(4.0);
                            for row in &unseen_rows {
                                ui.horizontal(|ui| {
                                    let (av_rect, _) =
                                        ui.allocate_exact_size(Vec2::splat(30.0), Sense::hover());
                                    paint_user_avatar(
                                        ui.painter(),
                                        av_rect.center(),
                                        15.0,
                                        &row.name,
                                        false,
                                        row.avatar.as_deref(),
                                        &self.sticker_textures,
                                        &mut self.loading_stickers,
                                    );
                                    ui.add_space(6.0);
                                    ui.label(
                                        RichText::new(&row.name)
                                            .size(13.0)
                                            .color(pal.text_secondary),
                                    );
                                });
                                ui.add_space(4.0);
                            }
                        }
                    });
            });
        if !open {
            self.seen_dialog = None;
        }
    }
}
