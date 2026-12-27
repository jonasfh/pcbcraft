//! Native or browser file dialogs that yield logical paths.

/// Why a picker call failed or was cancelled.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum PickerError {
    #[error("{0}")]
    Failed(String),
}

/// A path the user picked, valid for [`crate::FileStore`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PickedPath(pub String);

/// Ask the user to open, save or pick a folder.
///
/// # Do not
/// - Open `std::fs` or `rfd` from shared UI crates; the app supplies an implementation.
pub trait FilePicker: Send + Sync {
    fn pick_open(
        &self,
        title: &str,
        extensions: &[&str],
    ) -> Result<Option<PickedPath>, PickerError>;
    fn pick_save(
        &self,
        title: &str,
        suggested_name: &str,
        extensions: &[&str],
    ) -> Result<Option<PickedPath>, PickerError>;
    fn pick_folder(&self, title: &str) -> Result<Option<PickedPath>, PickerError>;
}
