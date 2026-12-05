use thiserror::Error;

/// Structured application error type with human-readable Russian diagnostics.
#[derive(Debug, Error)]
pub enum AppError {
    #[error("Ошибка инициализации BitTorrent-сессии: {0}")]
    SessionInit(String),

    #[error("Некорректные данные: {0}")]
    InvalidInput(String),

    #[error("Не удалось прочитать файл торрента «{path}»: {source}")]
    TorrentRead {
        path: String,
        #[source]
        source: std::io::Error,
    },

    #[error("Не удалось добавить торрент: {0}")]
    TorrentAdd(String),

    #[error("Ошибка управления торрентом: {0}")]
    TorrentAction(String),

    #[error("Ошибка сохранения или загрузки настроек: {0}")]
    Config(String),

    #[error("Не удалось обратиться к буферу обмена: {0}")]
    Clipboard(String),

    #[error("Не удалось открыть папку в Проводнике: {0}")]
    ExplorerLaunch(String),
}

impl AppError {
    /// Returns a clean, user-facing description suitable for UI banners and toasts.
    pub fn user_message(&self) -> String {
        self.to_string()
    }
}
