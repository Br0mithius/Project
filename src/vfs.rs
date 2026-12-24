//! The app's file access. Natively these are `std::fs` itself (re-exported, so nothing
//! changes; the WASI build used to check the engine has its own). The browser build
//! (wasm32-unknown-unknown) has no file system: files live in memory, start from the
//! data compiled into the program (`paths::data_dir`), and the small text files the user
//! makes (pool, decks, rules, settings) are kept in the browser's localStorage, so they are
//! still there next visit.

#[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
pub use std::fs::{
    copy, create_dir_all, metadata, read, read_dir, read_to_string, remove_dir, remove_dir_all,
    remove_file, rename, write,
};

#[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
pub fn exists(p: impl AsRef<std::path::Path>) -> bool {
    p.as_ref().exists()
}

#[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
pub fn is_dir(p: impl AsRef<std::path::Path>) -> bool {
    p.as_ref().is_dir()
}

/// Appends `bytes` to the file, creating it if needed.
#[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
pub fn append(p: impl AsRef<std::path::Path>, bytes: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    std::fs::OpenOptions::new().create(true).append(true).open(p)?.write_all(bytes)
}

/// Takes in what another tab of the page has written to the file since this one last read or
/// wrote it; true if there was something new. (Natively files are read from disk each time.)
#[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
pub fn refresh(_: impl AsRef<std::path::Path>) -> bool {
    false
}

#[cfg(all(target_arch = "wasm32", target_os = "unknown"))]
pub use web::*;

#[cfg(all(target_arch = "wasm32", target_os = "unknown"))]
mod web {
    use std::cell::RefCell;
    use std::collections::BTreeMap;
    use std::ffi::OsString;
    use std::io::{Error, ErrorKind, Result};
    use std::path::Path;

    /// Files larger than this stay in memory only (localStorage holds about 5 MB in all).
    const KEEP_MAX: usize = 256 * 1024;
    const PREFIX: &str = "clo-vfs:";
    /// Real games can't be made again: their log may grow larger, and when a new version of
    /// one of these files can't be kept, the last one that was stays for the next visit.
    const LOG: &str = "/games.json";
    const LOG_MAX: usize = 1024 * 1024;
    const KEEP_LAST: [&str; 2] = [LOG, "/game_night.json"];

    thread_local! {
        static FILES: RefCell<Option<BTreeMap<String, Vec<u8>>>> = const { RefCell::new(None) };
    }

    fn key(p: &Path) -> String {
        let s = p.to_string_lossy().replace('\\', "/");
        let mut parts: Vec<&str> = Vec::new();
        for part in s.split('/') {
            match part {
                "" | "." => {}
                ".." => {
                    parts.pop();
                }
                x => parts.push(x),
            }
        }
        format!("/{}", parts.join("/"))
    }

    fn storage() -> Option<web_sys::Storage> {
        web_sys::window()?.local_storage().ok()?
    }

    fn with<R>(f: impl FnOnce(&mut BTreeMap<String, Vec<u8>>) -> R) -> R {
        FILES.with(|cell| {
            let mut files = cell.borrow_mut();
            let map = files.get_or_insert_with(|| {
                let mut m = BTreeMap::new();
                if let Some(s) = storage() {
                    let n = s.length().unwrap_or(0);
                    for i in 0..n {
                        let Ok(Some(k)) = s.key(i) else { continue };
                        if let Some(path) = k.strip_prefix(PREFIX) {
                            if let Ok(Some(v)) = s.get_item(&k) {
                                m.insert(path.to_string(), v.into_bytes());
                            }
                        }
                    }
                }
                m
            });
            f(map)
        })
    }

    thread_local! {
        /// Files the browser refused to keep (storage full), for the app to warn about.
        static NOT_KEPT: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
        /// Files whose copy in memory is newer than the one the browser holds.
        static AHEAD: RefCell<std::collections::BTreeSet<String>> =
            const { RefCell::new(std::collections::BTreeSet::new()) };
    }

    /// Takes in what another tab has written to the file since this one last read or wrote it;
    /// true if there was something new. A file this tab couldn't store is left as it is here.
    pub fn refresh(p: impl AsRef<Path>) -> bool {
        let k = key(p.as_ref());
        if AHEAD.with(|a| a.borrow().contains(&k)) {
            return false;
        }
        let Some(Ok(Some(now))) = storage().map(|s| s.get_item(&format!("{}{}", PREFIX, k))) else {
            return false;
        };
        with(|m| {
            if m.get(&k).is_some_and(|v| v == now.as_bytes()) {
                return false;
            }
            m.insert(k, now.into_bytes());
            true
        })
    }

    /// Takes the files written since the last call that won't be there next visit:
    /// larger than the browser storage takes per file, or refused because it is full.
    pub fn take_not_kept() -> Vec<String> {
        NOT_KEPT.with(|n| std::mem::take(&mut *n.borrow_mut()))
    }

    fn keep(k: &str, bytes: &[u8]) {
        let Some(s) = storage() else { return };
        let item = format!("{}{}", PREFIX, k);
        let kept = match std::str::from_utf8(bytes) {
            Ok(text) if bytes.len() <= if k.ends_with(LOG) { LOG_MAX } else { KEEP_MAX } => s.set_item(&item, text).is_ok(),
            _ => false,
        };
        AHEAD.with(|a| {
            let mut a = a.borrow_mut();
            if kept { a.remove(k) } else { a.insert(k.to_string()) }
        });
        if !kept {
            // Never leave an older copy to come back next visit (but see `KEEP_LAST`).
            if !KEEP_LAST.iter().any(|f| k.ends_with(f)) {
                let _ = s.remove_item(&item);
            }
            // (The compiled-in files come back by themselves; the opponents' cache is rebuilt.)
            let user_file = !["cards.json", "sim_card_values_default.tsv", "gauntlet_cache"]
                .iter()
                .any(|f| k.contains(f));
            if user_file {
                NOT_KEPT.with(|n| n.borrow_mut().push(k.to_string()));
            }
        }
    }

    fn forget(k: &str) {
        if let Some(s) = storage() {
            let _ = s.remove_item(&format!("{}{}", PREFIX, k));
        }
    }

    fn missing(p: &Path) -> Error {
        Error::new(ErrorKind::NotFound, format!("{} not found", p.display()))
    }

    pub fn read(p: impl AsRef<Path>) -> Result<Vec<u8>> {
        let p = p.as_ref();
        with(|m| m.get(&key(p)).cloned()).ok_or_else(|| missing(p))
    }

    pub fn read_to_string(p: impl AsRef<Path>) -> Result<String> {
        String::from_utf8(read(p)?).map_err(|e| Error::new(ErrorKind::InvalidData, e))
    }

    pub fn write(p: impl AsRef<Path>, contents: impl AsRef<[u8]>) -> Result<()> {
        let k = key(p.as_ref());
        let bytes = contents.as_ref().to_vec();
        keep(&k, &bytes);
        with(|m| m.insert(k, bytes));
        Ok(())
    }

    pub fn append(p: impl AsRef<Path>, bytes: &[u8]) -> Result<()> {
        let mut all = read(p.as_ref()).unwrap_or_default();
        all.extend_from_slice(bytes);
        write(p, all)
    }

    pub fn exists(p: impl AsRef<Path>) -> bool {
        let k = key(p.as_ref());
        let dir = format!("{}/", k);
        with(|m| m.contains_key(&k) || m.range(dir.clone()..).next().is_some_and(|(f, _)| f.starts_with(&dir)))
    }

    pub fn is_dir(p: impl AsRef<Path>) -> bool {
        let k = key(p.as_ref());
        exists(p) && !with(|m| m.contains_key(&k))
    }

    /// Folders exist while they hold a file; nothing to make.
    pub fn create_dir_all(_: impl AsRef<Path>) -> Result<()> {
        Ok(())
    }

    pub fn remove_file(p: impl AsRef<Path>) -> Result<()> {
        let p = p.as_ref();
        let k = key(p);
        forget(&k);
        with(|m| m.remove(&k)).map(|_| ()).ok_or_else(|| missing(p))
    }

    pub fn remove_dir_all(p: impl AsRef<Path>) -> Result<()> {
        let dir = format!("{}/", key(p.as_ref()));
        let gone: Vec<String> = with(|m| m.keys().filter(|k| k.starts_with(&dir)).cloned().collect());
        for k in gone {
            forget(&k);
            with(|m| m.remove(&k));
        }
        Ok(())
    }

    pub fn remove_dir(p: impl AsRef<Path>) -> Result<()> {
        remove_dir_all(p)
    }

    pub fn rename(from: impl AsRef<Path>, to: impl AsRef<Path>) -> Result<()> {
        let bytes = read(from.as_ref())?;
        write(to, bytes)?;
        remove_file(from)
    }

    pub fn copy(from: impl AsRef<Path>, to: impl AsRef<Path>) -> Result<u64> {
        let bytes = read(from)?;
        let n = bytes.len() as u64;
        write(to, bytes)?;
        Ok(n)
    }

    /// No modification times in the web build.
    pub fn metadata(p: impl AsRef<Path>) -> Result<Metadata> {
        if exists(p.as_ref()) { Ok(Metadata) } else { Err(missing(p.as_ref())) }
    }

    pub struct Metadata;

    impl Metadata {
        pub fn modified(&self) -> Result<web_time::SystemTime> {
            Err(Error::new(ErrorKind::Unsupported, "no file times in the web version"))
        }
    }

    pub struct DirEntry(String);

    impl DirEntry {
        pub fn file_name(&self) -> OsString {
            OsString::from(self.0.clone())
        }
    }

    /// Every file under `dir` (any depth), with its path.
    pub fn files_under(dir: impl AsRef<Path>) -> Vec<(String, Vec<u8>)> {
        let d = format!("{}/", key(dir.as_ref()).trim_end_matches('/'));
        with(|m| m.iter().filter(|(k, _)| k.starts_with(&d)).map(|(k, v)| (k.clone(), v.clone())).collect())
    }

    /// The files and folders directly in `p`.
    pub fn read_dir(p: impl AsRef<Path>) -> Result<std::vec::IntoIter<Result<DirEntry>>> {
        let dir = format!("{}/", key(p.as_ref()).trim_end_matches('/'));
        let mut names: Vec<String> = with(|m| {
            m.keys()
                .filter_map(|k| k.strip_prefix(&dir))
                .map(|rest| rest.split('/').next().unwrap_or("").to_string())
                .collect()
        });
        names.dedup();
        if names.is_empty() {
            return Err(missing(p.as_ref()));
        }
        Ok(names.into_iter().map(|n| Ok(DirEntry(n))).collect::<Vec<_>>().into_iter())
    }
}
