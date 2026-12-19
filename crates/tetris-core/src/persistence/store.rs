//! Reading and writing the game's saved files.
//!
//! Three properties matter here, and each is enforced in one place so neither
//! store has to remember them:
//!
//! * **A save never corrupts the previous one.** Writes go to a temporary file
//!   in the same directory, are flushed to disk, and only then renamed over the
//!   target. A rename within a directory is atomic, so a reader sees either the
//!   old file or the new one, never a truncated mix.
//! * **Saved files stay private.** On Unix the directory is created as `0700`
//!   and the files as `0600`, so another account on the machine cannot read or
//!   rewrite them. Windows has no such mode bits; there the privacy comes from
//!   the location instead, since everything under the roaming application data
//!   folder already lives inside the user's own profile.
//! * **A damaged file never takes the game down.** Anything unreadable is set
//!   aside rather than parsed or deleted, and the caller continues with
//!   defaults.

use std::fs::{self, File, OpenOptions};
use std::io::{ErrorKind, Read, Write};
#[cfg(unix)]
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};

use serde::Serialize;
use serde::de::DeserializeOwned;

/// Largest saved file the game will read.
///
/// Both stores hold a few hundred bytes. A file beyond this size is either
/// corrupt or hostile, and parsing it would mean handing an unbounded
/// allocation to whatever wrote it.
const MAX_FILE_BYTES: u64 = 64 * 1024;

/// Permissions for the data directory: owner access only.
#[cfg(unix)]
const DIRECTORY_MODE: u32 = 0o700;

/// Permissions for saved files: owner read and write only.
#[cfg(unix)]
const FILE_MODE: u32 = 0o600;

/// Why a saved file could not be written.
#[derive(Debug)]
pub enum StoreError {
    /// The per-user data directory could not be determined, so there is
    /// nowhere to save.
    NoHomeDirectory,
    /// The filesystem rejected the write.
    Io(std::io::Error),
    /// The value could not be encoded.
    Encode(serde_json::Error),
}

impl std::fmt::Display for StoreError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            StoreError::NoHomeDirectory => {
                write!(formatter, "could not locate the user's data directory")
            }
            StoreError::Io(error) => write!(formatter, "could not write the file: {error}"),
            StoreError::Encode(error) => write!(formatter, "could not encode the data: {error}"),
        }
    }
}

impl std::error::Error for StoreError {}

impl From<std::io::Error> for StoreError {
    fn from(error: std::io::Error) -> Self {
        StoreError::Io(error)
    }
}

impl From<serde_json::Error> for StoreError {
    fn from(error: serde_json::Error) -> Self {
        StoreError::Encode(error)
    }
}

/// The directory holding the game's saved files.
///
/// Each platform reserves a different place for an application's own data, and
/// putting the files anywhere else is how saves end up in a backup nobody
/// wanted or outside one somebody did:
///
/// * macOS: `~/Library/Application Support/Tetris`
/// * Windows: `%APPDATA%\Tetris`
/// * Everywhere else: `$XDG_DATA_HOME/tetris`, or `~/.local/share/tetris`
pub fn data_directory() -> Result<PathBuf, StoreError> {
    #[cfg(target_os = "macos")]
    {
        Ok(home_directory()?
            .join("Library")
            .join("Application Support")
            .join("Tetris"))
    }

    #[cfg(target_os = "windows")]
    {
        // Roaming rather than local: a few hundred bytes of records and
        // settings are exactly what a roaming profile is for.
        let roaming =
            non_empty_var("APPDATA").map_or_else(|| home_directory().map(|home| home.join("AppData").join("Roaming")), Ok)?;
        Ok(roaming.join("Tetris"))
    }

    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        // The directory name is lowercase here because that is the convention
        // everywhere this branch applies.
        let base = match non_empty_var("XDG_DATA_HOME") {
            Some(directory) => directory,
            None => home_directory()?.join(".local").join("share"),
        };
        Ok(base.join("tetris"))
    }
}

/// The user's home directory, as the platform reports it.
#[cfg(any(
    target_os = "macos",
    target_os = "windows",
    not(any(target_os = "macos", target_os = "windows"))
))]
fn home_directory() -> Result<PathBuf, StoreError> {
    #[cfg(windows)]
    let variable = "USERPROFILE";
    #[cfg(not(windows))]
    let variable = "HOME";

    non_empty_var(variable).ok_or(StoreError::NoHomeDirectory)
}

/// An environment variable as a path, treating "set but empty" as "not set".
fn non_empty_var(name: &str) -> Option<PathBuf> {
    non_empty_path(std::env::var_os(name))
}

/// The rule itself, kept separate from the environment so it can be tested
/// without a test having to mutate global state to do it.
///
/// An empty value would otherwise resolve to the filesystem root, which is the
/// last place saved games should land.
fn non_empty_path(value: Option<std::ffi::OsString>) -> Option<PathBuf> {
    let value = value?;
    if value.is_empty() {
        return None;
    }
    Some(PathBuf::from(value))
}

/// Reads and decodes the file at `path`.
///
/// Returns `None` when there is nothing usable to read: no file yet, a file too
/// large to trust, or contents that do not parse. A file that exists but cannot
/// be parsed is moved aside first, so the player's data is preserved for
/// inspection instead of being silently overwritten on the next save.
pub fn read<T: DeserializeOwned>(path: &Path) -> Option<T> {
    let mut file = match File::open(path) {
        Ok(file) => file,
        Err(error) => {
            if error.kind() != ErrorKind::NotFound {
                log::warn!("could not open {}: {error}", path.display());
            }
            return None;
        }
    };

    match file.metadata() {
        Ok(metadata) if metadata.len() > MAX_FILE_BYTES => {
            log::warn!(
                "{} is {} bytes, past the {MAX_FILE_BYTES} byte limit; ignoring it",
                path.display(),
                metadata.len()
            );
            set_aside(path);
            return None;
        }
        Ok(_) => {}
        Err(error) => {
            log::warn!("could not inspect {}: {error}", path.display());
            return None;
        }
    }

    // Read through a limited reader as well as checking the length: the file
    // could grow between the two calls.
    let mut contents = String::new();
    if let Err(error) = Read::take(&mut file, MAX_FILE_BYTES).read_to_string(&mut contents) {
        log::warn!("could not read {}: {error}", path.display());
        return None;
    }

    match serde_json::from_str(&contents) {
        Ok(value) => Some(value),
        Err(error) => {
            log::warn!("{} is not valid saved data: {error}", path.display());
            set_aside(path);
            None
        }
    }
}

/// Encodes `value` and replaces the file at `path` with it, atomically.
pub fn write<T: Serialize>(path: &Path, value: &T) -> Result<(), StoreError> {
    let directory = path.parent().ok_or_else(|| {
        StoreError::Io(std::io::Error::new(
            ErrorKind::InvalidInput,
            "the save path has no parent directory",
        ))
    })?;
    create_private_directory(directory)?;

    let encoded = serde_json::to_vec_pretty(value)?;

    // The temporary file sits beside the target so the rename stays within one
    // filesystem, which is what makes it atomic.
    let temporary_path = path.with_extension("json.tmp");
    {
        let mut options = OpenOptions::new();
        options.write(true).create(true).truncate(true);
        #[cfg(unix)]
        options.mode(FILE_MODE);

        let mut temporary = options.open(&temporary_path)?;
        temporary.write_all(&encoded)?;
        // Without this the rename can land before the contents do, leaving an
        // empty file behind a power loss.
        temporary.sync_all()?;
    }

    if let Err(error) = fs::rename(&temporary_path, path) {
        let _ = fs::remove_file(&temporary_path);
        return Err(StoreError::Io(error));
    }
    Ok(())
}

/// Deletes the file at `path`, treating "already gone" as success.
pub fn remove(path: &Path) -> Result<(), StoreError> {
    match fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(()),
        Err(error) => Err(StoreError::Io(error)),
    }
}

/// Creates `directory` if needed and, where the platform has a notion of it,
/// restricts it to its owner.
fn create_private_directory(directory: &Path) -> Result<(), StoreError> {
    fs::create_dir_all(directory)?;

    #[cfg(unix)]
    {
        // `create_dir_all` applies the process umask, which may be more
        // permissive than intended, so the mode is set explicitly afterwards.
        let mut permissions = fs::metadata(directory)?.permissions();
        if permissions.mode() & 0o777 != DIRECTORY_MODE {
            permissions.set_mode(DIRECTORY_MODE);
            fs::set_permissions(directory, permissions)?;
        }
    }

    Ok(())
}

/// Renames an unreadable file out of the way so the next save does not destroy
/// it.
fn set_aside(path: &Path) {
    let quarantine = path.with_extension("json.unreadable");
    match fs::rename(path, &quarantine) {
        Ok(()) => log::warn!("moved unreadable data to {}", quarantine.display()),
        Err(error) => log::warn!("could not move {} aside: {error}", path.display()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_value_survives_a_write_and_read_round_trip() {
        let directory = tempfile::tempdir().expect("a temporary directory");
        let path = directory.path().join("value.json");

        write(&path, &vec![1_u32, 2, 3]).expect("the write to succeed");
        assert_eq!(read::<Vec<u32>>(&path), Some(vec![1, 2, 3]));
    }

    #[test]
    fn reading_a_file_that_does_not_exist_yet_is_not_an_error() {
        let directory = tempfile::tempdir().expect("a temporary directory");
        let path = directory.path().join("missing.json");
        assert_eq!(read::<Vec<u32>>(&path), None);
    }

    #[cfg(unix)]
    #[test]
    fn saved_files_are_readable_only_by_their_owner() {
        let directory = tempfile::tempdir().expect("a temporary directory");
        let path = directory.path().join("nested").join("value.json");

        write(&path, &42_u32).expect("the write to succeed");

        let file_mode = fs::metadata(&path).unwrap().permissions().mode() & 0o777;
        assert_eq!(file_mode, FILE_MODE, "file mode was {file_mode:o}");

        let directory_mode = fs::metadata(path.parent().unwrap())
            .unwrap()
            .permissions()
            .mode()
            & 0o777;
        assert_eq!(
            directory_mode, DIRECTORY_MODE,
            "directory mode was {directory_mode:o}"
        );
    }

    #[test]
    fn a_write_leaves_no_temporary_file_behind() {
        let directory = tempfile::tempdir().expect("a temporary directory");
        let path = directory.path().join("value.json");

        write(&path, &7_u32).expect("the write to succeed");

        let leftovers: Vec<_> = fs::read_dir(directory.path())
            .unwrap()
            .filter_map(Result::ok)
            .map(|entry| entry.file_name())
            .filter(|name| name.to_string_lossy().ends_with(".tmp"))
            .collect();
        assert!(leftovers.is_empty(), "left behind {leftovers:?}");
    }

    #[test]
    fn overwriting_replaces_the_previous_contents_completely() {
        let directory = tempfile::tempdir().expect("a temporary directory");
        let path = directory.path().join("value.json");

        write(&path, &vec![1_u32, 2, 3, 4, 5]).expect("the first write to succeed");
        write(&path, &vec![9_u32]).expect("the second write to succeed");

        assert_eq!(read::<Vec<u32>>(&path), Some(vec![9]));
    }

    #[test]
    fn unparsable_data_is_set_aside_rather_than_parsed_or_lost() {
        let directory = tempfile::tempdir().expect("a temporary directory");
        let path = directory.path().join("value.json");
        fs::write(&path, b"this is not json").unwrap();

        assert_eq!(read::<Vec<u32>>(&path), None);
        assert!(!path.exists(), "the damaged file should have been moved");
        assert!(
            path.with_extension("json.unreadable").exists(),
            "the damaged file should have been kept"
        );
    }

    #[test]
    fn an_oversized_file_is_refused_without_being_read_into_memory() {
        let directory = tempfile::tempdir().expect("a temporary directory");
        let path = directory.path().join("value.json");
        let oversized = vec![b'a'; (MAX_FILE_BYTES + 1) as usize];
        fs::write(&path, &oversized).unwrap();

        assert_eq!(read::<Vec<u32>>(&path), None);
        assert!(path.with_extension("json.unreadable").exists());
    }

    #[test]
    fn removing_a_file_that_is_already_gone_succeeds() {
        let directory = tempfile::tempdir().expect("a temporary directory");
        let path = directory.path().join("value.json");

        write(&path, &1_u32).expect("the write to succeed");
        remove(&path).expect("the first removal to succeed");
        remove(&path).expect("removing twice to be harmless");
        assert!(!path.exists());
    }

    #[test]
    fn the_data_directory_sits_where_the_platform_reserves_for_app_data() {
        let directory = data_directory().expect("a data directory in the test environment");

        #[cfg(target_os = "macos")]
        assert!(
            directory.ends_with("Library/Application Support/Tetris"),
            "unexpected directory: {}",
            directory.display()
        );

        #[cfg(target_os = "windows")]
        assert!(
            directory.ends_with("Tetris"),
            "unexpected directory: {}",
            directory.display()
        );

        #[cfg(not(any(target_os = "macos", target_os = "windows")))]
        assert!(
            directory.ends_with("tetris"),
            "unexpected directory: {}",
            directory.display()
        );

        // Wherever it lands, it must be an absolute path with the application's
        // own folder at the end, never a bare relative name.
        assert!(directory.is_absolute(), "{} is not absolute", directory.display());
    }

    #[test]
    fn an_empty_environment_value_counts_as_unset() {
        use std::ffi::OsString;

        // A variable set to nothing would otherwise resolve to the filesystem
        // root, which is the last place saved games should land.
        assert_eq!(non_empty_path(Some(OsString::from(""))), None);
        assert_eq!(non_empty_path(None), None);
        assert_eq!(
            non_empty_path(Some(OsString::from("/somewhere"))),
            Some(PathBuf::from("/somewhere"))
        );
    }
}
