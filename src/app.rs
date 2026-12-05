use std::{
    collections::HashSet,
    path::PathBuf,
    sync::mpsc,
    time::{Duration, Instant},
};

use eframe::egui::{self, Color32, CornerRadius, Margin, RichText, Stroke, Vec2};

use crate::{
    config::AppConfig,
    engine::{EngineCommand, EngineEvent, EngineHandle},
    error::AppError,
    models::{
        EngineSnapshot, FilterCategory, ToastNotification, validate_magnet_or_url,
    },
    theme::{ThemePalette, apply_theme},
    ui::{
        AddMagnetModalState, DeleteModalState, DetailsTab, SettingsModalState, UiAction,
        details_panel::render_details_panel,
        header::render_header,
        modals::{render_add_magnet_modal, render_delete_modal, render_settings_modal},
        sidebar::render_sidebar,
        torrent_list::render_torrent_list,
    },
};

enum DialogResult {
    TorrentFile(PathBuf),
    DefaultDownloadDir(PathBuf),
    ModalDownloadDir(PathBuf),
}

pub struct FerriteApp {
    config: AppConfig,
    engine: EngineHandle,
    snapshot: EngineSnapshot,
    active_filter: FilterCategory,
    search_query: String,
    selected_torrent_id: Option<usize>,
    details_tab: DetailsTab,
    add_magnet_modal: AddMagnetModalState,
    delete_modal: Option<DeleteModalState>,
    settings_modal: SettingsModalState,
    toasts: Vec<ToastNotification>,
    dialog_tx: mpsc::Sender<DialogResult>,
    dialog_rx: mpsc::Receiver<DialogResult>,
    theme_applied_dark: Option<bool>,
}

impl FerriteApp {
    pub fn new(cc: &eframe::CreationContext<'_>, config: AppConfig) -> Result<Self, AppError> {
        apply_theme(&cc.egui_ctx, config.dark_mode);
        let engine = EngineHandle::start(config.clone(), cc.egui_ctx.clone())?;
        let snapshot = engine.snapshot();
        let (dialog_tx, dialog_rx) = mpsc::channel();

        let add_magnet_modal = AddMagnetModalState {
            open: false,
            input: String::new(),
            custom_folder: config.download_dir.clone(),
            start_paused: false,
            validation_error: None,
        };
        let settings_modal = SettingsModalState {
            open: false,
            draft: config.clone(),
            port_text: config
                .listen_port
                .map(|p| p.to_string())
                .unwrap_or_default(),
            validation_error: None,
        };

        Ok(Self {
            theme_applied_dark: Some(config.dark_mode),
            config,
            engine,
            snapshot,
            active_filter: FilterCategory::All,
            search_query: String::new(),
            selected_torrent_id: None,
            details_tab: DetailsTab::Files,
            add_magnet_modal,
            delete_modal: None,
            settings_modal,
            toasts: Vec::new(),
            dialog_tx,
            dialog_rx,
        })
    }

    fn push_toast(&mut self, message: impl Into<String>, is_error: bool) {
        self.toasts.push(ToastNotification {
            message: message.into(),
            is_error,
            created_at: Instant::now(),
        });
        if self.toasts.len() > 4 {
            let overflow = self.toasts.len() - 4;
            self.toasts.drain(0..overflow);
        }
    }

    fn poll_background(&mut self) {
        self.snapshot = self.engine.snapshot();

        for event in self.engine.poll_events() {
            match event {
                EngineEvent::Toast { message, is_error } => {
                    self.push_toast(message, is_error);
                }
            }
        }

        while let Ok(res) = self.dialog_rx.try_recv() {
            match res {
                DialogResult::TorrentFile(path) => {
                    self.engine.send(EngineCommand::AddTorrentFile {
                        path,
                        output_folder: None,
                        start_paused: false,
                    });
                }
                DialogResult::DefaultDownloadDir(path) => {
                    self.config.download_dir = path.clone();
                    if self.settings_modal.open {
                        self.settings_modal.draft.download_dir = path.clone();
                    }
                    if let Err(err) = self.config.save() {
                        self.push_toast(err.user_message(), true);
                    } else {
                        self.push_toast(
                            format!("Папка сохранения: {}", path.display()),
                            false,
                        );
                    }
                }
                DialogResult::ModalDownloadDir(path) => {
                    self.add_magnet_modal.custom_folder = path;
                }
            }
        }

        if let Some(selected_id) = self.selected_torrent_id
            && !self.snapshot.torrents.iter().any(|t| t.id == selected_id)
        {
            self.selected_torrent_id = None;
        }

        let now = Instant::now();
        self.toasts
            .retain(|t| now.duration_since(t.created_at) < Duration::from_millis(4500));
    }

    fn handle_drag_and_drop(&mut self, ctx: &egui::Context, palette: &ThemePalette) {
        let hovered = ctx.input(|i| !i.raw.hovered_files.is_empty());
        if hovered {
            egui::Area::new(egui::Id::unique("drag_drop_overlay"))
                .fixed_pos(egui::Pos2::ZERO)
                .order(egui::Order::Foreground)
                .show(ctx, |ui| {
                    let screen = ctx.content_rect();
                    ui.painter().rect_filled(
                        screen,
                        CornerRadius::ZERO,
                        Color32::from_rgba_premultiplied(15, 23, 42, 180),
                    );
                    ui.scope_builder(egui::UiBuilder::new().max_rect(screen), |ui| {
                        ui.centered_and_justified(|ui| {
                            egui::Frame::new()
                                .fill(palette.bg_card)
                                .stroke(Stroke::new(2.0, palette.accent))
                                .corner_radius(CornerRadius::same(14))
                                .inner_margin(Margin::same(28))
                                .show(ui, |ui| {
                                    ui.label(
                                        RichText::new("Отпустите .torrent файл для добавления")
                                            .color(palette.text_primary)
                                            .strong()
                                            .size(18.0),
                                    );
                                });
                        });
                    });
                });
        }

        let dropped = ctx.input(|i| i.raw.dropped_files.clone());
        for file in dropped {
            let path = file.path().to_path_buf();
            let is_torrent = path
                .extension()
                .and_then(|e| e.to_str())
                .map(|e| e.eq_ignore_ascii_case("torrent"))
                .unwrap_or(false);
            if is_torrent {
                self.engine.send(EngineCommand::AddTorrentFile {
                    path,
                    output_folder: None,
                    start_paused: false,
                });
            } else {
                self.push_toast(
                    format!(
                        "Файл «{}» не является .torrent файлом",
                        path.file_name()
                            .and_then(|n| n.to_str())
                            .unwrap_or("без имени")
                    ),
                    true,
                );
            }
        }
    }

    fn handle_actions(&mut self, ctx: &egui::Context, actions: Vec<UiAction>) {
        for action in actions {
            match action {
                UiAction::PickTorrentFile => {
                    let tx = self.dialog_tx.clone();
                    let ctx_clone = ctx.clone();
                    std::thread::spawn(move || {
                        if let Some(path) = rfd::FileDialog::new()
                            .set_title("Выберите .torrent файл")
                            .add_filter("Торрент-файлы", &["torrent"])
                            .pick_file()
                        {
                            let _ = tx.send(DialogResult::TorrentFile(path));
                            ctx_clone.request_repaint();
                        }
                    });
                }
                UiAction::OpenAddMagnetModal => {
                    self.add_magnet_modal
                        .open_with(self.config.download_dir.clone(), String::new());
                }
                UiAction::PasteMagnetFromClipboard => match read_clipboard_text() {
                    Ok(text) => match validate_magnet_or_url(&text) {
                        Ok(normalized) => {
                            self.add_magnet_modal
                                .open_with(self.config.download_dir.clone(), normalized);
                        }
                        Err(err) => {
                            self.push_toast(err.user_message(), true);
                        }
                    },
                    Err(err) => {
                        self.push_toast(err.user_message(), true);
                    }
                },
                UiAction::PasteIntoMagnetModal => match read_clipboard_text() {
                    Ok(text) => {
                        self.add_magnet_modal.input = text.trim().to_string();
                        self.add_magnet_modal.validation_error = None;
                    }
                    Err(err) => {
                        self.add_magnet_modal.validation_error = Some(err.user_message());
                    }
                },
                UiAction::SubmitAddMagnet => {
                    match validate_magnet_or_url(&self.add_magnet_modal.input) {
                        Ok(url) => {
                            let custom = if self.add_magnet_modal.custom_folder
                                == self.config.download_dir
                            {
                                None
                            } else {
                                Some(self.add_magnet_modal.custom_folder.clone())
                            };
                            self.engine.send(EngineCommand::AddMagnetOrUrl {
                                url,
                                output_folder: custom,
                                start_paused: self.add_magnet_modal.start_paused,
                            });
                            self.add_magnet_modal.open = false;
                        }
                        Err(err) => {
                            self.add_magnet_modal.validation_error = Some(err.user_message());
                        }
                    }
                }
                UiAction::PickDefaultDownloadDir => {
                    let tx = self.dialog_tx.clone();
                    let ctx_clone = ctx.clone();
                    let start_dir = self.config.download_dir.clone();
                    std::thread::spawn(move || {
                        let mut dialog =
                            rfd::FileDialog::new().set_title("Выберите папку сохранения");
                        if start_dir.exists() {
                            dialog = dialog.set_directory(&start_dir);
                        }
                        if let Some(path) = dialog.pick_folder() {
                            let _ = tx.send(DialogResult::DefaultDownloadDir(path));
                            ctx_clone.request_repaint();
                        }
                    });
                }
                UiAction::PickModalDownloadDir => {
                    let tx = self.dialog_tx.clone();
                    let ctx_clone = ctx.clone();
                    let start_dir = self.add_magnet_modal.custom_folder.clone();
                    std::thread::spawn(move || {
                        let mut dialog =
                            rfd::FileDialog::new().set_title("Выберите папку для торрента");
                        if start_dir.exists() {
                            dialog = dialog.set_directory(&start_dir);
                        }
                        if let Some(path) = dialog.pick_folder() {
                            let _ = tx.send(DialogResult::ModalDownloadDir(path));
                            ctx_clone.request_repaint();
                        }
                    });
                }
                UiAction::OpenFolder(path) => {
                    if let Err(err) = open_in_explorer(&path) {
                        self.push_toast(err.user_message(), true);
                    }
                }
                UiAction::ToggleTheme => {
                    self.config.dark_mode = !self.config.dark_mode;
                    apply_theme(ctx, self.config.dark_mode);
                    self.theme_applied_dark = Some(self.config.dark_mode);
                    if let Err(err) = self.config.save() {
                        self.push_toast(err.user_message(), true);
                    }
                }
                UiAction::OpenSettings => {
                    self.settings_modal.open_from(&self.config);
                }
                UiAction::SaveSettings => {
                    let trimmed_port = self.settings_modal.port_text.trim();
                    let parsed_port = if trimmed_port.is_empty() {
                        Ok(None)
                    } else {
                        match trimmed_port.parse::<u16>() {
                            Ok(port) if port > 0 => Ok(Some(port)),
                            _ => Err("Укажите порт от 1 до 65535 или оставьте поле пустым"),
                        }
                    };
                    match parsed_port {
                        Ok(port) => {
                            self.settings_modal.draft.listen_port = port;
                            self.config = self.settings_modal.draft.clone();
                            apply_theme(ctx, self.config.dark_mode);
                            self.theme_applied_dark = Some(self.config.dark_mode);
                            match self.config.save() {
                                Ok(()) => {
                                    self.settings_modal.open = false;
                                    self.push_toast("Настройки сохранены", false);
                                }
                                Err(err) => {
                                    self.settings_modal.validation_error =
                                        Some(err.user_message());
                                }
                            }
                        }
                        Err(msg) => {
                            self.settings_modal.validation_error = Some(msg.to_string());
                        }
                    }
                }
                UiAction::PauseTorrent(id) => {
                    self.engine.send(EngineCommand::Pause(id));
                }
                UiAction::ResumeTorrent(id) => {
                    self.engine.send(EngineCommand::Resume(id));
                }
                UiAction::RequestDeleteTorrent { id, name } => {
                    if self.config.confirm_delete {
                        self.delete_modal = Some(DeleteModalState {
                            torrent_id: id,
                            torrent_name: name,
                            delete_files: false,
                        });
                    } else {
                        self.engine.send(EngineCommand::Delete {
                            id,
                            delete_files: false,
                        });
                    }
                }
                UiAction::ConfirmDeleteTorrent { id, delete_files } => {
                    self.engine
                        .send(EngineCommand::Delete { id, delete_files });
                }
                UiAction::SelectTorrent(id) => {
                    self.selected_torrent_id = id;
                }
                UiAction::SetFileIncluded {
                    torrent_id,
                    file_index,
                    included,
                } => {
                    if let Some(torrent) =
                        self.snapshot.torrents.iter().find(|t| t.id == torrent_id)
                    {
                        let mut next: HashSet<usize> = torrent
                            .files
                            .iter()
                            .filter(|f| f.included)
                            .map(|f| f.index)
                            .collect();
                        if included {
                            next.insert(file_index);
                        } else {
                            next.remove(&file_index);
                        }
                        self.engine.send(EngineCommand::SetIncludedFiles {
                            id: torrent_id,
                            included_indices: next,
                        });
                    }
                }
                UiAction::SetAllFilesIncluded {
                    torrent_id,
                    included,
                } => {
                    if let Some(torrent) =
                        self.snapshot.torrents.iter().find(|t| t.id == torrent_id)
                    {
                        let next: HashSet<usize> = if included {
                            torrent.files.iter().map(|f| f.index).collect()
                        } else {
                            HashSet::new()
                        };
                        self.engine.send(EngineCommand::SetIncludedFiles {
                            id: torrent_id,
                            included_indices: next,
                        });
                    }
                }
                UiAction::CopyText { label, text } => match write_clipboard_text(&text) {
                    Ok(()) => {
                        self.push_toast(format!("{label} скопирован(а) в буфер обмена"), false);
                    }
                    Err(err) => {
                        self.push_toast(err.user_message(), true);
                    }
                },
            }
        }
    }

    fn render_toasts(&self, ctx: &egui::Context, palette: &ThemePalette) {
        if self.toasts.is_empty() {
            return;
        }
        ctx.request_repaint_after(Duration::from_millis(250));

        egui::Area::new(egui::Id::unique("toast_notifications"))
            .anchor(egui::Align2::RIGHT_BOTTOM, Vec2::new(-18.0, -18.0))
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                ui.set_max_width(380.0);
                ui.vertical(|ui| {
                    for toast in &self.toasts {
                        let accent = if toast.is_error {
                            palette.danger
                        } else {
                            palette.success
                        };
                        egui::Frame::new()
                            .fill(palette.bg_card)
                            .stroke(Stroke::new(1.5, accent))
                            .corner_radius(CornerRadius::same(10))
                            .inner_margin(Margin::symmetric(14, 10))
                            .show(ui, |ui| {
                                ui.label(
                                    RichText::new(&toast.message)
                                        .color(if toast.is_error {
                                            palette.danger
                                        } else {
                                            palette.text_primary
                                        })
                                        .size(13.0),
                                );
                            });
                    }
                });
            });
    }
}

impl eframe::App for FerriteApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        if self.theme_applied_dark != Some(self.config.dark_mode) {
            apply_theme(&ctx, self.config.dark_mode);
            self.theme_applied_dark = Some(self.config.dark_mode);
        }

        self.poll_background();
        let palette = ThemePalette::for_mode(self.config.dark_mode);
        let mut actions = Vec::new();

        // Keyboard shortcut Ctrl+V to paste magnet link when no input field has focus
        if !ctx.egui_wants_keyboard_input()
            && !self.add_magnet_modal.open
            && !self.settings_modal.open
            && ctx.input(|i| i.modifiers.command && i.key_pressed(egui::Key::V))
        {
            actions.push(UiAction::PasteMagnetFromClipboard);
        }

        render_header(
            ui,
            &palette,
            self.config.dark_mode,
            &self.snapshot,
            &mut self.search_query,
            &mut actions,
        );

        render_sidebar(
            ui,
            &palette,
            &self.snapshot,
            &mut self.active_filter,
            &self.config.download_dir,
            &mut actions,
        );

        if let Some(selected_id) = self.selected_torrent_id
            && let Some(torrent) = self.snapshot.torrents.iter().find(|t| t.id == selected_id)
        {
            render_details_panel(
                ui,
                &palette,
                torrent,
                &mut self.details_tab,
                &mut actions,
            );
        }

        render_torrent_list(
            ui,
            &palette,
            &self.snapshot,
            self.active_filter,
            &self.search_query,
            self.selected_torrent_id,
            &mut actions,
        );

        render_add_magnet_modal(&ctx, &palette, &mut self.add_magnet_modal, &mut actions);
        render_delete_modal(&ctx, &palette, &mut self.delete_modal, &mut actions);
        render_settings_modal(&ctx, &palette, &mut self.settings_modal, &mut actions);

        self.handle_drag_and_drop(&ctx, &palette);
        self.handle_actions(&ctx, actions);
        self.render_toasts(&ctx, &palette);
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        let _ = self.config.save();
        self.engine.shutdown();
    }
}

fn read_clipboard_text() -> Result<String, AppError> {
    let mut clipboard =
        arboard::Clipboard::new().map_err(|e| AppError::Clipboard(e.to_string()))?;
    clipboard
        .get_text()
        .map_err(|e| AppError::Clipboard(e.to_string()))
}

fn write_clipboard_text(text: &str) -> Result<(), AppError> {
    let mut clipboard =
        arboard::Clipboard::new().map_err(|e| AppError::Clipboard(e.to_string()))?;
    clipboard
        .set_text(text.to_string())
        .map_err(|e| AppError::Clipboard(e.to_string()))
}

fn open_in_explorer(path: &std::path::Path) -> Result<(), AppError> {
    let target = if path.exists() {
        path.to_path_buf()
    } else {
        std::fs::create_dir_all(path)
            .map_err(|e| AppError::ExplorerLaunch(format!("папка не найдена: {e}")))?;
        path.to_path_buf()
    };

    #[cfg(target_os = "windows")]
    {
        std::process::Command::new("explorer")
            .arg(&target)
            .spawn()
            .map_err(|e| AppError::ExplorerLaunch(e.to_string()))?;
    }

    #[cfg(not(target_os = "windows"))]
    {
        let _ = target;
    }

    Ok(())
}
