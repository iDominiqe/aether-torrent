pub mod charts;
pub mod details_panel;
pub mod header;
pub mod modals;
pub mod sidebar;
pub mod torrent_list;

use std::path::PathBuf;

use crate::config::AppConfig;

/// Tab active in the bottom analytics & inspector deck.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DetailsTab {
    #[default]
    Speed,
    Peers,
    Files,
    Info,
}

/// State for the "Add Magnet / URL" modal window.
#[derive(Debug, Clone)]
pub struct AddMagnetModalState {
    pub open: bool,
    pub input: String,
    pub custom_folder: PathBuf,
    pub start_paused: bool,
    pub validation_error: Option<String>,
}

impl AddMagnetModalState {
    pub fn open_with(&mut self, default_dir: PathBuf, prefill: String) {
        self.open = true;
        self.input = prefill;
        self.custom_folder = default_dir;
        self.start_paused = false;
        self.validation_error = None;
    }
}

/// State for the torrent deletion confirmation modal.
#[derive(Debug, Clone)]
pub struct DeleteModalState {
    pub torrent_id: usize,
    pub torrent_name: String,
    pub delete_files: bool,
}

/// State for the application settings modal.
#[derive(Debug, Clone)]
pub struct SettingsModalState {
    pub open: bool,
    pub draft: AppConfig,
    pub port_text: String,
    pub validation_error: Option<String>,
}

impl SettingsModalState {
    pub fn open_from(&mut self, current: &AppConfig) {
        self.open = true;
        self.draft = current.clone();
        self.port_text = current
            .listen_port
            .map(|p| p.to_string())
            .unwrap_or_default();
        self.validation_error = None;
    }
}

/// User actions emitted by UI panels and handled centrally in `FerriteApp`.
#[derive(Debug)]
pub enum UiAction {
    PickTorrentFile,
    OpenAddMagnetModal,
    PasteMagnetFromClipboard,
    PasteIntoMagnetModal,
    SubmitAddMagnet,
    PickDefaultDownloadDir,
    PickModalDownloadDir,
    OpenFolder(PathBuf),
    OpenFile(PathBuf),
    RevealInExplorer(PathBuf),
    SetDarkMode(bool),
    SetGlassEffect(bool),
    SetGlassOpacity(f32),
    OpenSettings,
    SaveSettings,
    PauseTorrent(usize),
    ResumeTorrent(usize),
    RequestDeleteTorrent { id: usize, name: String },
    DeleteWithFilesPrompt { id: usize, name: String },
    ConfirmDeleteTorrent { id: usize, delete_files: bool },
    SelectTorrent(Option<usize>),
    InspectTorrentTab { id: usize, tab: DetailsTab },
    SetFileIncluded {
        torrent_id: usize,
        file_index: usize,
        included: bool,
    },
    SetAllFilesIncluded {
        torrent_id: usize,
        included: bool,
    },
    CopyText { label: &'static str, text: String },
}
