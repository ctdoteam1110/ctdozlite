//! Group poll card, detail/voters modal, and create-poll dialog matching Zalo PC/Web.
//!
//! The card is drawn under the newest message of a poll in the conversation, as Zalo Web
//! does (`re-notes/44_group_poll.md`). Network calls go through `WorkerCmd::{FetchPoll,
//! VotePoll, CreatePoll, AddPollOption, LockPoll, FetchGroupPolls}`.

use super::*;
use crate::poll::{CreatePollInput, PollDetail, PollOption, VoteBlock};

/// Per-poll UI state, keyed by poll id in `ZaloGuiApp::polls`.
#[derive(Debug, Default)]
pub(crate) struct PollCardState {
    pub(crate) detail: Option<PollDetail>,
    pub(crate) loading: bool,
    pub(crate) error: Option<String>,
    /// Selection being edited; `None` shows the user's current votes.
    pub(crate) draft: Option<Vec<i64>>,
    pub(crate) voting: bool,
    /// Newest poll event timestamp the loaded detail reflects. A newer vote or create event
    /// in the conversation triggers a refetch, which keeps counts live.
    pub(crate) seen_event_ts: i64,
    /// Inline "+ Thêm phương án" input expanded state.
    pub(crate) adding_option_open: bool,
    pub(crate) new_option_draft: String,
    pub(crate) adding_option: bool,
    /// Two-step lock confirmation and in-flight flag.
    pub(crate) confirm_lock: bool,
    pub(crate) locking: bool,
}

impl PollCardState {
    /// The selection the card shows: the draft, else the user's votes.
    pub(crate) fn shown_selection(&self, my_uid: &str) -> Vec<i64> {
        match (&self.draft, &self.detail) {
            (Some(d), _) => d.clone(),
            (None, Some(detail)) => detail.my_choices(my_uid),
            (None, None) => Vec::new(),
        }
    }

    /// Whether the card needs a (re)fetch for a conversation whose newest event of this
    /// poll is at `latest_event_ts`.
    pub(crate) fn needs_fetch(&self, latest_event_ts: i64) -> bool {
        if self.loading || self.voting || self.adding_option || self.locking {
            return false;
        }
        if self.detail.is_none() && self.error.is_none() {
            return true;
        }
        latest_event_ts > self.seen_event_ts
    }
}

/// Modal state for creating a new group poll (`/api/poll/create`).
#[derive(Debug, Clone)]
pub(crate) struct CreatePollModalState {
    pub(crate) group_id: String,
    pub(crate) group_name: String,
    pub(crate) question: String,
    pub(crate) options: Vec<String>,
    pub(crate) allow_multi_choices: bool,
    pub(crate) allow_add_new_option: bool,
    pub(crate) is_anonymous: bool,
    pub(crate) is_hide_vote_preview: bool,
    pub(crate) pin_act: bool,
    /// 0 = none, 1 = 1h, 2 = 3h, 3 = 24h, 4 = 3d.
    pub(crate) expire_preset: usize,
    pub(crate) submitting: bool,
    pub(crate) error: Option<String>,
}

impl CreatePollModalState {
    /// Initialize a new create-poll form for `group_id` with Zalo-like defaults.
    pub(crate) fn new(group_id: String, group_name: String) -> Self {
        Self {
            group_id,
            group_name,
            question: String::new(),
            options: vec![String::new(), String::new()],
            allow_multi_choices: true,
            allow_add_new_option: true,
            is_anonymous: false,
            is_hide_vote_preview: false,
            pin_act: false,
            expire_preset: 0,
            submitting: false,
            error: None,
        }
    }

    fn expired_time_ms(&self, now_ms: i64) -> i64 {
        let delta_sec: i64 = match self.expire_preset {
            1 => 3600,
            2 => 3 * 3600,
            3 => 24 * 3600,
            4 => 3 * 24 * 3600,
            _ => 0,
        };
        if delta_sec <= 0 {
            0
        } else {
            now_ms.saturating_add(delta_sec.saturating_mul(1000))
        }
    }
}

/// What the user did on a poll card this frame.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum PollCardAction {
    Fetch,
    Toggle(i64),
    Submit(Vec<i64>),
    CancelDraft,
    OpenDetail(String),
    ToggleAddOption,
    UpdateNewOption(String),
    SubmitNewOption(String),
    RequestLock,
    ConfirmLock,
    CancelLock,
}

/// Member display names, avatar URLs, and texture cache used when painting poll voters.
pub(super) struct PollVoterMedia<'a> {
    pub names: &'a HashMap<String, String>,
    pub avatars: &'a HashMap<String, String>,
    pub textures: &'a HashMap<String, TextureHandle>,
    pub loading: &'a mut HashSet<String>,
}

/// Pack voter pill widths into wrapped rows within `max_row_width` without shrinking full names.
pub fn pack_voter_pill_rows(
    pill_widths: &[f32],
    max_row_width: f32,
    gap_x: f32,
) -> Vec<Vec<usize>> {
    let limit = max_row_width.max(1.0);
    let gap = gap_x.max(0.0);
    let mut rows: Vec<Vec<usize>> = Vec::new();
    let mut current: Vec<usize> = Vec::new();
    let mut used = 0.0_f32;
    for (idx, &raw_w) in pill_widths.iter().enumerate() {
        let w = raw_w.max(0.0).min(limit);
        let need = if current.is_empty() { w } else { gap + w };
        if !current.is_empty() && used + need > limit + 0.5 {
            rows.push(std::mem::take(&mut current));
            used = 0.0;
        }
        if current.is_empty() {
            used = w;
        } else {
            used += gap + w;
        }
        current.push(idx);
    }
    if !current.is_empty() {
        rows.push(current);
    }
    rows
}

fn insert_member_avatar(map: &mut HashMap<String, String>, uid: &str, avatar: Option<&str>) {
    let Some(raw) = avatar.map(str::trim) else {
        return;
    };
    if uid.is_empty() || raw.is_empty() || raw.starts_with("multi:") {
        return;
    }
    map.entry(uid.to_string()).or_insert_with(|| raw.to_string());
}

impl ZaloGuiApp {
    /// Apply one frame's poll card fetches and clicks: update state, then send the worker
    /// commands. `fetches` carries the newest event timestamp each fetch will reflect.
    pub(super) fn apply_poll_ui(
        &mut self,
        fetches: Vec<(String, i64)>,
        actions: Vec<(String, PollCardAction)>,
    ) {
        let send = |cmd: WorkerCmd| {
            if let Some(tx) = WORKER_TX.get() {
                let _ = tx.send(cmd);
            }
        };
        for (poll_id, ts) in fetches {
            let st = self.polls.entry(poll_id.clone()).or_default();
            st.loading = true;
            st.seen_event_ts = st.seen_event_ts.max(ts);
            send(WorkerCmd::FetchPoll { poll_id });
        }
        for (poll_id, action) in actions {
            match action {
                PollCardAction::OpenDetail(thread_id) => {
                    self.poll_detail_modal = Some((thread_id, poll_id.clone()));
                    let st = self.polls.entry(poll_id.clone()).or_default();
                    if !st.loading && !st.voting {
                        st.loading = true;
                        send(WorkerCmd::FetchPoll { poll_id });
                    }
                    continue;
                }
                _ => {}
            }
            let st = self.polls.entry(poll_id.clone()).or_default();
            match action {
                PollCardAction::Fetch => {
                    st.loading = true;
                    st.error = None;
                    send(WorkerCmd::FetchPoll { poll_id });
                }
                PollCardAction::Toggle(id) => {
                    let Some(detail) = st.detail.as_ref() else {
                        continue;
                    };
                    let multi = detail.allow_multi_choices;
                    let current = detail.my_choices(&self.user_uin);
                    let draft = st.draft.get_or_insert(current);
                    crate::poll::toggle_choice(draft, id, multi);
                }
                PollCardAction::Submit(option_ids) => {
                    st.voting = true;
                    send(WorkerCmd::VotePoll {
                        poll_id,
                        option_ids,
                    });
                }
                PollCardAction::CancelDraft => st.draft = None,
                PollCardAction::ToggleAddOption => {
                    st.adding_option_open = !st.adding_option_open;
                    if !st.adding_option_open {
                        st.new_option_draft.clear();
                    }
                }
                PollCardAction::UpdateNewOption(text) => {
                    st.new_option_draft = text;
                }
                PollCardAction::SubmitNewOption(content) => {
                    let clean = content.trim().to_string();
                    if clean.is_empty() || st.adding_option {
                        continue;
                    }
                    let voted_ids = st.shown_selection(&self.user_uin);
                    st.adding_option = true;
                    send(WorkerCmd::AddPollOption {
                        poll_id,
                        content: clean,
                        voted_option_ids: voted_ids,
                    });
                }
                PollCardAction::RequestLock => {
                    st.confirm_lock = true;
                }
                PollCardAction::CancelLock => {
                    st.confirm_lock = false;
                }
                PollCardAction::ConfirmLock => {
                    if st.locking {
                        continue;
                    }
                    st.locking = true;
                    st.confirm_lock = false;
                    send(WorkerCmd::LockPoll { poll_id });
                }
                PollCardAction::OpenDetail(_) => {}
            }
        }
    }

    /// Build a `uid -> display_name` map for a group thread from all known member sources.
    pub(super) fn member_name_map_for_thread(&self, thread_id: &str) -> HashMap<String, String> {
        let mut names: HashMap<String, String> = HashMap::new();
        if let Some(members) = self.group_members_map.get(thread_id) {
            for m in members {
                if !m.id.is_empty() && !m.name.trim().is_empty() && m.name != m.id {
                    names.insert(m.id.clone(), m.name.clone());
                }
            }
        }
        if let Some(t) = self.threads.iter().find(|t| t.id == thread_id) {
            for m in &t.presentation.members {
                if !m.id.is_empty() && !m.name.trim().is_empty() && m.name != m.id {
                    names.entry(m.id.clone()).or_insert_with(|| m.name.clone());
                }
            }
            for m in &t.messages {
                if let Some(uid) = crate::chat::sidebar_sender_id(m) {
                    if !m.sender.trim().is_empty() && m.sender != uid {
                        names.entry(uid).or_insert_with(|| m.sender.clone());
                    }
                }
            }
        }
        for t in &self.threads {
            if !t.is_group && !t.id.is_empty() && !t.name.trim().is_empty() && t.name != t.id {
                names.entry(t.id.clone()).or_insert_with(|| t.name.clone());
            }
        }
        if !self.user_uin.is_empty() && !self.user_name.trim().is_empty() {
            names
                .entry(self.user_uin.clone())
                .or_insert_with(|| self.user_name.clone());
        }
        names
    }

    /// Build a `uid -> avatar_url` map for a group thread from all known member sources.
    pub(super) fn member_avatar_map_for_thread(&self, thread_id: &str) -> HashMap<String, String> {
        let mut avatars: HashMap<String, String> = HashMap::new();
        if let Some(members) = self.group_members_map.get(thread_id) {
            for m in members {
                insert_member_avatar(&mut avatars, &m.id, m.avatar.as_deref());
            }
        }
        if let Some(t) = self.threads.iter().find(|t| t.id == thread_id) {
            for m in &t.presentation.members {
                insert_member_avatar(&mut avatars, &m.id, m.avatar.as_deref());
            }
        }
        for t in &self.threads {
            if !t.is_group {
                insert_member_avatar(&mut avatars, &t.id, t.avatar.as_deref());
            }
        }
        insert_member_avatar(&mut avatars, &self.user_uin, self.user_avatar.as_deref());
        avatars
    }

    /// Render the Zalo-style "Chi tiết bình chọn" modal showing full voter breakdowns,
    /// voting controls, adding new options, and creator lock action.
    pub(super) fn render_poll_detail_modal(&mut self, ctx: &egui::Context, pal: &ThemePalette) {
        let Some((thread_id, poll_id)) = self.poll_detail_modal.clone() else {
            return;
        };
        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            self.poll_detail_modal = None;
            return;
        }
        if !self.group_members_map.contains_key(&thread_id)
            && self.fetching_group_members.insert(thread_id.clone())
        {
            if let Some(tx) = WORKER_TX.get() {
                let _ = tx.send(WorkerCmd::FetchGroupMembers {
                    group_id: thread_id.clone(),
                });
            }
        }
        let names = self.member_name_map_for_thread(&thread_id);
        let avatars = self.member_avatar_map_for_thread(&thread_id);
        let my_uid = self.user_uin.clone();
        let now_ms = crate::login::unix_now().saturating_mul(1000);
        let mut close_requested = false;
        let mut pending_action: Option<PollCardAction> = None;

        let screen = ctx.content_rect();
        let max_w = (screen.width() - 36.0).max(320.0).min(480.0);
        let max_h = (screen.height() - 64.0).max(280.0).min(620.0);
        let inner_w = (max_w - 32.0).max(260.0);
        egui::Area::new(Id::new("poll_detail_modal_backdrop"))
            .order(egui::Order::Middle)
            .fixed_pos(screen.min)
            .show(ctx, |ui| {
                let (bg_rect, bg_resp) =
                    ui.allocate_exact_size(screen.size(), Sense::click());
                ui.painter().rect_filled(
                    bg_rect,
                    CornerRadius::ZERO,
                    Color32::from_black_alpha(if pal.is_dark { 150 } else { 95 }),
                );
                if bg_resp.clicked() {
                    close_requested = true;
                }
            });
        egui::Window::new("Chi tiết bình chọn")
            .order(egui::Order::Foreground)
            .title_bar(false)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .fixed_size(Vec2::new(max_w, 0.0))
            .max_width(max_w)
            .frame(
                egui::Frame::NONE
                    .fill(pal.bg_elevated)
                    .corner_radius(CornerRadius::same(12))
                    .stroke(Stroke::new(1.0_f32, pal.border))
                    .shadow(egui::epaint::Shadow {
                        offset: [0, 12],
                        blur: 32,
                        spread: 2,
                        color: Color32::from_black_alpha(if pal.is_dark { 150 } else { 45 }),
                    })
                    .inner_margin(Margin::same(16)),
            )
            .show(ctx, |ui| {
                ui.set_width(inner_w);
                ui.set_max_width(inner_w);
                ui.set_max_height(max_h);
                ui.horizontal(|ui| {
                    draw_poll_badge_icon(ui, pal);
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new("Chi tiết bình chọn")
                            .size(15.0)
                            .strong()
                            .color(pal.text_primary),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let (xr, xresp) =
                            ui.allocate_exact_size(Vec2::splat(26.0), Sense::click());
                        if xresp.hovered() {
                            ui.painter().rect_filled(xr, CornerRadius::same(6), pal.bg_hover);
                        }
                        draw_lucide_icon(
                            ui.painter(),
                            xr.center(),
                            lucide::X,
                            14.0,
                            pal.text_secondary,
                        );
                        if xresp
                            .on_hover_cursor(CursorIcon::PointingHand)
                            .on_hover_text("Đóng (Esc)")
                            .clicked()
                        {
                            close_requested = true;
                        }
                        let (rr, rresp) =
                            ui.allocate_exact_size(Vec2::splat(26.0), Sense::click());
                        if rresp.hovered() {
                            ui.painter().rect_filled(rr, CornerRadius::same(6), pal.bg_hover);
                        }
                        draw_lucide_icon(
                            ui.painter(),
                            rr.center(),
                            lucide::REFRESH,
                            13.0,
                            pal.text_secondary,
                        );
                        if rresp
                            .on_hover_cursor(CursorIcon::PointingHand)
                            .on_hover_text("Làm mới kết quả")
                            .clicked()
                        {
                            pending_action = Some(PollCardAction::Fetch);
                        }
                    });
                });
                ui.add_space(8.0);
                ui.separator();
                ui.add_space(8.0);

                let st_ref = self.polls.get(&poll_id);
                let detail = st_ref.and_then(|s| s.detail.as_ref());
                match (st_ref, detail) {
                    (Some(st), Some(d)) => {
                        ui.add(
                            egui::Label::new(
                                RichText::new(d.question.trim())
                                    .size(15.5)
                                    .strong()
                                    .color(pal.text_primary),
                            )
                            .wrap(),
                        );
                        ui.add_space(4.0);
                        let creator_label = resolve_voter_name(&d.creator, &names, &my_uid);
                        let mut meta_parts: Vec<String> = Vec::new();
                        if !d.creator.is_empty() {
                            meta_parts.push(format!("Tạo bởi {creator_label}"));
                        }
                        if d.created_time > 0 {
                            let created = format_deadline(d.created_time);
                            if !created.is_empty() {
                                meta_parts.push(created);
                            }
                        }
                        if d.expired_time > 0 {
                            let dl = format_deadline(d.expired_time);
                            if !dl.is_empty() {
                                meta_parts.push(format!("Hạn: {dl}"));
                            }
                        }
                        if !meta_parts.is_empty() {
                            ui.label(
                                RichText::new(meta_parts.join(" · "))
                                    .size(11.5)
                                    .color(pal.text_muted),
                            );
                        }
                        let mut tags: Vec<&str> = Vec::new();
                        if d.allow_multi_choices {
                            tags.push("Chọn nhiều phương án");
                        } else {
                            tags.push("Chọn 1 phương án");
                        }
                        if d.allow_add_new_option {
                            tags.push("Cho phép thêm phương án");
                        }
                        if d.is_anonymous {
                            tags.push("Ẩn danh");
                        }
                        if d.is_hide_vote_preview {
                            tags.push("Ẩn kết quả trước khi vote");
                        }
                        ui.label(
                            RichText::new(tags.join(" · "))
                                .size(11.0)
                                .color(pal.text_secondary),
                        );
                        ui.add_space(10.0);

                        let block = d.vote_block(&my_uid, now_ms);
                        let hidden = d.results_hidden(&my_uid);
                        let selection = st.shown_selection(&my_uid);
                        let max_votes = d.options.iter().map(|o| o.votes).max().unwrap_or(0).max(1);
                        let total_votes = d.vote_total().max(1);
                        let can_click = block.is_none() && !st.voting && !st.locking;
                        let scroll_h = (max_h - 210.0).max(140.0).min(360.0);

                        let mut voter_media = PollVoterMedia {
                            names: &names,
                            avatars: &avatars,
                            textures: &self.sticker_textures,
                            loading: &mut self.loading_stickers,
                        };
                        egui::ScrollArea::vertical()
                            .id_salt("poll_detail_options_scroll")
                            .max_width(inner_w)
                            .max_height(scroll_h)
                            .min_scrolled_height(scroll_h)
                            .auto_shrink([false, true])
                            .show(ui, |ui| {
                                let row_w = (inner_w - 14.0).max(200.0);
                                ui.set_width(row_w);
                                ui.set_max_width(row_w);
                                for opt in &d.options {
                                    let selected = selection.contains(&opt.id);
                                    if render_option_bar(
                                        ui,
                                        opt,
                                        selected,
                                        can_click,
                                        hidden,
                                        d.allow_multi_choices,
                                        d.is_anonymous,
                                        max_votes,
                                        total_votes,
                                        row_w,
                                        &my_uid,
                                        &mut voter_media,
                                        pal,
                                    ) {
                                        pending_action = Some(PollCardAction::Toggle(opt.id));
                                    }
                                    if !hidden && !d.is_anonymous && !opt.voters.is_empty() {
                                        ui.add_space(5.0);
                                        render_wrapped_voter_pills(
                                            ui,
                                            &opt.voters,
                                            row_w,
                                            &my_uid,
                                            &mut voter_media,
                                            pal,
                                        );
                                    }
                                    ui.add_space(8.0);
                                }
                            });

                        if d.allow_add_new_option && block.is_none() {
                            ui.add_space(4.0);
                            if let Some(a) = render_inline_add_option(ui, st, pal) {
                                pending_action = Some(a);
                            }
                        }

                        ui.add_space(8.0);
                        ui.separator();
                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            let is_creator = !my_uid.is_empty() && d.creator == my_uid;
                            if is_creator && !d.closed {
                                if st.locking {
                                    ui.spinner();
                                } else if st.confirm_lock {
                                    ui.label(
                                        RichText::new("Khoá bình chọn?")
                                            .size(11.5)
                                            .color(pal.danger_text),
                                    );
                                    if ui
                                        .add(
                                            egui::Button::new(
                                                RichText::new("Khoá ngay")
                                                    .size(11.5)
                                                    .color(Color32::WHITE),
                                            )
                                            .fill(pal.danger)
                                            .corner_radius(CornerRadius::same(6)),
                                        )
                                        .on_hover_cursor(CursorIcon::PointingHand)
                                        .clicked()
                                    {
                                        pending_action = Some(PollCardAction::ConfirmLock);
                                    }
                                    if ui.small_button("Huỷ").clicked() {
                                        pending_action = Some(PollCardAction::CancelLock);
                                    }
                                } else if ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new(format!("{} Khoá bình chọn", lucide::LOCK))
                                                .size(12.0)
                                                .color(pal.danger_text),
                                        )
                                        .fill(pal.bg_input_track)
                                        .corner_radius(CornerRadius::same(8)),
                                    )
                                    .on_hover_cursor(CursorIcon::PointingHand)
                                    .clicked()
                                {
                                    pending_action = Some(PollCardAction::RequestLock);
                                }
                            } else {
                                ui.label(
                                    RichText::new(poll_summary_text(d, hidden))
                                        .size(12.0)
                                        .color(pal.text_secondary),
                                );
                            }

                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new("Đóng")
                                                .size(12.5)
                                                .color(pal.text_primary),
                                        )
                                        .fill(pal.bg_input_track)
                                        .corner_radius(CornerRadius::same(8)),
                                    )
                                    .on_hover_cursor(CursorIcon::PointingHand)
                                    .clicked()
                                {
                                    close_requested = true;
                                }
                                if st.voting {
                                    ui.spinner();
                                } else if let Some(b) = block {
                                    ui.label(
                                        RichText::new(b.label())
                                            .size(11.5)
                                            .color(pal.text_muted),
                                    );
                                } else {
                                    let current = d.my_choices(&my_uid);
                                    let changed =
                                        crate::poll::selection_changed(&selection, &current);
                                    let label = if current.is_empty() {
                                        "Bình chọn"
                                    } else {
                                        "Đổi lựa chọn"
                                    };
                                    let btn = egui::Button::new(
                                        RichText::new(label).size(12.5).strong().color(
                                            if changed {
                                                pal.primary_fg
                                            } else {
                                                pal.text_muted
                                            },
                                        ),
                                    )
                                    .fill(if changed {
                                        pal.primary
                                    } else {
                                        pal.bg_input_track
                                    })
                                    .corner_radius(CornerRadius::same(8));
                                    if ui
                                        .add_enabled(changed, btn)
                                        .on_hover_cursor(CursorIcon::PointingHand)
                                        .clicked()
                                    {
                                        pending_action =
                                            Some(PollCardAction::Submit(selection.clone()));
                                    }
                                }
                            });
                        });
                    }
                    (Some(st), None) if st.error.is_some() => {
                        ui.label(
                            RichText::new(format!(
                                "Không tải được bình chọn: {}",
                                st.error.as_deref().unwrap_or_default()
                            ))
                            .size(12.5)
                            .color(pal.danger_text),
                        );
                        ui.add_space(8.0);
                        if ui.button("Thử lại").clicked() {
                            pending_action = Some(PollCardAction::Fetch);
                        }
                    }
                    _ => {
                        ui.horizontal(|ui| {
                            ui.spinner();
                            ui.label(
                                RichText::new("Đang tải chi tiết bình chọn…")
                                    .size(12.5)
                                    .color(pal.text_secondary),
                            );
                        });
                    }
                }
            });

        if let Some(a) = pending_action {
            self.apply_poll_ui(Vec::new(), vec![(poll_id, a)]);
        }
        if close_requested {
            self.poll_detail_modal = None;
        }
    }

    /// Render the Zalo-style "Tạo bình chọn" modal for group chats (`/api/poll/create`).
    pub(super) fn render_create_poll_modal(&mut self, ctx: &egui::Context, pal: &ThemePalette) {
        let Some(mut modal) = self.create_poll_modal.take() else {
            return;
        };
        if ctx.input(|i| i.key_pressed(Key::Escape)) && !modal.submitting {
            return;
        }
        let mut keep_open = true;
        let mut submit_now = false;
        let screen = ctx.content_rect();
        let max_w = (screen.width() - 36.0).max(320.0).min(460.0);
        let max_h = (screen.height() - 48.0).max(280.0).min(680.0);
        let inner_w = (max_w - 36.0).max(260.0);

        egui::Area::new(Id::new("create_poll_modal_backdrop"))
            .order(egui::Order::Middle)
            .fixed_pos(screen.min)
            .show(ctx, |ui| {
                let (bg_rect, bg_resp) =
                    ui.allocate_exact_size(screen.size(), Sense::click());
                ui.painter().rect_filled(
                    bg_rect,
                    CornerRadius::ZERO,
                    Color32::from_black_alpha(if pal.is_dark { 150 } else { 95 }),
                );
                if bg_resp.clicked() && !modal.submitting {
                    keep_open = false;
                }
            });

        egui::Window::new("Tạo bình chọn")
            .order(egui::Order::Foreground)
            .title_bar(false)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .fixed_size(Vec2::new(max_w, 0.0))
            .max_width(max_w)
            .frame(
                egui::Frame::NONE
                    .fill(pal.bg_elevated)
                    .corner_radius(CornerRadius::same(12))
                    .stroke(Stroke::new(1.0_f32, pal.border))
                    .shadow(egui::epaint::Shadow {
                        offset: [0, 12],
                        blur: 32,
                        spread: 2,
                        color: Color32::from_black_alpha(if pal.is_dark { 150 } else { 45 }),
                    })
                    .inner_margin(Margin::same(18)),
            )
            .show(ctx, |ui| {
                ui.set_width(inner_w);
                ui.set_max_width(inner_w);
                ui.horizontal(|ui| {
                    draw_poll_badge_icon(ui, pal);
                    ui.add_space(6.0);
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new("Tạo bình chọn")
                                .size(15.0)
                                .strong()
                                .color(pal.text_primary),
                        );
                        if !modal.group_name.is_empty() {
                            ui.label(
                                RichText::new(truncate_chars(&modal.group_name, 42))
                                    .size(11.5)
                                    .color(pal.text_muted),
                            );
                        }
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let (xr, xresp) =
                            ui.allocate_exact_size(Vec2::splat(28.0), Sense::click());
                        if xresp.hovered() {
                            ui.painter().rect_filled(xr, CornerRadius::same(6), pal.bg_hover);
                        }
                        draw_lucide_icon(
                            ui.painter(),
                            xr.center(),
                            lucide::X,
                            14.0,
                            if xresp.hovered() {
                                pal.text_primary
                            } else {
                                pal.text_secondary
                            },
                        );
                        if xresp
                            .on_hover_cursor(CursorIcon::PointingHand)
                            .on_hover_text("Đóng (Esc)")
                            .clicked()
                            && !modal.submitting
                        {
                            keep_open = false;
                        }
                    });
                });
                ui.add_space(10.0);
                ui.painter().hline(
                    ui.available_rect_before_wrap().x_range(),
                    ui.cursor().top(),
                    Stroke::new(1.0_f32, pal.border),
                );
                ui.add_space(12.0);

                let body_max_h = (max_h - 140.0).max(160.0);
                let content_w = (inner_w - 10.0).max(240.0);
                let mut remove_idx: Option<usize> = None;

                egui::ScrollArea::vertical()
                    .id_salt("create_poll_body_scroll")
                    .max_width(inner_w)
                    .max_height(body_max_h)
                    .min_scrolled_height(body_max_h)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        ui.set_width(content_w);
                        ui.set_max_width(content_w);

                        ui.label(
                            RichText::new("Chủ đề bình chọn")
                                .size(12.5)
                                .strong()
                                .color(pal.text_primary),
                        );
                        ui.add_space(6.0);
                        let q_id = Id::new("create_poll_question_input");
                        let q_focused = ui.ctx().memory(|m| m.has_focus(q_id));
                        crate::gui::theme::styled_input_frame(pal, q_focused).show(ui, |ui| {
                            ui.set_width((content_w - 22.0).max(120.0));
                            ui.add(
                                egui::TextEdit::multiline(&mut modal.question)
                                    .id(q_id)
                                    .frame(egui::Frame::NONE)
                                    .desired_rows(2)
                                    .desired_width(f32::INFINITY)
                                    .hint_text("Đặt câu hỏi bình chọn…"),
                            );
                        });
                        ui.add_space(14.0);

                        let opt_len = modal.options.len();
                        ui.horizontal(|ui| {
                            ui.set_width(content_w);
                            ui.label(
                                RichText::new("Các lựa chọn")
                                    .size(12.5)
                                    .strong()
                                    .color(pal.text_primary),
                            );
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                ui.label(
                                    RichText::new(format!("{opt_len}/20"))
                                        .size(11.5)
                                        .color(pal.text_muted),
                                );
                            });
                        });
                        ui.add_space(6.0);

                        for (idx, opt) in modal.options.iter_mut().enumerate() {
                            let remove_w = if opt_len > 2 { 32.0 } else { 0.0 };
                            let frame_outer_w = (content_w - 28.0 - remove_w).max(120.0);
                            let opt_id = Id::new(("create_poll_opt_input", idx));
                            let opt_focused = ui.ctx().memory(|m| m.has_focus(opt_id));
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 8.0;
                                let (br, _) =
                                    ui.allocate_exact_size(Vec2::splat(20.0), Sense::hover());
                                ui.painter().circle_filled(
                                    br.center(),
                                    10.0,
                                    pal.bg_input_track,
                                );
                                ui.painter().circle_stroke(
                                    br.center(),
                                    10.0,
                                    Stroke::new(1.0_f32, pal.border),
                                );
                                ui.painter().text(
                                    br.center(),
                                    egui::Align2::CENTER_CENTER,
                                    format!("{}", idx + 1),
                                    FontId::proportional(11.0),
                                    pal.text_secondary,
                                );
                                crate::gui::theme::styled_input_frame(pal, opt_focused).show(
                                    ui,
                                    |ui| {
                                        ui.set_width((frame_outer_w - 22.0).max(96.0));
                                        ui.add(
                                            egui::TextEdit::singleline(opt)
                                                .id(opt_id)
                                                .frame(egui::Frame::NONE)
                                                .desired_width(f32::INFINITY)
                                                .hint_text(format!("Phương án {}", idx + 1)),
                                        );
                                    },
                                );
                                if opt_len > 2 {
                                    let (dr, dresp) =
                                        ui.allocate_exact_size(Vec2::splat(26.0), Sense::click());
                                    if dresp.hovered() {
                                        ui.painter().rect_filled(
                                            dr,
                                            CornerRadius::same(6),
                                            pal.bg_hover,
                                        );
                                    }
                                    draw_lucide_icon(
                                        ui.painter(),
                                        dr.center(),
                                        lucide::X,
                                        12.5,
                                        if dresp.hovered() {
                                            pal.danger_text
                                        } else {
                                            pal.text_muted
                                        },
                                    );
                                    if dresp
                                        .on_hover_cursor(CursorIcon::PointingHand)
                                        .on_hover_text("Xoá phương án")
                                        .clicked()
                                    {
                                        remove_idx = Some(idx);
                                    }
                                }
                            });
                            ui.add_space(6.0);
                        }
                        if let Some(i) = remove_idx {
                            if modal.options.len() > 2 && i < modal.options.len() {
                                modal.options.remove(i);
                            }
                        }
                        if modal.options.len() < 20 {
                            let add_btn = egui::Button::new(
                                RichText::new(format!("{} Thêm phương án", lucide::PLUS))
                                    .size(12.5)
                                    .color(pal.text_primary),
                            )
                            .fill(pal.bg_input)
                            .stroke(Stroke::new(1.0_f32, pal.border))
                            .corner_radius(CornerRadius::same(8))
                            .min_size(Vec2::new(content_w, 32.0));
                            if ui
                                .add(add_btn)
                                .on_hover_cursor(CursorIcon::PointingHand)
                                .clicked()
                            {
                                modal.options.push(String::new());
                            }
                        }

                        ui.add_space(14.0);
                        ui.label(
                            RichText::new("Thiết lập bình chọn")
                                .size(12.5)
                                .strong()
                                .color(pal.text_primary),
                        );
                        ui.add_space(6.0);
                        egui::Frame::NONE
                            .fill(pal.bg_input)
                            .stroke(Stroke::new(1.0_f32, pal.border))
                            .corner_radius(CornerRadius::same(8))
                            .inner_margin(Margin::symmetric(12, 4))
                            .show(ui, |ui| {
                                let card_inner_w = (content_w - 26.0).max(120.0);
                                ui.set_width(card_inner_w);
                                ui.set_max_width(card_inner_w);
                                let rows: [(&str, &mut bool); 5] = [
                                    ("Chọn nhiều phương án", &mut modal.allow_multi_choices),
                                    (
                                        "Cho phép thành viên thêm phương án",
                                        &mut modal.allow_add_new_option,
                                    ),
                                    ("Ẩn người bình chọn (ẩn danh)", &mut modal.is_anonymous),
                                    (
                                        "Ẩn kết quả khi chưa bình chọn",
                                        &mut modal.is_hide_vote_preview,
                                    ),
                                    ("Ghim lên đầu trò chuyện", &mut modal.pin_act),
                                ];
                                for (i, (label, val)) in rows.into_iter().enumerate() {
                                    if i > 0 {
                                        let y = ui.cursor().top();
                                        let x = ui.available_rect_before_wrap().x_range();
                                        ui.painter().hline(
                                            x,
                                            y,
                                            Stroke::new(1.0_f32, pal.border.gamma_multiply(0.5)),
                                        );
                                    }
                                    poll_setting_toggle_row(ui, card_inner_w, label, val, pal);
                                }
                            });

                        ui.add_space(14.0);
                        ui.label(
                            RichText::new("Thời hạn bình chọn")
                                .size(12.5)
                                .strong()
                                .color(pal.text_primary),
                        );
                        ui.add_space(6.0);
                        egui::Frame::NONE
                            .fill(pal.bg_input)
                            .stroke(Stroke::new(1.0_f32, pal.border))
                            .corner_radius(CornerRadius::same(8))
                            .inner_margin(Margin::same(3))
                            .show(ui, |ui| {
                                let seg_gap = 2.0_f32;
                                let seg_total_w = (content_w - 8.0 - seg_gap * 4.0).max(180.0);
                                let first_w = (seg_total_w * 0.32).max(60.0);
                                let rest_w = ((seg_total_w - first_w) / 4.0).max(30.0);
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = seg_gap;
                                    for (idx, lbl, w) in [
                                        (0, "Không giới hạn", first_w),
                                        (1, "1 giờ", rest_w),
                                        (2, "3 giờ", rest_w),
                                        (3, "24 giờ", rest_w),
                                        (4, "3 ngày", rest_w),
                                    ] {
                                        let active = modal.expire_preset == idx;
                                        let (sr, sresp) = ui.allocate_exact_size(
                                            Vec2::new(w, 28.0),
                                            Sense::click(),
                                        );
                                        if active {
                                            ui.painter().rect_filled(
                                                sr,
                                                CornerRadius::same(6),
                                                pal.primary,
                                            );
                                        } else if sresp.hovered() {
                                            ui.painter().rect_filled(
                                                sr,
                                                CornerRadius::same(6),
                                                pal.bg_hover,
                                            );
                                        }
                                        ui.painter().text(
                                            sr.center(),
                                            egui::Align2::CENTER_CENTER,
                                            lbl,
                                            FontId::proportional(11.5),
                                            if active {
                                                pal.primary_fg
                                            } else if sresp.hovered() {
                                                pal.text_primary
                                            } else {
                                                pal.text_secondary
                                            },
                                        );
                                        if sresp
                                            .on_hover_cursor(CursorIcon::PointingHand)
                                            .clicked()
                                        {
                                            modal.expire_preset = idx;
                                        }
                                    }
                                });
                            });

                        if let Some(ref err) = modal.error {
                            ui.add_space(10.0);
                            ui.add(
                                egui::Label::new(
                                    RichText::new(err).size(12.0).color(pal.danger_text),
                                )
                                .wrap(),
                            );
                        }
                    });

                ui.add_space(10.0);
                ui.painter().hline(
                    ui.available_rect_before_wrap().x_range(),
                    ui.cursor().top(),
                    Stroke::new(1.0_f32, pal.border),
                );
                ui.add_space(10.0);

                let non_empty_count = modal
                    .options
                    .iter()
                    .filter(|o| !o.trim().is_empty())
                    .count();
                let can_submit =
                    !modal.submitting && !modal.question.trim().is_empty() && non_empty_count >= 2;
                let (hint_text, hint_col) = if modal.question.trim().is_empty() {
                    ("Nhập câu hỏi bình chọn".to_string(), pal.text_muted)
                } else if non_empty_count < 2 {
                    ("Cần ít nhất 2 lựa chọn".to_string(), pal.text_muted)
                } else {
                    (
                        format!("Sẵn sàng · {non_empty_count} lựa chọn"),
                        pal.text_secondary,
                    )
                };
                ui.horizontal(|ui| {
                    ui.set_width(inner_w);
                    ui.label(RichText::new(hint_text).size(11.5).color(hint_col));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        if modal.submitting {
                            ui.spinner();
                        }
                        let create_btn = egui::Button::new(
                            RichText::new("Tạo bình chọn")
                                .size(12.5)
                                .strong()
                                .color(if can_submit {
                                    pal.primary_fg
                                } else {
                                    pal.text_secondary
                                }),
                        )
                        .fill(if can_submit {
                            pal.primary
                        } else {
                            pal.bg_input_track
                        })
                        .stroke(Stroke::new(
                            1.0_f32,
                            if can_submit {
                                pal.primary
                            } else {
                                pal.border
                            },
                        ))
                        .corner_radius(CornerRadius::same(8))
                        .min_size(Vec2::new(112.0, 32.0));
                        if ui
                            .add_enabled(can_submit, create_btn)
                            .on_hover_cursor(CursorIcon::PointingHand)
                            .clicked()
                        {
                            submit_now = true;
                        }
                        if ui
                            .add_enabled(
                                !modal.submitting,
                                egui::Button::new(
                                    RichText::new("Huỷ")
                                        .size(12.5)
                                        .color(pal.text_primary),
                                )
                                .fill(pal.bg_input_track)
                                .stroke(Stroke::new(1.0_f32, pal.border))
                                .corner_radius(CornerRadius::same(8))
                                .min_size(Vec2::new(68.0, 32.0)),
                            )
                            .on_hover_cursor(CursorIcon::PointingHand)
                            .clicked()
                        {
                            keep_open = false;
                        }
                    });
                });
            });

        if submit_now {
            let now_ms = crate::login::unix_now().saturating_mul(1000);
            let input = CreatePollInput {
                question: modal.question.trim().to_string(),
                options: modal
                    .options
                    .iter()
                    .map(|s| s.trim())
                    .filter(|s| !s.is_empty())
                    .map(str::to_string)
                    .collect(),
                expired_time: modal.expired_time_ms(now_ms),
                pin_act: modal.pin_act,
                allow_multi_choices: modal.allow_multi_choices,
                allow_add_new_option: modal.allow_add_new_option,
                is_hide_vote_preview: modal.is_hide_vote_preview,
                is_anonymous: modal.is_anonymous,
            };
            modal.submitting = true;
            modal.error = None;
            if let Some(tx) = WORKER_TX.get() {
                let _ = tx.send(WorkerCmd::CreatePoll {
                    epoch: self.active_account_epoch,
                    group_id: modal.group_id.clone(),
                    input,
                });
            }
        }
        if keep_open {
            self.create_poll_modal = Some(modal);
        }
    }
}

const CARD_MAX_W: f32 = 420.0;
const ROW_MIN_H: f32 = 36.0;
const VOTER_PREVIEW: usize = 3;

fn resolve_voter_name(uid: &str, names: &HashMap<String, String>, my_uid: &str) -> String {
    if !my_uid.is_empty() && uid == my_uid {
        "Bạn".to_string()
    } else {
        names
            .get(uid)
            .cloned()
            .unwrap_or_else(|| "Thành viên".into())
    }
}

fn voter_line(uids: &[String], names: &HashMap<String, String>, my_uid: &str) -> String {
    let shown: Vec<String> = uids
        .iter()
        .take(VOTER_PREVIEW)
        .map(|uid| resolve_voter_name(uid, names, my_uid))
        .collect();
    let rest = uids.len().saturating_sub(VOTER_PREVIEW);
    if rest > 0 {
        format!("{} và {rest} người khác", shown.join(", "))
    } else {
        shown.join(", ")
    }
}

/// Paint full-name voter pills packed into wrapped rows without shrinking names to ellipses.
fn render_wrapped_voter_pills(
    ui: &mut egui::Ui,
    voters: &[String],
    row_w: f32,
    my_uid: &str,
    media: &mut PollVoterMedia<'_>,
    pal: &ThemePalette,
) {
    let pill_h = 24.0_f32;
    let avatar_r = 8.5_f32;
    let pad_l = 4.0_f32;
    let pad_r = 9.0_f32;
    let inner_gap = 6.0_f32;
    let gap_x = 6.0_f32;
    let gap_y = 5.0_f32;
    let font = FontId::proportional(11.5);
    let mut items: Vec<(&str, String, bool, f32, f32)> = Vec::with_capacity(voters.len());
    let mut widths: Vec<f32> = Vec::with_capacity(voters.len());
    for uid in voters {
        let vname = resolve_voter_name(uid, media.names, my_uid);
        let is_me = !my_uid.is_empty() && uid == my_uid;
        let text_w = ui.fonts_mut(|f| {
            f.layout_no_wrap(vname.clone(), font.clone(), pal.text_primary)
                .size()
                .x
        });
        let raw_w = pad_l + avatar_r * 2.0 + inner_gap + text_w + pad_r;
        let pill_w = raw_w.min(row_w);
        widths.push(pill_w);
        items.push((uid.as_str(), vname, is_me, raw_w, pill_w));
    }
    let rows = pack_voter_pill_rows(&widths, row_w, gap_x);
    for (row_idx, row) in rows.iter().enumerate() {
        if row_idx > 0 {
            ui.add_space(gap_y);
        }
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap_x;
            for &item_idx in row {
                let (uid, ref vname, is_me, raw_w, pill_w) = items[item_idx];
                let (rect, resp) =
                    ui.allocate_exact_size(Vec2::new(pill_w, pill_h), Sense::hover());
                let fill = if is_me {
                    pal.soft_tint(pal.primary)
                } else {
                    pal.bg_input_track
                };
                let stroke = if is_me {
                    pal.soft_stroke(pal.primary)
                } else {
                    pal.border
                };
                ui.painter().rect_filled(rect, CornerRadius::same(11), fill);
                ui.painter().rect_stroke(
                    rect,
                    CornerRadius::same(11),
                    Stroke::new(1.0_f32, stroke),
                    egui::StrokeKind::Middle,
                );
                let ava_c = Pos2::new(rect.left() + pad_l + avatar_r, rect.center().y);
                crate::gui::theme::paint_single_circle_avatar(
                    ui.painter(),
                    ava_c,
                    avatar_r,
                    vname,
                    false,
                    media.avatars.get(uid).map(String::as_str),
                    media.textures,
                    media.loading,
                );
                let text_left = rect.left() + pad_l + avatar_r * 2.0 + inner_gap;
                let text_right = (rect.right() - pad_r).max(text_left + 8.0);
                let text_clip = Rect::from_min_max(
                    Pos2::new(text_left, rect.top()),
                    Pos2::new(text_right, rect.bottom()),
                );
                let text_col = if is_me {
                    pal.primary_hover
                } else {
                    pal.text_primary
                };
                let max_text_w = (text_right - text_left).max(8.0);
                let display_name = if raw_w > row_w + 0.5 {
                    let mut chars = vname.chars().collect::<Vec<_>>();
                    while chars.len() > 1 {
                        let candidate: String = chars.iter().collect();
                        let shown = format!("{candidate}…");
                        let w = ui.fonts_mut(|f| {
                            f.layout_no_wrap(shown.clone(), font.clone(), text_col)
                                .size()
                                .x
                        });
                        if w <= max_text_w {
                            break;
                        }
                        chars.pop();
                    }
                    let prefix: String = chars.iter().collect();
                    format!("{prefix}…")
                } else {
                    vname.clone()
                };
                ui.painter().with_clip_rect(text_clip).text(
                    Pos2::new(text_left, rect.center().y),
                    egui::Align2::LEFT_CENTER,
                    display_name,
                    font.clone(),
                    text_col,
                );
                if raw_w > row_w + 0.5 {
                    resp.on_hover_text(vname);
                }
            }
        });
    }
}

fn poll_setting_toggle_row(
    ui: &mut egui::Ui,
    width: f32,
    label: &str,
    value: &mut bool,
    pal: &ThemePalette,
) {
    let row_h = 32.0_f32;
    let label_w = (width - 46.0).max(80.0);
    let mut toggled = false;
    ui.allocate_ui_with_layout(
        Vec2::new(width, row_h),
        Layout::left_to_right(Align::Center),
        |ui| {
            let lbl_resp = ui
                .allocate_ui_with_layout(
                    Vec2::new(label_w, row_h),
                    Layout::left_to_right(Align::Center),
                    |ui| {
                        ui.add(
                            egui::Label::new(
                                RichText::new(label).size(12.5).color(pal.text_primary),
                            )
                            .truncate()
                            .sense(Sense::click()),
                        )
                    },
                )
                .inner
                .on_hover_cursor(CursorIcon::PointingHand);
            if lbl_resp.clicked() {
                toggled = true;
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                crate::gui::theme::render_toggle_switch(ui, value, pal);
            });
        },
    );
    if toggled {
        *value = !*value;
    }
}

fn draw_poll_badge_icon(ui: &mut egui::Ui, pal: &ThemePalette) {
    let (r, _) = ui.allocate_exact_size(Vec2::splat(22.0), Sense::hover());
    ui.painter()
        .rect_filled(r, CornerRadius::same(6), pal.soft_tint(pal.primary));
    let bar_col = pal.primary;
    let base_y = r.bottom() - 5.0;
    let left_x = r.left() + 5.0;
    for (i, h) in [(0, 6.0_f32), (1, 11.0_f32), (2, 8.0_f32)] {
        let x = left_x + (i as f32) * 4.5;
        let bar = Rect::from_min_max(Pos2::new(x, base_y - h), Pos2::new(x + 3.0, base_y));
        ui.painter().rect_filled(bar, CornerRadius::same(1), bar_col);
    }
}

fn format_deadline(ms: i64) -> String {
    crate::clock::local_datetime(ms)
        .map(|t| t.format("%H:%M %d/%m/%Y").to_string())
        .unwrap_or_default()
}

fn poll_summary_text(d: &PollDetail, hidden: bool) -> String {
    let voters = d.voter_count();
    if hidden {
        "Bình chọn để xem kết quả".to_string()
    } else if voters == 0 {
        "Chưa có ai bình chọn".to_string()
    } else {
        let total = d.vote_total();
        if d.allow_multi_choices && total != voters {
            format!("{voters} người bình chọn ({total} lượt)")
        } else {
            format!("{voters} người đã bình chọn")
        }
    }
}

/// Paint one Zalo-style poll option progress row with mini voter circles and vote count.
fn render_option_bar(
    ui: &mut egui::Ui,
    opt: &PollOption,
    selected: bool,
    can_click: bool,
    hidden: bool,
    multi: bool,
    anonymous: bool,
    max_votes: i64,
    total_votes: i64,
    inner_w: f32,
    my_uid: &str,
    media: &mut PollVoterMedia<'_>,
    pal: &ThemePalette,
) -> bool {
    let count_text = if hidden {
        String::new()
    } else {
        let pct = if opt.votes > 0 && total_votes > 0 {
            ((opt.votes * 100) / total_votes).clamp(1, 100)
        } else {
            0
        };
        if opt.votes > 0 {
            format!("{} ({pct}%)", opt.votes)
        } else {
            "0".to_string()
        }
    };
    let avatar_count = if !hidden && !anonymous {
        opt.voters.len().min(3)
    } else {
        0
    };
    let avatars_w = if avatar_count > 0 {
        16.0 + (avatar_count.saturating_sub(1) as f32) * 11.0 + 6.0
    } else {
        0.0
    };
    let count_w = if count_text.is_empty() {
        0.0
    } else if count_text.len() >= 6 {
        56.0
    } else {
        30.0
    };
    let text_w = (inner_w - 34.0 - avatars_w - count_w - 12.0).max(40.0);
    let galley = ui.fonts_mut(|f| {
        f.layout(
            opt.content.clone(),
            FontId::proportional(13.0),
            pal.text_primary,
            text_w,
        )
    });
    let row_h = (galley.size().y + 14.0).max(ROW_MIN_H);

    let (rect, resp) = ui.allocate_exact_size(
        Vec2::new(inner_w, row_h),
        if can_click {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    let painter = ui.painter_at(rect);
    let rounding = CornerRadius::same(8);
    painter.rect_filled(rect, rounding, pal.bg_input_track);
    if !hidden && opt.votes > 0 {
        let frac = (opt.votes as f32 / max_votes.max(1) as f32).clamp(0.0, 1.0);
        let mut fill = rect;
        fill.set_width((rect.width() * frac).max(10.0));
        let tint = if selected { 0.28 } else { 0.17 };
        painter.rect_filled(fill, rounding, pal.primary.gamma_multiply(tint));
    }
    if selected || (resp.hovered() && can_click) {
        painter.rect_stroke(
            rect,
            rounding,
            Stroke::new(if selected { 1.3_f32 } else { 1.0_f32 }, pal.primary),
            egui::StrokeKind::Middle,
        );
    }

    let mark_c = Pos2::new(rect.left() + 16.0, rect.center().y);
    let mark_r = 7.5;
    let mark_rect = Rect::from_center_size(mark_c, Vec2::splat(mark_r * 2.0));
    let mark_round = if multi {
        CornerRadius::same(4)
    } else {
        CornerRadius::same((mark_r).round() as u8)
    };
    if selected {
        painter.rect_filled(mark_rect, mark_round, pal.primary);
        draw_lucide_icon(&painter, mark_c, lucide::CHECK, 10.0, pal.primary_fg);
    } else {
        painter.rect_stroke(
            mark_rect,
            mark_round,
            Stroke::new(1.4_f32, pal.text_muted),
            egui::StrokeKind::Middle,
        );
    }

    let text_left = rect.left() + 32.0;
    let text_pos = Pos2::new(text_left, rect.center().y - galley.size().y * 0.5);
    painter.galley(text_pos, galley, pal.text_primary);

    if !count_text.is_empty() {
        painter.text(
            Pos2::new(rect.right() - 10.0, rect.center().y),
            egui::Align2::RIGHT_CENTER,
            count_text,
            FontId::proportional(11.5),
            if selected {
                pal.primary_hover
            } else {
                pal.text_secondary
            },
        );
    }

    if avatar_count > 0 {
        let right_edge = rect.right() - 10.0 - count_w - 4.0;
        for (idx, uid) in opt.voters.iter().take(avatar_count).enumerate() {
            let cx = right_edge - 8.0 - (idx as f32) * 11.0;
            let c = Pos2::new(cx, rect.center().y);
            let vname = resolve_voter_name(uid, media.names, my_uid);
            painter.circle_filled(c, 8.5, pal.bg_elevated);
            crate::gui::theme::paint_single_circle_avatar(
                &painter,
                c,
                7.5,
                &vname,
                false,
                media.avatars.get(uid).map(String::as_str),
                media.textures,
                media.loading,
            );
        }
    }

    let resp = if can_click {
        resp.on_hover_cursor(CursorIcon::PointingHand)
    } else {
        resp
    };
    resp.clicked()
}

fn render_inline_add_option(
    ui: &mut egui::Ui,
    st: &PollCardState,
    pal: &ThemePalette,
) -> Option<PollCardAction> {
    let mut action = None;
    if !st.adding_option_open {
        let btn = egui::Button::new(
            RichText::new(format!("{} Thêm phương án", lucide::PLUS))
                .size(12.0)
                .color(pal.primary_hover),
        )
        .fill(Color32::TRANSPARENT)
        .stroke(Stroke::new(1.0_f32, pal.border))
        .corner_radius(CornerRadius::same(8))
        .min_size(Vec2::new(ui.available_width(), 28.0));
        if ui
            .add(btn)
            .on_hover_cursor(CursorIcon::PointingHand)
            .clicked()
        {
            action = Some(PollCardAction::ToggleAddOption);
        }
        return action;
    }

    let mut draft = st.new_option_draft.clone();
    let mut submit_enter = false;
    ui.horizontal(|ui| {
        let input_w = (ui.available_width() - 96.0).max(90.0);
        let resp = ui.add_enabled(
            !st.adding_option,
            egui::TextEdit::singleline(&mut draft)
                .desired_width(input_w)
                .hint_text("Nhập phương án mới…"),
        );
        if resp.changed() {
            action = Some(PollCardAction::UpdateNewOption(draft.clone()));
        }
        if resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) && !draft.trim().is_empty()
        {
            submit_enter = true;
        }
        let can_add = !st.adding_option && !draft.trim().is_empty();
        if st.adding_option {
            ui.spinner();
        } else if ui
            .add_enabled(
                can_add,
                egui::Button::new(
                    RichText::new("Thêm")
                        .size(12.0)
                        .strong()
                        .color(if can_add {
                            pal.primary_fg
                        } else {
                            pal.text_muted
                        }),
                )
                .fill(if can_add {
                    pal.primary
                } else {
                    pal.bg_input_track
                })
                .corner_radius(CornerRadius::same(7)),
            )
            .on_hover_cursor(CursorIcon::PointingHand)
            .clicked()
        {
            submit_enter = true;
        }
        if ui
            .small_button(lucide::X)
            .on_hover_cursor(CursorIcon::PointingHand)
            .on_hover_text("Đóng")
            .clicked()
        {
            action = Some(PollCardAction::ToggleAddOption);
        }
    });
    if submit_enter {
        action = Some(PollCardAction::SubmitNewOption(draft));
    }
    action
}

/// Draw one Zalo-style poll card inside the chat stream.
pub(super) fn render_poll_card(
    ui: &mut egui::Ui,
    thread_id: &str,
    question_hint: &str,
    state: Option<&PollCardState>,
    my_uid: &str,
    media: &mut PollVoterMedia<'_>,
    pal: &ThemePalette,
    now_ms: i64,
) -> Option<PollCardAction> {
    let mut action = None;
    let avail_w = ui.available_width();
    let min_w = 180.0_f32.min(CARD_MAX_W);
    let max_w = CARD_MAX_W.max(min_w);
    let card_w = (avail_w - 24.0).clamp(min_w, max_w);
    ui.horizontal(|ui| {
        ui.add_space(((avail_w - card_w) * 0.5).max(0.0));
        egui::Frame::NONE
            .fill(pal.bg_elevated)
            .stroke(Stroke::new(1.0_f32, pal.border))
            .corner_radius(CornerRadius::same(12))
            .inner_margin(Margin::same(13))
            .show(ui, |ui| {
                let inner_w = card_w - 26.0;
                ui.set_width(inner_w);
                ui.vertical(|ui| {
                    let detail = state.and_then(|s| s.detail.as_ref());
                    ui.horizontal(|ui| {
                        draw_poll_badge_icon(ui, pal);
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new("Bình chọn")
                                .size(11.5)
                                .strong()
                                .color(pal.primary_hover),
                        );
                        if let Some(d) = detail {
                            if let Some(b) = d.vote_block(my_uid, now_ms) {
                                ui.label(
                                    RichText::new(format!("· {}", b.label()))
                                        .size(11.0)
                                        .color(pal.text_muted),
                                );
                            }
                        }
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            let (rr, rresp) =
                                ui.allocate_exact_size(Vec2::splat(22.0), Sense::click());
                            if rresp.hovered() {
                                ui.painter()
                                    .rect_filled(rr, CornerRadius::same(6), pal.bg_hover);
                            }
                            draw_lucide_icon(
                                ui.painter(),
                                rr.center(),
                                lucide::REFRESH,
                                12.0,
                                pal.text_muted,
                            );
                            if rresp
                                .on_hover_cursor(CursorIcon::PointingHand)
                                .on_hover_text("Cập nhật kết quả bình chọn")
                                .clicked()
                            {
                                action = Some(PollCardAction::Fetch);
                            }
                        });
                    });
                    ui.add_space(4.0);

                    let question = detail
                        .map(|d| d.question.as_str())
                        .filter(|q| !q.trim().is_empty())
                        .unwrap_or(question_hint);
                    ui.add(
                        egui::Label::new(
                            RichText::new(question.trim())
                                .size(15.0)
                                .strong()
                                .color(pal.text_primary),
                        )
                        .wrap(),
                    );
                    match (state, detail) {
                        (Some(st), Some(d)) => {
                            if let Some(a) = render_poll_body(
                                ui,
                                thread_id,
                                d,
                                st,
                                my_uid,
                                media,
                                pal,
                                now_ms,
                                inner_w,
                            ) {
                                action = Some(a);
                            }
                        }
                        (Some(st), None) if st.loading => {
                            ui.add_space(6.0);
                            ui.horizontal(|ui| {
                                ui.spinner();
                                ui.label(
                                    RichText::new("Đang tải bình chọn…")
                                        .size(12.5)
                                        .color(pal.text_secondary),
                                );
                            });
                        }
                        (Some(st), None) if st.error.is_some() => {
                            ui.add_space(6.0);
                            ui.add(
                                egui::Label::new(
                                    RichText::new(format!(
                                        "Có lỗi xảy ra khi lấy thông tin bình chọn ({})",
                                        st.error.as_deref().unwrap_or_default()
                                    ))
                                    .size(12.5)
                                    .color(pal.danger_text),
                                )
                                .wrap(),
                            );
                            if ui
                                .button("Thử lại")
                                .on_hover_cursor(CursorIcon::PointingHand)
                                .clicked()
                            {
                                action = Some(PollCardAction::Fetch);
                            }
                        }
                        _ => {
                            ui.add_space(6.0);
                            ui.spinner();
                        }
                    }
                });
            });
    });
    action
}

fn render_poll_body(
    ui: &mut egui::Ui,
    thread_id: &str,
    d: &PollDetail,
    st: &PollCardState,
    my_uid: &str,
    media: &mut PollVoterMedia<'_>,
    pal: &ThemePalette,
    now_ms: i64,
    inner_w: f32,
) -> Option<PollCardAction> {
    let mut action = None;
    let mut flags: Vec<String> = Vec::new();
    if d.allow_multi_choices {
        flags.push("Chọn nhiều phương án".into());
    }
    if d.is_anonymous {
        flags.push("Bình chọn ẩn danh".into());
    }
    if d.expired_time > 0 {
        let dl = format_deadline(d.expired_time);
        if !dl.is_empty() {
            flags.push(format!("Kết thúc lúc {dl}"));
        }
    }
    if !flags.is_empty() {
        ui.label(
            RichText::new(flags.join(" · "))
                .size(11.5)
                .color(pal.text_muted),
        );
    }
    ui.add_space(8.0);

    let block = d.vote_block(my_uid, now_ms);
    let hidden = d.results_hidden(my_uid);
    let selection = st.shown_selection(my_uid);
    let max_votes = d.options.iter().map(|o| o.votes).max().unwrap_or(0).max(1);
    let total_votes = d.vote_total().max(1);
    let can_click = block.is_none() && !st.voting && !st.locking;

    for opt in &d.options {
        let selected = selection.contains(&opt.id);
        if render_option_bar(
            ui,
            opt,
            selected,
            can_click,
            hidden,
            d.allow_multi_choices,
            d.is_anonymous,
            max_votes,
            total_votes,
            inner_w,
            my_uid,
            media,
            pal,
        ) {
            action = Some(PollCardAction::Toggle(opt.id));
        }
        if !hidden && !d.is_anonymous && !opt.voters.is_empty() {
            let v_resp = ui
                .add(
                    egui::Label::new(
                        RichText::new(voter_line(&opt.voters, media.names, my_uid))
                            .size(11.0)
                            .color(pal.text_muted),
                    )
                    .wrap()
                    .sense(Sense::click()),
                )
                .on_hover_cursor(CursorIcon::PointingHand)
                .on_hover_text("Bấm để xem toàn bộ người đã bình chọn");
            if v_resp.clicked() {
                action = Some(PollCardAction::OpenDetail(thread_id.to_string()));
            }
        }
        ui.add_space(5.0);
    }

    if d.allow_add_new_option && block.is_none() {
        ui.add_space(2.0);
        if let Some(a) = render_inline_add_option(ui, st, pal) {
            action = Some(a);
        }
    }

    ui.add_space(6.0);
    ui.horizontal(|ui| {
        let summary_resp = ui
            .add(
                egui::Label::new(
                    RichText::new(format!(
                        "{} {}",
                        poll_summary_text(d, hidden),
                        lucide::CHEVRON_RIGHT
                    ))
                    .size(11.5)
                    .color(pal.primary_hover),
                )
                .sense(Sense::click()),
            )
            .on_hover_cursor(CursorIcon::PointingHand)
            .on_hover_text("Xem chi tiết bình chọn & danh sách người vote");
        if summary_resp.clicked() {
            action = Some(PollCardAction::OpenDetail(thread_id.to_string()));
        }

        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if st.voting || st.locking {
                ui.spinner();
                return;
            }
            if let Some(b) = block {
                let icon = if b == VoteBlock::Closed {
                    lucide::LOCK
                } else {
                    lucide::CLOCK
                };
                ui.label(
                    RichText::new(format!("{icon} {}", b.label()))
                        .size(11.5)
                        .color(pal.text_muted),
                );
                return;
            }
            let current = d.my_choices(my_uid);
            let changed = crate::poll::selection_changed(&selection, &current);
            let label = if current.is_empty() {
                "Bình chọn"
            } else {
                "Đổi lựa chọn"
            };
            let btn = egui::Button::new(RichText::new(label).size(12.5).strong().color(
                if changed {
                    pal.primary_fg
                } else {
                    pal.text_muted
                },
            ))
            .fill(if changed {
                pal.primary
            } else {
                pal.bg_input_track
            })
            .corner_radius(CornerRadius::same(8));
            if ui
                .add_enabled(changed, btn)
                .on_hover_cursor(CursorIcon::PointingHand)
                .clicked()
            {
                action = Some(PollCardAction::Submit(selection.clone()));
            }
            if st.draft.is_some() && changed && ui.small_button("Hủy").clicked() {
                action = Some(PollCardAction::CancelDraft);
            }
        });
    });
    if d.is_hide_vote_preview && block.is_none() {
        ui.label(
            RichText::new("Bạn không thể thay đổi lựa chọn sau khi bình chọn")
                .size(11.0)
                .color(pal.text_muted),
        );
    }
    action
}
