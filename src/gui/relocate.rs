//! Modal and background orchestration for moving `media/` and `cache/` to another drive or folder.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, Sender};
use std::sync::Arc;
use std::time::Duration;

use eframe::egui::{
    self, Align, Color32, CursorIcon, Id, Key, Layout, Margin, RichText, Rounding, Sense, Stroke,
    Vec2,
};

use super::messages::{pick_native_folder_dialog_result, PickPurpose};
use super::modals::{settings_btn_primary, settings_btn_secondary};
use super::theme::ThemePalette;
use super::{GuiEvent, GuiTx, ZaloGuiApp};
use crate::storage_manager::{self, DriveInfo};
use crate::storage_relocate::{
    self, ConflictPolicy, MovePlan, MoveReport, PlanEntry, ProgressThrottle, RelocateError,
};

const PROGRESS_INTERVAL: Duration = Duration::from_millis(100);
static RELOCATE_SEQ: AtomicU64 = AtomicU64::new(1);

fn next_relocate_seq() -> u64 {
    RELOCATE_SEQ.fetch_add(1, Ordering::Relaxed)
}

pub enum RelocateEventKind {
    DrivesLoaded {
        drives: Vec<DriveInfo>,
    },
    PreflightDone {
        result: Result<MovePlan, String>,
    },
    ConflictPrompt {
        entry: PlanEntry,
        reply: Sender<Option<(ConflictPolicy, bool)>>,
    },
    Progress {
        current: PathBuf,
        done_bytes: u64,
        total_bytes: u64,
    },
    Finished {
        new_root: PathBuf,
        result: Result<MoveReport, RelocateError>,
    },
}

struct ActiveConflict {
    entry: PlanEntry,
    reply: Sender<Option<(ConflictPolicy, bool)>>,
    apply_all: bool,
}

enum RelocatePhase {
    Idle,
    Scanning,
    Ready {
        plan: MovePlan,
    },
    PreflightError {
        message: String,
    },
    Running {
        done_bytes: u64,
        total_bytes: u64,
        current: PathBuf,
        cancel: Arc<AtomicBool>,
        conflict: Option<ActiveConflict>,
    },
}

pub(crate) struct RelocateModal {
    id: u64,
    seq: u64,
    drives: Vec<DriveInfo>,
    drives_loading: bool,
    selected_drive: Option<usize>,
    custom_target: Option<PathBuf>,
    phase: RelocatePhase,
}

impl RelocateModal {
    pub(super) fn cancel_if_running(&mut self) {
        if let RelocatePhase::Running {
            cancel, conflict, ..
        } = &mut self.phase
        {
            cancel.store(true, Ordering::Relaxed);
            if let Some(c) = conflict.take() {
                let _ = c.reply.send(None);
            }
        }
    }

    pub(super) fn is_running(&self) -> bool {
        matches!(self.phase, RelocatePhase::Running { .. })
    }

    fn current_target(&self) -> Option<PathBuf> {
        if let Some(ref custom) = self.custom_target {
            return Some(custom.clone());
        }
        self.selected_drive
            .and_then(|idx| self.drives.get(idx))
            .map(|d| storage_manager::default_target_for_drive(&d.root))
    }
}

impl ZaloGuiApp {
    pub(super) fn open_relocate_modal(&mut self, ctx: &egui::Context) {
        let modal_id = next_relocate_seq();
        let drives_loading = cfg!(windows);
        let modal = RelocateModal {
            id: modal_id,
            seq: modal_id,
            drives: Vec::new(),
            drives_loading,
            selected_drive: None,
            custom_target: None,
            phase: RelocatePhase::Idle,
        };
        self.relocate_modal = Some(modal);
        if drives_loading {
            let tx = GuiTx::new(self.event_tx.clone(), ctx.clone());
            let uin = self.user_uin.clone();
            let epoch = crate::account_manager::account_epoch();
            std::thread::spawn(move || {
                let drives = storage_manager::list_drives();
                let _ = tx.send(GuiEvent::Relocate {
                    uin,
                    epoch,
                    modal_id,
                    seq: modal_id,
                    kind: RelocateEventKind::DrivesLoaded { drives },
                });
            });
        }
    }

    pub(super) fn cancel_relocate_on_account_change(&mut self) {
        if let Some(mut modal) = self.relocate_modal.take() {
            modal.cancel_if_running();
        }
    }

    pub(super) fn relocate_set_custom_target(
        &mut self,
        ctx: &egui::Context,
        modal_id: u64,
        dir: PathBuf,
    ) {
        if let Some(modal) = self.relocate_modal.as_mut() {
            if modal.id != modal_id || modal.is_running() {
                return;
            }
            modal.selected_drive = None;
            modal.custom_target = Some(dir.clone());
            self.start_relocate_preflight(ctx, dir);
        }
    }

    fn start_relocate_preflight(&mut self, ctx: &egui::Context, target: PathBuf) {
        let Some(modal) = self.relocate_modal.as_mut() else {
            return;
        };
        let modal_id = modal.id;
        let seq = next_relocate_seq();
        modal.seq = seq;
        modal.phase = RelocatePhase::Scanning;

        let tx = GuiTx::new(self.event_tx.clone(), ctx.clone());
        let uin = self.user_uin.clone();
        let epoch = crate::account_manager::account_epoch();
        std::thread::spawn(move || {
            let old_root = storage_manager::storage_root();
            let same_vol = storage_manager::is_same_volume(&old_root, &target);
            let free_bytes = if same_vol {
                None
            } else {
                storage_manager::disk_space_for_path(&target).map(|(_, free)| free)
            };
            let result = storage_relocate::plan_relocation(&old_root, &target, free_bytes);
            let _ = tx.send(GuiEvent::Relocate {
                uin,
                epoch,
                modal_id,
                seq,
                kind: RelocateEventKind::PreflightDone { result },
            });
        });
    }

    fn start_relocate_execution(&mut self, ctx: &egui::Context) {
        let Some(modal) = self.relocate_modal.as_mut() else {
            return;
        };
        let modal_id = modal.id;
        let plan = match &modal.phase {
            RelocatePhase::Ready { plan } => plan.clone(),
            _ => return,
        };
        let seq = next_relocate_seq();
        modal.seq = seq;
        let cancel = Arc::new(AtomicBool::new(false));
        let target = plan.new_root.clone();
        let total_bytes = plan.total_bytes;
        modal.phase = RelocatePhase::Running {
            done_bytes: 0,
            total_bytes,
            current: PathBuf::new(),
            cancel: Arc::clone(&cancel),
            conflict: None,
        };

        let tx = GuiTx::new(self.event_tx.clone(), ctx.clone());
        let uin = self.user_uin.clone();
        let epoch = crate::account_manager::account_epoch();
        std::thread::spawn(move || {
            let mut remembered_policy: Option<ConflictPolicy> = None;
            let mut throttle = ProgressThrottle::new(PROGRESS_INTERVAL);

            let mut resolver = |entry: &PlanEntry| -> Option<ConflictPolicy> {
                if cancel.load(Ordering::Relaxed) {
                    return None;
                }
                if let Some(policy) = remembered_policy {
                    return Some(policy);
                }
                let (reply_tx, reply_rx) = mpsc::channel();
                if tx
                    .send(GuiEvent::Relocate {
                        uin: uin.clone(),
                        epoch,
                        modal_id,
                        seq,
                        kind: RelocateEventKind::ConflictPrompt {
                            entry: entry.clone(),
                            reply: reply_tx,
                        },
                    })
                    .is_err()
                {
                    return None;
                }
                match reply_rx.recv().ok().flatten() {
                    Some((policy, apply_all)) => {
                        if apply_all {
                            remembered_policy = Some(policy);
                        }
                        Some(policy)
                    }
                    None => None,
                }
            };

            let mut on_progress = |rel: &std::path::Path, done_bytes: u64, total_bytes: u64| {
                if throttle.should_emit(done_bytes, total_bytes) {
                    let _ = tx.send(GuiEvent::Relocate {
                        uin: uin.clone(),
                        epoch,
                        modal_id,
                        seq,
                        kind: RelocateEventKind::Progress {
                            current: rel.to_path_buf(),
                            done_bytes,
                            total_bytes,
                        },
                    });
                }
            };

            let result = storage_relocate::execute_relocation(
                &plan,
                &mut resolver,
                &cancel,
                &mut on_progress,
            );
            let _ = tx.send(GuiEvent::Relocate {
                uin,
                epoch,
                modal_id,
                seq,
                kind: RelocateEventKind::Finished {
                    new_root: target,
                    result,
                },
            });
        });
    }

    pub(super) fn apply_relocate_event(
        &mut self,
        ctx: &egui::Context,
        modal_id: u64,
        seq: u64,
        kind: RelocateEventKind,
    ) {
        match kind {
            RelocateEventKind::DrivesLoaded { drives } => {
                let target = {
                    let Some(modal) = self.relocate_modal.as_mut() else {
                        return;
                    };
                    if modal.id != modal_id {
                        return;
                    }
                    modal.drives = drives;
                    modal.drives_loading = false;
                    if modal.custom_target.is_none() && modal.selected_drive.is_none() {
                        modal.selected_drive = modal.drives.iter().position(|d| !d.is_current);
                        modal.current_target()
                    } else {
                        None
                    }
                };
                if let Some(target) = target {
                    self.start_relocate_preflight(ctx, target);
                }
            }
            RelocateEventKind::PreflightDone { result } => {
                let Some(modal) = self.relocate_modal.as_mut() else {
                    return;
                };
                if modal.id != modal_id || modal.seq != seq {
                    return;
                }
                modal.phase = match result {
                    Ok(plan) => RelocatePhase::Ready { plan },
                    Err(message) => RelocatePhase::PreflightError { message },
                };
            }
            RelocateEventKind::ConflictPrompt { entry, reply } => {
                let Some(modal) = self.relocate_modal.as_mut() else {
                    let _ = reply.send(None);
                    return;
                };
                if modal.id != modal_id || modal.seq != seq {
                    let _ = reply.send(None);
                    return;
                }
                if let RelocatePhase::Running { conflict, .. } = &mut modal.phase {
                    *conflict = Some(ActiveConflict {
                        entry,
                        reply,
                        apply_all: false,
                    });
                } else {
                    let _ = reply.send(None);
                }
            }
            RelocateEventKind::Progress {
                current,
                done_bytes,
                total_bytes,
            } => {
                let Some(modal) = self.relocate_modal.as_mut() else {
                    return;
                };
                if modal.id != modal_id || modal.seq != seq {
                    return;
                }
                if let RelocatePhase::Running {
                    done_bytes: d,
                    total_bytes: t,
                    current: c,
                    ..
                } = &mut modal.phase
                {
                    *d = done_bytes;
                    *t = total_bytes;
                    *c = current;
                }
            }
            RelocateEventKind::Finished { new_root, result } => {
                let matches_modal = self
                    .relocate_modal
                    .as_ref()
                    .is_some_and(|m| m.id == modal_id && m.seq == seq);
                match result {
                    Ok(report) => {
                        let root_str = new_root.display().to_string();
                        storage_manager::set_storage_root(&root_str);
                        self.settings.storage_root = root_str;
                        self.settings.save();
                        storage_manager::trigger_scan();
                        if matches_modal {
                            self.relocate_modal = None;
                        }
                        self.show_toast(format_move_summary(&new_root, &report));
                    }
                    Err(RelocateError::Cancelled) => {
                        if matches_modal {
                            self.relocate_modal = None;
                        }
                        storage_manager::trigger_scan();
                        self.show_toast(
                            "Đã hủy chuyển dữ liệu. Các tệp đã chuyển vẫn an toàn; bạn có thể chạy lại để tiếp tục.",
                        );
                    }
                    Err(RelocateError::Failed(msg)) => {
                        if matches_modal {
                            if let Some(modal) = self.relocate_modal.as_mut() {
                                modal.phase = RelocatePhase::PreflightError {
                                    message: msg.clone(),
                                };
                            }
                        }
                        self.show_toast(format!("Không thể chuyển dữ liệu: {msg}"));
                    }
                }
                #[cfg(windows)]
                if self.pending_windows_quit {
                    self.pending_windows_quit = false;
                    self.begin_windows_quit(ctx);
                }
            }
        }
    }

    pub(super) fn render_relocate_modal(&mut self, ctx: &egui::Context, pal: &ThemePalette) {
        if self.app_locked {
            return;
        }
        let Some(modal) = self.relocate_modal.as_mut() else {
            return;
        };

        let is_running = modal.is_running();
        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            if is_running {
                modal.cancel_if_running();
            } else {
                self.relocate_modal = None;
                return;
            }
        }

        let screen = ctx.screen_rect();
        egui::Area::new(Id::new("relocate_modal_backdrop"))
            .order(egui::Order::Foreground)
            .fixed_pos(screen.min)
            .show(ctx, |ui| {
                let (bg_rect, _) = ui.allocate_exact_size(screen.size(), Sense::click_and_drag());
                ui.painter().rect_filled(
                    bg_rect,
                    Rounding::ZERO,
                    Color32::from_rgba_unmultiplied(10, 14, 24, 150),
                );
            });

        let mut close_clicked = false;
        let mut cancel_running = false;
        let mut start_move = false;
        let mut pick_custom_folder = false;
        let mut new_drive_idx: Option<usize> = None;

        let win_w = (screen.width() - 32.0).clamp(320.0, 440.0);
        egui::Window::new("relocate_storage_modal")
            .order(egui::Order::Foreground)
            .title_bar(false)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .min_width(win_w)
            .max_width(win_w)
            .frame(
                egui::Frame::none()
                    .fill(pal.bg_chat_canvas)
                    .stroke(Stroke::new(1.0_f32, pal.border))
                    .rounding(Rounding::same(10.0))
                    .inner_margin(Margin::same(20.0))
                    .shadow(egui::epaint::Shadow {
                        offset: Vec2::new(0.0, 10.0),
                        blur: 32.0,
                        spread: 4.0,
                        color: Color32::from_black_alpha(150),
                    }),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("Chuyển Dữ liệu Zalo sang ổ đĩa khác")
                            .color(pal.text_primary)
                            .size(15.5)
                            .strong(),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let close_btn = ui
                            .add(
                                egui::Button::new(
                                    RichText::new("×").size(18.0).color(pal.text_secondary),
                                )
                                .frame(false),
                            )
                            .on_hover_cursor(CursorIcon::PointingHand);
                        if close_btn.clicked() {
                            if is_running {
                                cancel_running = true;
                            } else {
                                close_clicked = true;
                            }
                        }
                    });
                });
                ui.add_space(14.0);

                ui.label(
                    RichText::new("Chuyển tới:")
                        .color(pal.text_secondary)
                        .size(12.8),
                );
                ui.add_space(6.0);

                let other_drives: Vec<(usize, &DriveInfo)> = modal
                    .drives
                    .iter()
                    .enumerate()
                    .filter(|(_, d)| !d.is_current)
                    .collect();

                let combo_text = if let Some(ref custom) = modal.custom_target {
                    custom.display().to_string()
                } else if let Some(idx) = modal.selected_drive {
                    modal
                        .drives
                        .get(idx)
                        .map(DriveInfo::display_label)
                        .unwrap_or_else(|| "Chọn ổ đĩa…".into())
                } else {
                    "Chọn ổ đĩa hoặc thư mục…".into()
                };

                ui.add_enabled_ui(!is_running, |ui| {
                    if modal.drives_loading {
                        ui.horizontal(|ui| {
                            ui.spinner();
                            ui.label(
                                RichText::new("Đang tải danh sách ổ đĩa…")
                                    .color(pal.text_secondary)
                                    .size(12.2),
                            );
                        });
                        ui.add_space(6.0);
                    } else if !other_drives.is_empty() {
                        egui::ComboBox::from_id_salt("relocate_drive_combo")
                            .width(ui.available_width())
                            .selected_text(combo_text)
                            .show_ui(ui, |ui| {
                                for (idx, drive) in &other_drives {
                                    let selected = modal.custom_target.is_none()
                                        && modal.selected_drive == Some(*idx);
                                    if ui
                                        .selectable_label(selected, drive.display_label())
                                        .clicked()
                                        && !selected
                                    {
                                        new_drive_idx = Some(*idx);
                                    }
                                }
                            });
                        ui.add_space(6.0);
                    }

                    ui.horizontal(|ui| {
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new("Chọn thư mục khác…")
                                            .size(12.0)
                                            .color(pal.primary),
                                    )
                                    .frame(false),
                                )
                                .on_hover_cursor(CursorIcon::PointingHand)
                                .clicked()
                            {
                                pick_custom_folder = true;
                            }
                            if let Some(target) = modal.current_target() {
                                let full = target.display().to_string();
                                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(format!("Đích: {full}"))
                                                .color(pal.text_muted)
                                                .size(11.5),
                                        )
                                        .truncate(),
                                    )
                                    .on_hover_text(full);
                                });
                            }
                        });
                    });
                });

                ui.add_space(10.0);

                match &mut modal.phase {
                    RelocatePhase::Idle => {
                        ui.label(
                            RichText::new("Hãy chọn ổ đĩa hoặc thư mục đích để kiểm tra.")
                                .color(pal.text_muted)
                                .size(12.2),
                        );
                    }
                    RelocatePhase::Scanning => {
                        ui.horizontal(|ui| {
                            ui.spinner();
                            ui.label(
                                RichText::new("Đang kiểm tra dữ liệu và dung lượng trống…")
                                    .color(pal.text_secondary)
                                    .size(12.4),
                            );
                        });
                    }
                    RelocatePhase::PreflightError { message } => {
                        ui.add(
                            egui::Label::new(
                                RichText::new(message.as_str())
                                    .color(pal.danger_text)
                                    .size(12.4),
                            )
                            .wrap(),
                        );
                    }
                    RelocatePhase::Ready { plan } => {
                        let count = plan.entries.len();
                        let size_str = storage_manager::format_bytes(plan.total_bytes);
                        ui.label(
                            RichText::new(format!("Sẽ di chuyển {count} tệp ({size_str})."))
                                .color(pal.text_primary)
                                .size(12.5),
                        );
                        let identical = plan.identical_count();
                        if identical > 0 {
                            ui.label(
                                RichText::new(format!(
                                    "{identical} tệp giống hệt ở đích sẽ tự động bỏ qua."
                                ))
                                .color(pal.text_muted)
                                .size(11.8),
                            );
                        }
                        let conflicts = plan.conflict_count();
                        if conflicts > 0 {
                            ui.label(
                                RichText::new(format!(
                                    "Phát hiện {conflicts} tệp trùng tên khác nội dung — hệ thống sẽ hỏi cách xử lý."
                                ))
                                .color(Color32::from_rgb(217, 119, 6))
                                .size(12.0),
                            );
                        }
                    }
                    RelocatePhase::Running {
                        done_bytes,
                        total_bytes,
                        current,
                        conflict,
                        ..
                    } => {
                        let frac = if *total_bytes == 0 {
                            1.0
                        } else {
                            (*done_bytes as f32 / *total_bytes as f32).clamp(0.0, 1.0)
                        };
                        ui.add(
                            egui::ProgressBar::new(frac)
                                .desired_width(ui.available_width())
                                .show_percentage(),
                        );
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new(format!(
                                "{} / {}",
                                storage_manager::format_bytes(*done_bytes),
                                storage_manager::format_bytes(*total_bytes)
                            ))
                            .color(pal.text_secondary)
                            .size(12.0),
                        );
                        if !current.as_os_str().is_empty() {
                            ui.add(
                                egui::Label::new(
                                    RichText::new(current.display().to_string())
                                        .color(pal.text_muted)
                                        .size(11.2),
                                )
                                .truncate(),
                            );
                        }

                        let mut resolved_conflict: Option<(ConflictPolicy, bool)> = None;
                        if let Some(active) = conflict.as_mut() {
                            ui.add_space(10.0);
                            egui::Frame::none()
                                .fill(pal.bg_sidebar)
                                .stroke(Stroke::new(1.0_f32, pal.border))
                                .rounding(Rounding::same(8.0))
                                .inner_margin(Margin::same(12.0))
                                .show(ui, |ui| {
                                    ui.label(
                                        RichText::new("Tệp đã tồn tại ở thư mục đích")
                                            .color(pal.text_primary)
                                            .size(13.0)
                                            .strong(),
                                    );
                                    ui.add_space(4.0);
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(active.entry.rel.display().to_string())
                                                .color(pal.text_secondary)
                                                .size(12.0),
                                        )
                                        .wrap(),
                                    );
                                    let dst_lbl = active
                                        .entry
                                        .dst_size
                                        .map(storage_manager::format_bytes)
                                        .unwrap_or_else(|| "?".into());
                                    ui.label(
                                        RichText::new(format!(
                                            "Nguồn: {}  |  Đích: {}",
                                            storage_manager::format_bytes(active.entry.size),
                                            dst_lbl
                                        ))
                                        .color(pal.text_muted)
                                        .size(11.5),
                                    );
                                    ui.add_space(6.0);
                                    ui.checkbox(
                                        &mut active.apply_all,
                                        "Áp dụng cho tất cả tệp trùng còn lại",
                                    );
                                    ui.add_space(8.0);
                                    ui.horizontal(|ui| {
                                        if settings_btn_secondary(ui, "Bỏ qua", pal).clicked() {
                                            resolved_conflict =
                                                Some((ConflictPolicy::Skip, active.apply_all));
                                        }
                                        if settings_btn_secondary(ui, "Giữ cả hai", pal).clicked()
                                        {
                                            resolved_conflict =
                                                Some((ConflictPolicy::KeepBoth, active.apply_all));
                                        }
                                        if settings_btn_primary(ui, "Ghi đè", pal).clicked() {
                                            resolved_conflict =
                                                Some((ConflictPolicy::Overwrite, active.apply_all));
                                        }
                                    });
                                });
                        }
                        if let Some((policy, apply_all)) = resolved_conflict {
                            if let Some(done_conflict) = conflict.take() {
                                let _ = done_conflict.reply.send(Some((policy, apply_all)));
                            }
                        }
                    }
                }

                ui.add_space(16.0);
                let can_start = matches!(modal.phase, RelocatePhase::Ready { .. });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if !is_running {
                        ui.add_enabled_ui(can_start, |ui| {
                            if settings_btn_primary(ui, "Chuyển dữ liệu", pal).clicked() {
                                start_move = true;
                            }
                        });
                        ui.add_space(6.0);
                    }
                    if settings_btn_secondary(ui, "Hủy", pal).clicked() {
                        if is_running {
                            cancel_running = true;
                        } else {
                            close_clicked = true;
                        }
                    }
                });
            });

        if cancel_running {
            if let Some(modal) = self.relocate_modal.as_mut() {
                modal.cancel_if_running();
            }
        } else if close_clicked {
            self.relocate_modal = None;
        } else if let Some(idx) = new_drive_idx {
            let target = self.relocate_modal.as_mut().and_then(|modal| {
                modal.selected_drive = Some(idx);
                modal.custom_target = None;
                modal.current_target()
            });
            if let Some(target) = target {
                self.start_relocate_preflight(ctx, target);
            }
        } else if start_move {
            self.start_relocate_execution(ctx);
        } else if pick_custom_folder && !self.settings_pick_in_flight {
            let modal_id = self.relocate_modal.as_ref().map(|m| m.id).unwrap_or(0);
            self.settings_pick_in_flight = true;
            let tx = GuiTx::new(self.event_tx.clone(), ctx.clone());
            let uin = self.user_uin.clone();
            let epoch = crate::account_manager::account_epoch();
            std::thread::spawn(move || {
                let pick = pick_native_folder_dialog_result(
                    "Chọn thư mục lưu trữ dữ liệu Zalo (Media & Bộ nhớ đệm)",
                );
                let _ = tx.send(GuiEvent::SettingsPathPicked {
                    uin,
                    epoch,
                    purpose: PickPurpose::StorageRoot { modal_id },
                    pick,
                });
            });
        }
    }
}

fn format_move_summary(new_root: &std::path::Path, report: &MoveReport) -> String {
    let mut parts = Vec::new();
    if report.moved > 0 {
        parts.push(format!("{} mới", report.moved));
    }
    if report.overwritten > 0 {
        parts.push(format!("{} ghi đè", report.overwritten));
    }
    if report.kept_both > 0 {
        parts.push(format!("{} giữ cả hai", report.kept_both));
    }
    if report.identical > 0 {
        parts.push(format!("{} trùng khớp", report.identical));
    }
    if report.skipped > 0 {
        parts.push(format!("{} bỏ qua", report.skipped));
    }
    if report.cleanup_failed > 0 {
        parts.push(format!(
            "{} tệp nguồn cũ chưa thể xóa (chạy lại để dọn)",
            report.cleanup_failed
        ));
    }
    if parts.is_empty() {
        format!("Đã chuyển vị trí lưu trữ sang: {}", new_root.display())
    } else {
        format!(
            "Đã chuyển vị trí lưu trữ sang {} ({}).",
            new_root.display(),
            parts.join(", ")
        )
    }
}
