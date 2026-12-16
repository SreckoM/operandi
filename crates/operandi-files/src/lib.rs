//! Operandi's one safe file writer (Astra P9-003, P7-009; Jason
//! 2026-11-22: "a save either fully replaces the old file or leaves it
//! untouched").
//!
//! Every save of a scene, image, export or bake goes through
//! [`write_atomic`] or [`write_atomic_with`]:
//!
//! 1. The new contents go to a temporary file beside the destination, with
//!    a name no other writer uses (process id and a counter) and created
//!    with `create_new`, so an existing file, ours or anyone's, is never
//!    taken over.
//! 2. The temporary is flushed to disk (`sync_all`) before it replaces the
//!    destination, so a power cut can't leave a renamed but empty file.
//! 3. It is renamed over the destination in one step, then the folder is
//!    synced so the rename itself is on disk.
//! 4. On any error only our own temporary is removed; the destination is
//!    as it was.
pub mod digest;

use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

/// Largest side, in pixels, of a paint image or a baked texture.
pub const MAX_TEXTURE_SIDE: u32 = 16_384;

static NEXT: AtomicU64 = AtomicU64::new(0);

thread_local! {
    static REFUSE_NEXT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Tests: the next write on this thread fails as if its temporary file
/// couldn't be created, so a test can check what a failed save leaves.
/// (Temporary names are unique, so a planted file can't cause it.)
#[doc(hidden)]
pub fn refuse_next_write_on_this_thread() {
    REFUSE_NEXT.with(|r| r.set(true));
}

/// A temporary name beside `path` that no other call or process uses. The
/// destination's own extension stays last, for tools watching the folder.
fn temporary_beside(path: &Path) -> Result<PathBuf, String> {
    let name = path
        .file_name()
        .ok_or_else(|| format!("{} names no file", path.display()))?
        .to_string_lossy();
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    Ok(path.with_file_name(format!(".{name}.{}-{n}.operandi-tmp", std::process::id())))
}

/// Writes `data` to `path` atomically (see the crate comment).
pub fn write_atomic(path: &Path, data: &[u8]) -> Result<(), String> {
    write_atomic_with(path, |temp| {
        let mut file = OpenOptions::new()
            .write(true)
            .truncate(true)
            .open(temp)
            .map_err(|e| e.to_string())?;
        file.write_all(data).map_err(|e| e.to_string())
    })
}

/// `write_atomic` for a writer that fills the file itself, given its path
/// (an image encoder, a C library). The temporary exists, empty, when
/// `fill` runs; `fill` may replace it.
pub fn write_atomic_with(
    path: &Path,
    fill: impl FnOnce(&Path) -> Result<(), String>,
) -> Result<(), String> {
    write_replacing(path, fill, true)
}

/// `write_atomic_with` without waiting for the disk: the file still
/// appears whole or not at all if the program stops, but a power cut
/// straight after may lose or tear it. Only for a file whose reader
/// checks it (a checksum) and that is one of many written together: a
/// sync per file took most of 19 s for the 2,000 mesh files of a recovery
/// journal. Call [`sync_folder`] on one of them once all are written.
pub fn write_atomic_unsynced_with(
    path: &Path,
    fill: impl FnOnce(&Path) -> Result<(), String>,
) -> Result<(), String> {
    write_replacing(path, fill, false)
}

/// The one safe file writer: `fill` writes a temporary beside `path`,
/// which then takes its place; `synced` waits for the disk first and puts
/// the folder's entry on disk after.
fn write_replacing(
    path: &Path,
    fill: impl FnOnce(&Path) -> Result<(), String>,
    synced: bool,
) -> Result<(), String> {
    let temp = temporary_beside(path)?;
    if REFUSE_NEXT.with(|r| r.replace(false)) {
        return Err(format!(
            "Cannot create a temporary file beside {}: refused for a test",
            path.display()
        ));
    }
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temp)
        .map_err(|e| {
            format!(
                "Cannot create a temporary file beside {}: {e}",
                path.display()
            )
        })?;
    let result = (|| {
        fill(&temp)?;
        // Opened for writing: Windows refuses to flush (FlushFileBuffers)
        // a file opened read-only ("Access is denied"), which made every
        // save fail there. Opening it without truncate keeps what `fill`
        // wrote.
        if synced {
            retry_while_busy(|| {
                OpenOptions::new()
                    .write(true)
                    .open(&temp)
                    .and_then(|f| f.sync_all())
            })
            .map_err(|e| format!("Cannot write {}: {e}", path.display()))?;
        }
        retry_while_busy(|| fs::rename(&temp, path))
            .map_err(|e| format!("Cannot replace {}: {e}", path.display()))?;
        if synced {
            sync_folder(path);
        }
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temp);
    }
    result
}

/// Waits between tries of a step another program has the file busy for:
/// 50, 100, 200, 400 and 800 ms, about 1.5 s in all. Windows antivirus
/// (Defender) and sync tools open a just-written file for a moment, and
/// Windows then refuses our flush or rename with "Access is denied" (os
/// error 5) or "in use" (32) (#832).
const BUSY_WAITS_MS: [u64; 5] = [50, 100, 200, 400, 800];

/// Runs `step`, trying again after each of [`BUSY_WAITS_MS`] while it
/// fails because another program has the file busy; any other error, or
/// the last try's, is returned as it is.
fn retry_while_busy<T>(mut step: impl FnMut() -> std::io::Result<T>) -> std::io::Result<T> {
    for wait in BUSY_WAITS_MS {
        match step() {
            Err(e) if is_busy(&e) => std::thread::sleep(std::time::Duration::from_millis(wait)),
            done => return done,
        }
    }
    step()
}

/// Whether `e` says another program has the file open for now: access
/// denied, or (Windows) a sharing or lock violation.
fn is_busy(e: &std::io::Error) -> bool {
    /// ERROR_SHARING_VIOLATION and ERROR_LOCK_VIOLATION.
    const WINDOWS_IN_USE: [i32; 2] = [32, 33];
    e.kind() == std::io::ErrorKind::PermissionDenied
        || (cfg!(windows)
            && e.raw_os_error()
                .is_some_and(|c| WINDOWS_IN_USE.contains(&c)))
}

/// Puts the folder's entry for `path` on disk (POSIX needs it for the
/// rename to survive a power cut; elsewhere it isn't possible or needed).
pub fn sync_folder(path: &Path) {
    #[cfg(unix)]
    if let Some(dir) = path.parent() {
        let dir = if dir.as_os_str().is_empty() {
            Path::new(".")
        } else {
            dir
        };
        if let Ok(d) = File::open(dir) {
            let _ = d.sync_all();
        }
    }
    #[cfg(not(unix))]
    let _ = path;
}

/// Reads all of `path`, refusing a file over `limit` bytes before reading
/// it, and a file the memory can't hold with an error instead of stopping
/// the program (hidden-limits A2, B7: the old fixed 4 GiB cap refused real
/// scenes; this limit only guards against a damaged size).
pub fn read_whole(path: &Path, limit: u64) -> Result<Vec<u8>, String> {
    read_whole_with(path, limit, &mut |_, _| true)
}

/// Files at least this big are mapped by [`view_whole`] instead of read:
/// below it the copy is cheap and a mapping only adds system calls.
const MAP_FROM_BYTES: u64 = 64 << 20;

/// A file's contents for reading: a mapping of a big file, the bytes of a
/// small one.
pub enum FileBytes {
    Mapped(memmap2::Mmap),
    Read(Vec<u8>),
}

impl std::ops::Deref for FileBytes {
    type Target = [u8];
    fn deref(&self) -> &[u8] {
        match self {
            FileBytes::Mapped(map) => map,
            FileBytes::Read(bytes) => bytes,
        }
    }
}

/// All of `path` for reading, without holding a big file in memory: a
/// file of [`MAP_FROM_BYTES`] or more is mapped, so the system pages it
/// in as it is read and can drop the pages again (a 25 GB scene file
/// read whole sat in memory beside the 30 GB scene decoded from it).
/// Refuses a file over `limit` bytes like [`read_whole`], which also
/// reads the file when it can't be mapped.
pub fn view_whole(path: &Path, limit: u64) -> Result<FileBytes, String> {
    let size = fs::metadata(path).map_or(0, |m| m.len());
    if (MAP_FROM_BYTES..=limit).contains(&size)
        && let Ok(file) = File::open(path)
    {
        // SAFETY: the mapping is read-only and private to this call's
        // caller, who only reads it as bytes (no reference into it
        // outlives it, and no type but `u8` is read from it). What the
        // mapping can't rule out is another program cutting the file
        // short while it is read, which ends this program on the read;
        // the files read this way are scenes and recovery journals
        // Operandi writes by renaming a finished temporary over the old
        // file (`write_atomic_with`), never in place, so a file being
        // read keeps its contents.
        if let Ok(map) = unsafe { memmap2::Mmap::map(&file) } {
            // A scene is decoded front to back. Saying so lets the system
            // read ahead in bigger steps and let go of the pages behind
            // sooner: without it a 25 GB scene file opened in 52 s instead
            // of the 33 s a plain read took (2026-12-06). Only a hint, so
            // a refusal changes nothing.
            #[cfg(unix)]
            let _ = map.advise(memmap2::Advice::Sequential);
            return Ok(FileBytes::Mapped(map));
        }
    }
    read_whole(path, limit).map(FileBytes::Read)
}

/// How much [`read_whole_with`] reads between progress reports: a few
/// tenths of a second on an ordinary disk, so a progress bar moves
/// smoothly and Cancel answers quickly.
const READ_STEP_BYTES: u64 = 64 << 20;

/// [`read_whole`], calling `going(read, size)` after each
/// `READ_STEP_BYTES`; it returns false to stop (the read then fails with
/// "canceled").
pub fn read_whole_with(
    path: &Path,
    limit: u64,
    going: &mut dyn FnMut(u64, u64) -> bool,
) -> Result<Vec<u8>, String> {
    use std::io::Read;
    let file = File::open(path).map_err(|e| format!("Cannot read {}: {e}", path.display()))?;
    let size = file
        .metadata()
        .map_err(|e| format!("Cannot read {}: {e}", path.display()))?
        .len();
    if size > limit {
        return Err(format!(
            "{} is {}, more than the {} Operandi reads in one file",
            path.display(),
            size_text(size),
            size_text(limit)
        ));
    }
    let mut data = Vec::new();
    data.try_reserve_exact(size as usize).map_err(|_| {
        format!(
            "Reading {} needs about {} of memory, which isn't free",
            path.display(),
            size_text(size)
        )
    })?;
    // `take` keeps a file that grows while it's read within the limit.
    let mut file = file.take(limit.saturating_add(1));
    loop {
        let got = (&mut file)
            .take(READ_STEP_BYTES)
            .read_to_end(&mut data)
            .map_err(|e| format!("Cannot read {}: {e}", path.display()))?;
        if got == 0 {
            break;
        }
        if !going(data.len() as u64, size) {
            return Err("canceled".into());
        }
    }
    if data.len() as u64 > limit {
        return Err(format!(
            "{} grew past {} while it was read",
            path.display(),
            size_text(limit)
        ));
    }
    Ok(data)
}

/// "12.3 GB" style sizes for messages.
pub fn size_text(bytes: u64) -> String {
    const GIB: f64 = (1u64 << 30) as f64;
    const MIB: f64 = (1u64 << 20) as f64;
    let b = bytes as f64;
    if b >= GIB {
        format!("{:.1} GB", b / GIB)
    } else if b >= MIB {
        format!("{:.1} MB", b / MIB)
    } else {
        format!("{bytes} bytes")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("operandi-files-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn leftovers(dir: &Path) -> Vec<String> {
        fs::read_dir(dir)
            .unwrap()
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|n| n.ends_with(".operandi-tmp"))
            .collect()
    }

    #[test]
    fn an_unsynced_write_replaces_the_file_and_leaves_no_temporary() {
        let dir = folder("unsynced");
        let path = dir.join("a.opmesh");
        fs::write(&path, b"old").unwrap();
        write_atomic_unsynced_with(&path, |temp| {
            fs::write(temp, b"new").map_err(|e| e.to_string())
        })
        .unwrap();
        sync_folder(&path);
        assert_eq!(fs::read(&path).unwrap(), b"new");
        let failed = write_atomic_unsynced_with(&path, |_| Err("no".into()));
        assert_eq!(failed, Err("no".to_string()));
        assert_eq!(fs::read(&path).unwrap(), b"new");
        assert!(leftovers(&dir).is_empty());
    }

    #[test]
    fn replaces_the_file_and_leaves_no_temporary() {
        let dir = folder("replace");
        let path = dir.join("a.png");
        fs::write(&path, b"old").unwrap();
        write_atomic(&path, b"new").unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"new");
        assert!(leftovers(&dir).is_empty());
    }

    #[test]
    fn a_failed_write_keeps_the_old_file_and_removes_only_its_own_temporary() {
        let dir = folder("fail");
        let path = dir.join("a.png");
        fs::write(&path, b"old").unwrap();
        // Someone else's temporary with the old fixed name stays alone.
        let theirs = dir.join(".a.png.operandi-tmp");
        fs::write(&theirs, b"theirs").unwrap();
        let e = write_atomic_with(&path, |_| Err("encoder failed".into())).unwrap_err();
        assert_eq!(e, "encoder failed");
        assert_eq!(fs::read(&path).unwrap(), b"old");
        assert_eq!(fs::read(&theirs).unwrap(), b"theirs");
        assert_eq!(leftovers(&dir), vec![".a.png.operandi-tmp".to_string()]);
    }

    #[test]
    fn read_whole_checks_its_limit_at_the_edges() {
        let dir = folder("read");
        let path = dir.join("scene.opscene");
        fs::write(&path, vec![b' '; 100]).unwrap();
        assert_eq!(read_whole(&path, 101).unwrap().len(), 100);
        assert_eq!(read_whole(&path, 100).unwrap().len(), 100);
        let e = read_whole(&path, 99).unwrap_err();
        assert!(e.contains("more than the 99 bytes"), "{e}");
    }

    #[test]
    fn two_writers_never_share_a_temporary() {
        let path = Path::new("/x/a.exr");
        let a = temporary_beside(path).unwrap();
        let b = temporary_beside(path).unwrap();
        assert_ne!(a, b);
        assert!(a.to_string_lossy().ends_with(".operandi-tmp"));
    }

    /// A big file is mapped, a small one read; both give the file's bytes,
    /// and a file over the limit is refused.
    #[test]
    fn view_whole_maps_big_files_and_reads_small_ones() {
        let dir = folder("view");
        let small = dir.join("small.bin");
        fs::write(&small, b"small").unwrap();
        let view = view_whole(&small, 1 << 20).unwrap();
        assert!(matches!(view, FileBytes::Read(_)));
        assert_eq!(&*view, b"small");
        let big = dir.join("big.bin");
        let mut data = vec![7u8; MAP_FROM_BYTES as usize];
        data[0] = 1;
        *data.last_mut().unwrap() = 9;
        fs::write(&big, &data).unwrap();
        let view = view_whole(&big, u64::MAX).unwrap();
        assert!(matches!(view, FileBytes::Mapped(_)));
        assert!(*view == *data);
        drop(view);
        assert!(view_whole(&big, 1 << 20).is_err());
        fs::remove_file(&big).unwrap();
    }
}

#[cfg(test)]
mod busy_tests {
    use super::*;
    use std::io::{Error, ErrorKind};

    #[test]
    fn a_busy_file_is_tried_again_until_it_is_free() {
        let mut tries = 0;
        let got = retry_while_busy(|| {
            tries += 1;
            if tries < 3 {
                Err(Error::from(ErrorKind::PermissionDenied))
            } else {
                Ok(tries)
            }
        });
        assert_eq!(got.unwrap(), 3);
    }

    #[test]
    fn other_errors_and_a_file_that_stays_busy_give_up() {
        let mut tries = 0;
        let got: std::io::Result<()> = retry_while_busy(|| {
            tries += 1;
            Err(Error::from(ErrorKind::NotFound))
        });
        assert_eq!(got.unwrap_err().kind(), ErrorKind::NotFound);
        assert_eq!(tries, 1);
        let mut tries = 0;
        let got: std::io::Result<()> = retry_while_busy(|| {
            tries += 1;
            Err(Error::from(ErrorKind::PermissionDenied))
        });
        assert_eq!(got.unwrap_err().kind(), ErrorKind::PermissionDenied);
        assert_eq!(tries, BUSY_WAITS_MS.len() + 1);
    }
}
