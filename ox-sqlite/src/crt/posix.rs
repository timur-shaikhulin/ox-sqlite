#![forbid(unsafe_code)]

//! POSIX and the rest of the C library over `Core` (re-exported in `c`):
//! files and directories, time, the environment, processes, threads (one
//! thread: mutexes always succeed, pthread_create declines so callers run
//! the task themselves), dynamic loading (not supported), math, sscanf.
//! The operating system through `std`, `nix` and `jiff`, with no `unsafe`
//! (backlog F-OS): an instance's open files are `std::fs::File`s in a table
//! by their OS descriptor number. What only the programs call is in `host`.

use super::{Core, Kind, Memory, Ptr, M};
use nix::libc;
use std::fs::File;
use std::io::{Read, Seek, Write};
use std::os::unix::ffi::OsStrExt;

#[derive(Default)]
pub struct State {
    atexit: Vec<Ptr>,
    tm: Ptr,
    tm_zone: Ptr,
    tm_zone_bytes: Vec<u8>,
    // (getpwuid's, in `host`)
    #[allow(dead_code)]
    pub(super) pw: Ptr,
    #[allow(dead_code)]
    pub(super) pw_strs: [Ptr; 4],
    dlerr: Ptr,
    dlerr_alloc: Ptr,
    dirs: Vec<Option<(std::fs::ReadDir, Ptr)>>,
    maps: Vec<MapEntry>,
    /// Per-instance environment overrides (avoids process-global `setenv`/`unsetenv` UB).
    pub(super) env: std::collections::HashMap<Vec<u8>, Option<Vec<u8>>>,
    pub(super) env_ptrs: std::collections::HashMap<Vec<u8>, (Vec<u8>, Ptr)>,
    /// File locks: an instance (a `Core`) locks as a process of its own
    /// would (D31: instances coordinate through file locks, in one process
    /// too). POSIX record locks belong to the process, so two instances in
    /// one would never exclude each other; open file description locks
    /// (F_OFD_*) belong to an open file description. Each file (device,
    /// inode) the instance has open gets one description of its own, the
    /// lock descriptor, through which all its locks on the file go: shared
    /// by the instance's descriptors of the file (as a process's locks are),
    /// excluding other instances' and other processes'. Closed with the
    /// instance's last descriptor of the file (its locks with it).
    locks: std::collections::HashMap<(u64, u64), (Option<File>, u32)>,
    /// open descriptors: their file
    fd_files: std::collections::HashMap<i32, (u64, u64)>,
    /// The instance's open files by their OS descriptor number (unique in
    /// the process, as C's); a number it did not open is EBADF here.
    files: std::collections::HashMap<i32, File>,
}

/// An emulated private memory map (`MAP_PRIVATE`): a block with a file
/// region's bytes. Writes the program makes through the file (pwrite,
/// write) are copied into it; its own changes stay its own, as POSIX has
/// them. A `MAP_SHARED` map is refused: no memory is shared with another
/// process (backlog D50).
struct MapEntry {
    at: Ptr,
    len: usize,
    id: (u64, u64),
    off: i64,
}

/// After bytes were written to fd at off: the private maps of that file see them.
fn sync_maps(mem: &mut [u8], m: &mut Core, fd: i32, off: i64, b: &[u8]) {
    let m = &mut M { mem, core: m };
    if m.posix.maps.is_empty() || b.is_empty() {
        return;
    }
    let Some(id) = file_id(m.core, fd) else { return };
    let hits: Vec<(Ptr, usize, i64)> =
        m.posix.maps.iter().filter(|e| e.id == id).map(|e| (e.at, e.len, e.off)).collect();
    for (at, len, moff) in hits {
        let lo = off.max(moff);
        let hi = (off + b.len() as i64).min(moff + len as i64);
        if lo < hi {
            let src = &b[(lo - off) as usize..(hi - off) as usize];
            m.bytes_mut(at.add(lo - moff), src.len()).copy_from_slice(src);
        }
    }
}

fn path(mem: &mut [u8], m: &mut Core, p: Ptr) -> Vec<u8> {
    let m = &mut M { mem, core: m };
    m.cstr(p).to_vec()
}

fn os_path(b: &[u8]) -> &std::path::Path {
    std::path::Path::new(std::ffi::OsStr::from_bytes(b))
}

/// An I/O error's errno.
fn errno_of(e: &std::io::Error) -> i32 {
    e.raw_os_error().unwrap_or(libc::EIO)
}

/// C's 0 / -1 with errno.
fn ret_io(mem: &mut [u8], m: &mut Core, r: std::io::Result<()>) -> i32 {
    let m = &mut M { mem, core: m };
    match r {
        Ok(()) => 0,
        Err(e) => fail(m.mem, m.core, errno_of(&e)),
    }
}

fn fail(mem: &mut [u8], m: &mut Core, e: i32) -> i32 {
    let m = &mut M { mem, core: m };
    m.set_errno(e);
    -1
}

/// One of the standard streams as a file of its own (a duplicate of its
/// descriptor, for what std's streams do not offer: its metadata).
fn std_stream(fd: i32) -> Option<File> {
    use std::os::fd::AsFd;
    let d = match fd {
        0 => std::io::stdin().as_fd().try_clone_to_owned(),
        1 => std::io::stdout().as_fd().try_clone_to_owned(),
        2 => std::io::stderr().as_fd().try_clone_to_owned(),
        _ => return None,
    };
    d.ok().map(File::from)
}

/// `op` on the instance's file fd (a standard stream's duplicate for 0, 1
/// and 2 when the instance has no file by that number); Err(errno).
fn with_file<R>(m: &Core, fd: i32, op: impl FnOnce(&File) -> std::io::Result<R>) -> Result<R, i32> {
    let r = match m.posix.files.get(&fd) {
        Some(f) => op(f),
        None => match std_stream(fd) {
            Some(f) => op(&f),
            None => return Err(libc::EBADF),
        },
    };
    r.map_err(|e| errno_of(&e))
}

/// The (device, inode) of an open file.
fn file_id(m: &Core, fd: i32) -> Option<(u64, u64)> {
    use std::os::unix::fs::MetadataExt;
    with_file(m, fd, |f| f.metadata()).ok().map(|md| (md.dev(), md.ino()))
}

// ---- file descriptors

/// open: read and write from the access mode, every other flag as given
/// (O_CREAT, O_EXCL, O_TRUNC, O_NOFOLLOW, ...), the mode for O_CREAT; std
/// adds O_CLOEXEC.
pub fn open64(mem: &mut [u8], m: &mut Core, p: Ptr, flags: i32, va: Ptr) -> i32 {
    let m = &mut M { mem, core: m };
    use std::os::fd::AsRawFd;
    use std::os::unix::fs::OpenOptionsExt;
    let mode = if flags & libc::O_CREAT != 0 { m.ld::<u32>(va) } else { 0 };
    let b = path(m.mem, m.core, p);
    let mut o = std::fs::OpenOptions::new();
    match flags & libc::O_ACCMODE {
        libc::O_RDONLY => o.read(true),
        libc::O_WRONLY => o.write(true),
        _ => o.read(true).write(true),
    };
    o.custom_flags(flags & !libc::O_ACCMODE).mode(mode);
    match o.open(os_path(&b)) {
        Ok(f) => {
            let fd = f.as_raw_fd();
            m.posix.files.insert(fd, f);
            opened(m.mem, m.core, fd);
            fd
        }
        Err(e) => fail(m.mem, m.core, errno_of(&e)),
    }
}
pub fn open(mem: &mut [u8], m: &mut Core, p: Ptr, flags: i32, va: Ptr) -> i32 {
    let m = &mut M { mem, core: m };
    open64(m.mem, m.core, p, flags, va)
}
pub fn close(mem: &mut [u8], m: &mut Core, fd: i32) -> i32 {
    let m = &mut M { mem, core: m };
    closed(m.mem, m.core, fd);
    match m.posix.files.remove(&fd) {
        Some(f) => {
            drop(f);
            0
        }
        // (the standard streams stay open: std owns them)
        None if (0..=2).contains(&fd) => 0,
        None => fail(m.mem, m.core, libc::EBADF),
    }
}
/// fd was opened: its file's lock descriptor (State::locks), a description
/// of its own: the file opened again read-write through /proc/self/fd, else
/// a duplicate of fd (its locks then share fd's description). (Not a
/// read-only reopen: /proc checks the file's mode again, so a read-write fd
/// of a file whose mode is read-only, as SQLite makes a read-only
/// database's -shm, would lose its write locks.)
fn opened(mem: &mut [u8], m: &mut Core, fd: i32) {
    let m = &mut M { mem, core: m };
    let Some(id) = file_id(m.core, fd) else { return };
    if let Some(e) = m.posix.locks.get_mut(&id) {
        e.1 += 1;
    } else {
        let again = format!("/proc/self/fd/{fd}");
        let l = File::options()
            .read(true)
            .write(true)
            .open(&again)
            .or_else(|_| m.posix.files[&fd].try_clone())
            .ok();
        m.posix.locks.insert(id, (l, 1));
    }
    m.posix.fd_files.insert(fd, id);
}
/// fd is closed: the last of its file closes the lock descriptor.
fn closed(mem: &mut [u8], m: &mut Core, fd: i32) {
    let m = &mut M { mem, core: m };
    let st = &mut m.posix;
    let Some(id) = st.fd_files.remove(&fd) else { return };
    if let Some(e) = st.locks.get_mut(&id) {
        e.1 -= 1;
        if e.1 == 0 {
            st.locks.remove(&id);
        }
    }
}
/// A count or -1 with errno.
fn ret_n(mem: &mut [u8], m: &mut Core, r: Result<usize, i32>) -> i64 {
    let m = &mut M { mem, core: m };
    match r {
        Ok(n) => n as i64,
        Err(e) => fail(m.mem, m.core, e) as i64,
    }
}
pub fn read(mem: &mut [u8], m: &mut Core, fd: i32, buf: Ptr, n: u64) -> i64 {
    let m = &mut M { mem, core: m };
    let mut v = vec![0u8; n as usize];
    let r = if fd == 0 && !m.posix.files.contains_key(&0) {
        std::io::stdin().lock().read(&mut v).map_err(|e| errno_of(&e))
    } else {
        with_file(m.core, fd, |mut f| f.read(&mut v))
    };
    if let Ok(k) = r {
        m.bytes_mut(buf, k).copy_from_slice(&v[..k]);
    }
    ret_n(m.mem, m.core, r)
}
pub fn write(mem: &mut [u8], m: &mut Core, fd: i32, buf: Ptr, n: u64) -> i64 {
    let m = &mut M { mem, core: m };
    let v = if n == 0 { Vec::new() } else { m.bytes(buf, n as usize).to_vec() };
    let standard = (fd == 1 || fd == 2) && !m.posix.files.contains_key(&fd);
    if standard {
        // the C library's own buffered output to the same stream comes first
        super::c::flush_all(m.mem, m.core);
        let r = if fd == 1 {
            let mut o = std::io::stdout().lock();
            o.write_all(&v).and_then(|_| o.flush())
        } else {
            let mut o = std::io::stderr().lock();
            o.write_all(&v).and_then(|_| o.flush())
        };
        return ret_n(m.mem, m.core, r.map(|_| v.len()).map_err(|e| errno_of(&e)));
    }
    let at = if m.posix.maps.is_empty() { None } else { with_file(m.core, fd, |mut f| f.stream_position()).ok() };
    let r = with_file(m.core, fd, |mut f| f.write(&v));
    if let (Ok(k), Some(at)) = (r, at) {
        sync_maps(m.mem, m.core, fd, at as i64, &v[..k]);
    }
    ret_n(m.mem, m.core, r)
}
pub fn pread64(mem: &mut [u8], m: &mut Core, fd: i32, buf: Ptr, n: u64, off: i64) -> i64 {
    let m = &mut M { mem, core: m };
    use std::os::unix::fs::FileExt;
    let mut v = vec![0u8; n as usize];
    let r = if off < 0 { Err(libc::EINVAL) } else { with_file(m.core, fd, |f| f.read_at(&mut v, off as u64)) };
    if let Ok(k) = r {
        m.bytes_mut(buf, k).copy_from_slice(&v[..k]);
    }
    ret_n(m.mem, m.core, r)
}
pub fn pwrite64(mem: &mut [u8], m: &mut Core, fd: i32, buf: Ptr, n: u64, off: i64) -> i64 {
    let m = &mut M { mem, core: m };
    use std::os::unix::fs::FileExt;
    let v = if n == 0 { Vec::new() } else { m.bytes(buf, n as usize).to_vec() };
    let r = if off < 0 { Err(libc::EINVAL) } else { with_file(m.core, fd, |f| f.write_at(&v, off as u64)) };
    if let Ok(k) = r {
        sync_maps(m.mem, m.core, fd, off, &v[..k]);
    }
    ret_n(m.mem, m.core, r)
}
/// glibc's struct stat on x86-64 (144 bytes): dev, ino, nlink, mode, uid,
/// gid, rdev, size, blksize, blocks, then atime, mtime, ctime with their
/// nanoseconds.
pub const STAT_SIZE: usize = 144;
fn stat_bytes(md: &std::fs::Metadata) -> [u8; STAT_SIZE] {
    use std::os::unix::fs::MetadataExt;
    let mut b = [0u8; STAT_SIZE];
    let mut put = |at: usize, v: &[u8]| b[at..at + v.len()].copy_from_slice(v);
    put(0, &md.dev().to_le_bytes());
    put(8, &md.ino().to_le_bytes());
    put(16, &md.nlink().to_le_bytes());
    put(24, &md.mode().to_le_bytes());
    put(28, &md.uid().to_le_bytes());
    put(32, &md.gid().to_le_bytes());
    put(40, &md.rdev().to_le_bytes());
    put(48, &md.size().to_le_bytes());
    put(56, &md.blksize().to_le_bytes());
    put(64, &md.blocks().to_le_bytes());
    put(72, &md.atime().to_le_bytes());
    put(80, &md.atime_nsec().to_le_bytes());
    put(88, &md.mtime().to_le_bytes());
    put(96, &md.mtime_nsec().to_le_bytes());
    put(104, &md.ctime().to_le_bytes());
    put(112, &md.ctime_nsec().to_le_bytes());
    b
}
fn put_stat(mem: &mut [u8], m: &mut Core, st: Ptr, r: Result<std::fs::Metadata, i32>) -> i32 {
    let m = &mut M { mem, core: m };
    match r {
        Ok(md) => {
            m.bytes_mut(st, STAT_SIZE).copy_from_slice(&stat_bytes(&md));
            0
        }
        Err(e) => fail(m.mem, m.core, e),
    }
}
pub fn fstat64(mem: &mut [u8], m: &mut Core, fd: i32, st: Ptr) -> i32 {
    let m = &mut M { mem, core: m };
    let r = with_file(m.core, fd, |f| f.metadata());
    put_stat(m.mem, m.core, st, r)
}
pub fn stat64(mem: &mut [u8], m: &mut Core, p: Ptr, st: Ptr) -> i32 {
    let m = &mut M { mem, core: m };
    let b = path(m.mem, m.core, p);
    let r = std::fs::metadata(os_path(&b)).map_err(|e| errno_of(&e));
    put_stat(m.mem, m.core, st, r)
}
pub fn lstat64(mem: &mut [u8], m: &mut Core, p: Ptr, st: Ptr) -> i32 {
    let m = &mut M { mem, core: m };
    let b = path(m.mem, m.core, p);
    let r = std::fs::symlink_metadata(os_path(&b)).map_err(|e| errno_of(&e));
    put_stat(m.mem, m.core, st, r)
}
pub fn fstat(mem: &mut [u8], m: &mut Core, fd: i32, st: Ptr) -> i32 {
    let m = &mut M { mem, core: m };
    fstat64(m.mem, m.core, fd, st)
}
pub fn stat(mem: &mut [u8], m: &mut Core, p: Ptr, st: Ptr) -> i32 {
    let m = &mut M { mem, core: m };
    stat64(m.mem, m.core, p, st)
}
pub fn lstat(mem: &mut [u8], m: &mut Core, p: Ptr, st: Ptr) -> i32 {
    let m = &mut M { mem, core: m };
    lstat64(m.mem, m.core, p, st)
}
/// 0 or -1 with errno.
fn ret0(mem: &mut [u8], m: &mut Core, r: Result<(), i32>) -> i32 {
    let m = &mut M { mem, core: m };
    match r {
        Ok(()) => 0,
        Err(e) => fail(m.mem, m.core, e),
    }
}
pub fn ftruncate64(mem: &mut [u8], m: &mut Core, fd: i32, n: i64) -> i32 {
    let m = &mut M { mem, core: m };
    let r = if n < 0 { Err(libc::EINVAL) } else { with_file(m.core, fd, |f| f.set_len(n as u64)) };
    ret0(m.mem, m.core, r)
}
pub fn ftruncate(mem: &mut [u8], m: &mut Core, fd: i32, n: i64) -> i32 {
    let m = &mut M { mem, core: m };
    ftruncate64(m.mem, m.core, fd, n)
}
pub fn fsync(mem: &mut [u8], m: &mut Core, fd: i32) -> i32 {
    let m = &mut M { mem, core: m };
    let r = with_file(m.core, fd, |f| f.sync_all());
    ret0(m.mem, m.core, r)
}
pub fn fdatasync(mem: &mut [u8], m: &mut Core, fd: i32) -> i32 {
    let m = &mut M { mem, core: m };
    let r = with_file(m.core, fd, |f| f.sync_data());
    ret0(m.mem, m.core, r)
}
pub fn fchmod(mem: &mut [u8], m: &mut Core, fd: i32, mode: u32) -> i32 {
    let m = &mut M { mem, core: m };
    use std::os::unix::fs::PermissionsExt;
    let r = with_file(m.core, fd, |f| f.set_permissions(std::fs::Permissions::from_mode(mode)));
    ret0(m.mem, m.core, r)
}
pub fn fchown(mem: &mut [u8], m: &mut Core, fd: i32, u: u32, g: u32) -> i32 {
    let m = &mut M { mem, core: m };
    let id = |x: u32| if x == u32::MAX { None } else { Some(x) };
    let r = with_file(m.core, fd, |f| std::os::unix::fs::fchown(f, id(u), id(g)));
    ret0(m.mem, m.core, r)
}
/// glibc's struct flock on x86-64 (32 bytes): l_type (i16), l_whence
/// (i16), l_start (i64 at 8), l_len (i64 at 16), l_pid (i32 at 24).
pub const FLOCK_SIZE: usize = 32;
/// fcntl: the locks as open file description locks (Linux's F_OFD_*:
/// owned by the description, not the process) through the file's lock
/// descriptor; the descriptor's flags.
pub fn fcntl64(mem: &mut [u8], m: &mut Core, fd: i32, cmd: i32, va: Ptr) -> i32 {
    let m = &mut M { mem, core: m };
    use nix::fcntl::{fcntl as nix_fcntl, FcntlArg, FdFlag};
    let r = match cmd {
        libc::F_GETLK | libc::F_SETLK | libc::F_SETLKW => {
            let p: Ptr = m.ld(va);
            let mut fl = libc::flock {
                l_type: m.ld(p),
                l_whence: m.ld(p.add(2)),
                l_start: m.ld(p.add(8)),
                l_len: m.ld(p.add(16)),
                l_pid: 0,
            };
            let lock = m.posix.fd_files.get(&fd).and_then(|id| m.posix.locks.get(id)).and_then(|e| e.0.as_ref());
            let f = match lock.or(m.posix.files.get(&fd)) {
                Some(f) => f,
                None => return fail(m.mem, m.core, libc::EBADF),
            };
            let r = match cmd {
                libc::F_GETLK => nix_fcntl(f, FcntlArg::F_OFD_GETLK(&mut fl)),
                libc::F_SETLK => nix_fcntl(f, FcntlArg::F_OFD_SETLK(&fl)),
                _ => nix_fcntl(f, FcntlArg::F_OFD_SETLKW(&fl)),
            };
            if cmd == libc::F_GETLK && r.is_ok() {
                m.st(p, fl.l_type);
                m.st(p.add(2), fl.l_whence);
                m.st(p.add(8), fl.l_start);
                m.st(p.add(16), fl.l_len);
                m.st(p.add(24), fl.l_pid);
            }
            r
        }
        libc::F_GETFL => with_fd(m.core, fd, |f| nix_fcntl(f, FcntlArg::F_GETFL)),
        libc::F_GETFD => with_fd(m.core, fd, |f| nix_fcntl(f, FcntlArg::F_GETFD)),
        libc::F_SETFD => {
            let a: i64 = m.ld(va);
            with_fd(m.core, fd, |f| nix_fcntl(f, FcntlArg::F_SETFD(FdFlag::from_bits_truncate(a as i32))))
        }
        _ => Err(nix::errno::Errno::EINVAL),
    };
    match r {
        Ok(v) => v,
        Err(e) => fail(m.mem, m.core, e as i32),
    }
}
/// `op` on the instance's file fd, with nix's errors.
fn with_fd(m: &Core, fd: i32, op: impl FnOnce(&File) -> nix::Result<i32>) -> nix::Result<i32> {
    match m.posix.files.get(&fd) {
        Some(f) => op(f),
        None => match std_stream(fd) {
            Some(f) => op(&f),
            None => Err(nix::errno::Errno::EBADF),
        },
    }
}
pub fn fcntl(mem: &mut [u8], m: &mut Core, fd: i32, cmd: i32, va: Ptr) -> i32 {
    let m = &mut M { mem, core: m };
    fcntl64(m.mem, m.core, fd, cmd, va)
}
pub fn unlink(mem: &mut [u8], m: &mut Core, p: Ptr) -> i32 {
    let m = &mut M { mem, core: m };
    let b = path(m.mem, m.core, p);
    let r = std::fs::remove_file(os_path(&b));
    ret_io(m.mem, m.core, r)
}
pub fn access(mem: &mut [u8], m: &mut Core, p: Ptr, mode: i32) -> i32 {
    let m = &mut M { mem, core: m };
    let b = path(m.mem, m.core, p);
    match nix::unistd::access(os_path(&b), nix::unistd::AccessFlags::from_bits_truncate(mode)) {
        Ok(()) => 0,
        Err(e) => fail(m.mem, m.core, e as i32),
    }
}
pub fn mkdir(mem: &mut [u8], m: &mut Core, p: Ptr, mode: u32) -> i32 {
    let m = &mut M { mem, core: m };
    use std::os::unix::fs::DirBuilderExt;
    let b = path(m.mem, m.core, p);
    let r = std::fs::DirBuilder::new().mode(mode).create(os_path(&b));
    ret_io(m.mem, m.core, r)
}
pub fn rmdir(mem: &mut [u8], m: &mut Core, p: Ptr) -> i32 {
    let m = &mut M { mem, core: m };
    let b = path(m.mem, m.core, p);
    let r = std::fs::remove_dir(os_path(&b));
    ret_io(m.mem, m.core, r)
}
/// utimes: the times given (two struct timeval: seconds, microseconds), or now.
pub fn utimes(mem: &mut [u8], m: &mut Core, p: Ptr, t: Ptr) -> i32 {
    let m = &mut M { mem, core: m };
    use nix::sys::time::TimeVal;
    let b = path(m.mem, m.core, p);
    let (a, w) = if t.is_null() {
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
        let tv = TimeVal::new(now.as_secs() as _, now.subsec_micros() as _);
        (tv, tv)
    } else {
        (TimeVal::new(m.ld(t), m.ld(t.add(8))), TimeVal::new(m.ld(t.add(16)), m.ld(t.add(24))))
    };
    match nix::sys::stat::utimes(os_path(&b), &a, &w) {
        Ok(()) => 0,
        Err(e) => fail(m.mem, m.core, e as i32),
    }
}
pub fn readlink(mem: &mut [u8], m: &mut Core, p: Ptr, buf: Ptr, n: u64) -> i64 {
    let m = &mut M { mem, core: m };
    use std::os::unix::ffi::OsStringExt;
    let b = path(m.mem, m.core, p);
    match std::fs::read_link(os_path(&b)) {
        Ok(v) => {
            let v = v.into_os_string().into_vec();
            let k = v.len().min(n as usize);
            m.bytes_mut(buf, k).copy_from_slice(&v[..k]);
            k as i64
        }
        Err(e) => fail(m.mem, m.core, errno_of(&e)) as i64,
    }
}
pub fn getcwd(mem: &mut [u8], m: &mut Core, buf: Ptr, n: u64) -> Ptr {
    let m = &mut M { mem, core: m };
    match std::env::current_dir() {
        Ok(d) => {
            let mut v = d.into_os_string().into_encoded_bytes();
            if v.len() as u64 >= n {
                m.set_errno(libc::ERANGE);
                return Ptr::NULL;
            }
            v.push(0);
            m.bytes_mut(buf, v.len()).copy_from_slice(&v);
            buf
        }
        Err(e) => {
            m.set_errno(errno_of(&e));
            Ptr::NULL
        }
    }
}

// ---- directories: DIR* is a small block; readdir's struct dirent64 lives
// in a block per stream (d_ino, d_off, d_reclen, d_type, d_name[256])

pub fn opendir(mem: &mut [u8], m: &mut Core, p: Ptr) -> Ptr {
    let m = &mut M { mem, core: m };
    use std::os::unix::ffi::OsStrExt;
    let b = path(m.mem, m.core, p);
    match std::fs::read_dir(std::ffi::OsStr::from_bytes(&b)) {
        Ok(rd) => {
            let d = m.block(4, Kind::File);
            let ent = m.block(280, Kind::Global);
            let i = match m.posix.dirs.iter().position(|x| x.is_none()) {
                Some(idx) => {
                    m.posix.dirs[idx] = Some((rd, ent));
                    idx as u32
                }
                None => {
                    let idx = m.posix.dirs.len() as u32;
                    m.posix.dirs.push(Some((rd, ent)));
                    idx
                }
            };
            m.st(d, i);
            d
        }
        Err(e) => {
            m.set_errno(e.raw_os_error().unwrap_or(libc::ENOENT));
            Ptr::NULL
        }
    }
}
pub fn readdir64(mem: &mut [u8], m: &mut Core, d: Ptr) -> Ptr {
    let m = &mut M { mem, core: m };
    use std::os::unix::ffi::OsStrExt;
    use std::os::unix::fs::DirEntryExt;
    let i = m.ld::<u32>(d) as usize;
    let (next, ent) = match &mut m.posix.dirs[i] {
        Some((rd, ent)) => (rd.next(), *ent),
        None => panic!("readdir of a closed DIR*"),
    };
    match next {
        Some(Ok(e)) => {
            let name = e.file_name().as_bytes().to_vec();
            let mut b = vec![0u8; 280];
            b[..8].copy_from_slice(&e.ino().to_le_bytes());
            b[16..18].copy_from_slice(&280u16.to_le_bytes());
            b[18] = match e.file_type() {
                Ok(t) if t.is_dir() => 4,
                Ok(t) if t.is_symlink() => 10,
                Ok(t) if t.is_file() => 8,
                _ => 0,
            };
            let n = name.len().min(255);
            b[19..19 + n].copy_from_slice(&name[..n]);
            m.bytes_mut(ent, 280).copy_from_slice(&b);
            ent
        }
        _ => Ptr::NULL,
    }
}
pub fn readdir(mem: &mut [u8], m: &mut Core, d: Ptr) -> Ptr {
    let m = &mut M { mem, core: m };
    readdir64(m.mem, m.core, d)
}
pub fn closedir(mem: &mut [u8], m: &mut Core, d: Ptr) -> i32 {
    let m = &mut M { mem, core: m };
    let i = m.ld::<u32>(d) as usize;
    let Some((_, ent)) = m.posix.dirs.get_mut(i).and_then(Option::take) else {
        panic!("closedir of a closed DIR*");
    };
    m.release(ent);
    m.release(d);
    0
}

// ---- processes and the environment

pub fn getpid(_mem: &mut [u8], _m: &mut Core) -> i32 {
    std::process::id() as i32
}
pub fn geteuid(_mem: &mut [u8], _m: &mut Core) -> u32 {
    nix::unistd::geteuid().as_raw()
}
/// sysconf: the page size and the processors; else -1 (EINVAL).
pub fn sysconf(mem: &mut [u8], m: &mut Core, n: i32) -> i64 {
    let m = &mut M { mem, core: m };
    use nix::unistd::{sysconf as nix_sysconf, SysconfVar};
    match n {
        libc::_SC_PAGESIZE => nix_sysconf(SysconfVar::PAGE_SIZE).ok().flatten().unwrap_or(4096) as i64,
        libc::_SC_NPROCESSORS_ONLN | libc::_SC_NPROCESSORS_CONF => {
            std::thread::available_parallelism().map_or(1, |k| k.get()) as i64
        }
        _ => fail(m.mem, m.core, libc::EINVAL) as i64,
    }
}
pub fn gettimeofday(mem: &mut [u8], m: &mut Core, tv: Ptr, _tz: Ptr) -> i32 {
    let m = &mut M { mem, core: m };
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
    if !tv.is_null() {
        m.st(tv, now.as_secs() as i64);
        m.st(tv.add(8), now.subsec_micros() as i64);
    }
    0
}
pub fn nanosleep(mem: &mut [u8], m: &mut Core, req: Ptr, _rem: Ptr) -> i32 {
    let m = &mut M { mem, core: m };
    let (s, ns): (i64, i64) = (m.ld(req), m.ld(req.add(8)));
    if s < 0 || !(0..1_000_000_000).contains(&ns) {
        return fail(m.mem, m.core, libc::EINVAL);
    }
    std::thread::sleep(std::time::Duration::new(s as u64, ns as u32));
    0
}
pub fn usleep(_mem: &mut [u8], _m: &mut Core, us: u32) -> i32 {
    std::thread::sleep(std::time::Duration::from_micros(us as u64));
    0
}
pub fn sleep(_mem: &mut [u8], _m: &mut Core, s: u32) -> u32 {
    std::thread::sleep(std::time::Duration::from_secs(s as u64));
    0
}

/// localtime: a struct tm (56 bytes) the C library keeps.
pub fn localtime(mem: &mut [u8], m: &mut Core, t: Ptr) -> Ptr {
    let m = &mut M { mem, core: m };
    let secs: i64 = m.ld(t);
    let Some((f, gmtoff, zone)) = local_fields(m.core, secs) else {
        m.set_errno(libc::EOVERFLOW);
        return Ptr::NULL;
    };
    if m.posix.tm.is_null() {
        m.posix.tm = m.block(56, Kind::Global);
    }
    if m.posix.tm_zone.is_null() || m.posix.tm_zone_bytes != zone {
        if !m.posix.tm_zone.is_null() {
            let old = m.posix.tm_zone;
            m.free(old);
        }
        m.posix.tm_zone = m.new_cstr(&zone);
        m.posix.tm_zone_bytes = zone;
    }
    let tm = m.posix.tm;
    for (i, v) in f.iter().enumerate() {
        m.st(tm.add(4 * i as i64), *v);
    }
    m.st(tm.add(40), gmtoff);
    let z = m.posix.tm_zone;
    m.st(tm.add(48), z);
    tm
}
pub fn localtime_r(mem: &mut [u8], m: &mut Core, t: Ptr, out: Ptr) -> Ptr {
    let m = &mut M { mem, core: m };
    let p = localtime(m.mem, m.core, t);
    if p.is_null() {
        return p;
    }
    m.memcpy(out, p, 56);
    out
}
/// The time zone C's localtime would use: TZ as the instance's
/// environment has it (an IANA name, ":name", or a POSIX rule), else the
/// system's (jiff's, from TZ and /etc/localtime).
fn time_zone(m: &Core) -> jiff::tz::TimeZone {
    use jiff::tz::TimeZone;
    let tz = match m.posix.env.get(b"TZ".as_slice()) {
        Some(Some(v)) => Some(v.clone()),
        Some(None) => None,
        None => std::env::var_os("TZ").map(|v| v.into_encoded_bytes()),
    };
    match tz.as_deref().map(|v| std::str::from_utf8(v).unwrap_or("")) {
        None | Some("") | Some(":") => TimeZone::try_system().unwrap_or(TimeZone::UTC),
        Some(v) => {
            let v = v.strip_prefix(':').unwrap_or(v);
            TimeZone::get(v).or_else(|_| TimeZone::posix(v)).unwrap_or(TimeZone::UTC)
        }
    }
}
/// localtime's struct tm fields (sec, min, hour, mday, mon, year, wday,
/// yday, isdst), tm_gmtoff and tm_zone's name, as glibc's.
fn local_fields(m: &Core, secs: i64) -> Option<([i32; 9], i64, Vec<u8>)> {
    let tz = time_zone(m);
    let ts = jiff::Timestamp::from_second(secs).ok()?;
    let info = tz.to_offset_info(ts);
    let dt = info.offset().to_datetime(ts);
    let f = [
        dt.second() as i32,
        dt.minute() as i32,
        dt.hour() as i32,
        dt.day() as i32,
        dt.month() as i32 - 1,
        dt.year() as i32 - 1900,
        dt.weekday().to_sunday_zero_offset() as i32,
        dt.day_of_year() as i32 - 1,
        info.dst().is_dst() as i32,
    ];
    Some((f, info.offset().seconds() as i64, info.abbreviation().as_bytes().to_vec()))
}
pub fn setenv(mem: &mut [u8], m: &mut Core, k: Ptr, v: Ptr, over: i32) -> i32 {
    let m = &mut M { mem, core: m };
    use std::os::unix::ffi::OsStrExt;
    if k.is_null() {
        m.set_errno(libc::EINVAL);
        return -1;
    }
    let key = path(m.mem, m.core, k);
    if key.is_empty() || key.contains(&b'=') {
        m.set_errno(libc::EINVAL);
        return -1;
    }
    let val = path(m.mem, m.core, v);
    if over == 0 {
        let present = match m.posix.env.get(&key) {
            Some(Some(_)) => true,
            Some(None) => false,
            None => std::env::var_os(std::ffi::OsStr::from_bytes(&key)).is_some(),
        };
        if present {
            return 0;
        }
    }
    if let Some((_, old)) = m.posix.env_ptrs.remove(&key) {
        if !old.is_null() {
            m.free(old);
        }
    }
    m.posix.env.insert(key, Some(val));
    0
}
pub fn unsetenv(mem: &mut [u8], m: &mut Core, k: Ptr) -> i32 {
    let m = &mut M { mem, core: m };
    if k.is_null() {
        m.set_errno(libc::EINVAL);
        return -1;
    }
    let key = path(m.mem, m.core, k);
    if key.is_empty() || key.contains(&b'=') {
        m.set_errno(libc::EINVAL);
        return -1;
    }
    if let Some((_, old)) = m.posix.env_ptrs.remove(&key) {
        if !old.is_null() {
            m.free(old);
        }
    }
    m.posix.env.insert(key, None);
    0
}
pub fn system(mem: &mut [u8], m: &mut Core, cmd: Ptr) -> i32 {
    let m = &mut M { mem, core: m };
    use std::os::unix::ffi::OsStrExt;
    super::c::flush_all(m.mem, m.core);
    if cmd.is_null() {
        return 1;
    }
    let raw = m.cstr(cmd).to_vec();
    match std::process::Command::new("/bin/sh").arg("-c").arg(std::ffi::OsStr::from_bytes(&raw)).status() {
        Ok(s) => {
            use std::os::unix::process::ExitStatusExt;
            s.into_raw()
        }
        Err(_) => -1,
    }
}
pub fn atexit(mem: &mut [u8], m: &mut Core, f: Ptr) -> i32 {
    let m = &mut M { mem, core: m };
    m.posix.atexit.push(f);
    0
}
/// The functions atexit registered, last first (exit runs them).
pub(super) fn run_atexit(mem: &mut [u8], m: &mut super::Mem) {
    while let Some(f) = m.posix.atexit.pop() {
        if let Some(call) = m.hooks.void0 {
            call(mem, m, f);
        }
    }
}
/// signal: handlers are not installed (SIG_DFL is returned).
pub fn signal(_mem: &mut [u8], _m: &mut Core, _sig: i32, _h: Ptr) -> Ptr {
    Ptr::NULL
}
pub fn raise(mem: &mut [u8], m: &mut Core, sig: i32) -> i32 {
    let m = &mut M { mem, core: m };
    super::c::flush_all(m.mem, m.core);
    if sig == libc::SIGABRT || sig == libc::SIGSEGV || sig == libc::SIGILL {
        std::process::abort();
    }
    0
}

// ---- threads: one thread

pub fn pthread_mutex_init(_mem: &mut [u8], _m: &mut Core, _mu: Ptr, _a: Ptr) -> i32 {
    0
}
pub fn pthread_mutex_destroy(_mem: &mut [u8], _m: &mut Core, _mu: Ptr) -> i32 {
    0
}
pub fn pthread_mutex_lock(_mem: &mut [u8], _m: &mut Core, _mu: Ptr) -> i32 {
    0
}
pub fn pthread_mutex_trylock(_mem: &mut [u8], _m: &mut Core, _mu: Ptr) -> i32 {
    0
}
pub fn pthread_mutex_unlock(_mem: &mut [u8], _m: &mut Core, _mu: Ptr) -> i32 {
    0
}
pub fn pthread_mutexattr_init(_mem: &mut [u8], _m: &mut Core, _a: Ptr) -> i32 {
    0
}
pub fn pthread_mutexattr_destroy(_mem: &mut [u8], _m: &mut Core, _a: Ptr) -> i32 {
    0
}
pub fn pthread_mutexattr_settype(_mem: &mut [u8], _m: &mut Core, _a: Ptr, _t: i32) -> i32 {
    0
}
/// Declines (EAGAIN): SQLite then runs the task in the calling thread.
pub fn pthread_create(_mem: &mut [u8], _m: &mut Core, _t: Ptr, _a: Ptr, _f: Ptr, _arg: Ptr) -> i32 {
    libc::EAGAIN
}
pub fn pthread_join(_mem: &mut [u8], _m: &mut Core, _t: u64, _r: Ptr) -> i32 {
    libc::ESRCH
}

// ---- dynamic loading: not supported

/// dlopen fails; dlerror then says why as glibc would for a missing file,
/// else that loading is not supported.
pub fn dlopen(mem: &mut [u8], m: &mut Core, p: Ptr, _f: i32) -> Ptr {
    let m = &mut M { mem, core: m };
    let name = if p.is_null() { Vec::new() } else { m.cstr(p).to_vec() };
    let exists = name.contains(&b'/') && std::fs::metadata(os_path(&name)).is_ok();
    let mut msg = name.clone();
    if exists || name.is_empty() {
        msg.extend_from_slice(b": dynamic loading is not supported in safe Rust");
    } else {
        msg.extend_from_slice(b": cannot open shared object file: No such file or directory");
    }
    if !m.posix.dlerr_alloc.is_null() {
        let old = m.posix.dlerr_alloc;
        m.posix.dlerr_alloc = Ptr::NULL;
        m.free(old);
    }
    let ptr = m.new_cstr(&msg);
    m.posix.dlerr_alloc = ptr;
    m.posix.dlerr = ptr;
    Ptr::NULL
}
pub fn dlerror(mem: &mut [u8], m: &mut Core) -> Ptr {
    let m = &mut M { mem, core: m };
    std::mem::replace(&mut m.posix.dlerr, Ptr::NULL)
}
pub fn dlsym(_mem: &mut [u8], _m: &mut Core, _h: Ptr, _n: Ptr) -> Ptr {
    Ptr::NULL
}
pub fn dlclose(_mem: &mut [u8], _m: &mut Core, _h: Ptr) -> i32 {
    0
}

// ---- memory maps: private copies (MapEntry); MAP_SHARED is refused (D50)

pub fn mmap64(mem: &mut [u8], m: &mut Core, _a: Ptr, n: u64, _prot: i32, flags: i32, fd: i32, off: i64) -> Ptr {
    let m = &mut M { mem, core: m };
    let failed = Ptr::from_addr(u64::MAX);
    if fd < 0 || n == 0 || n > u32::MAX as u64 || flags & libc::MAP_SHARED != 0 {
        m.set_errno(libc::ENODEV);
        return failed;
    }
    let Some(id) = file_id(m.core, fd) else {
        m.set_errno(libc::EBADF);
        return failed;
    };
    let len = n as usize;
    let at = m.try_block(len, super::Kind::Map);
    if at.is_null() {
        m.set_errno(libc::ENOMEM);
        return failed;
    }
    let mut v = Vec::new();
    if v.try_reserve_exact(len).is_err() {
        m.release(at);
        m.set_errno(libc::ENOMEM);
        return failed;
    }
    v.resize(len, 0);
    use std::os::unix::fs::FileExt;
    if let Ok(got) = with_file(m.core, fd, |f| f.read_at(&mut v, off.max(0) as u64)) {
        m.bytes_mut(at, got).copy_from_slice(&v[..got]);
    }
    m.posix.maps.push(MapEntry { at, len, id, off });
    at
}
pub fn mmap(mem: &mut [u8], m: &mut Core, a: Ptr, n: u64, p: i32, f: i32, fd: i32, o: i64) -> Ptr {
    let m = &mut M { mem, core: m };
    mmap64(m.mem, m.core, a, n, p, f, fd, o)
}
pub fn munmap(mem: &mut [u8], m: &mut Core, a: Ptr, _n: u64) -> i32 {
    let m = &mut M { mem, core: m };
    let Some(i) = m.posix.maps.iter().position(|e| e.at == a) else {
        m.set_errno(libc::EINVAL);
        return -1;
    };
    let e = m.posix.maps.remove(i);
    m.release(e.at);
    0
}
/// msync: a private map has nothing to write back.
pub fn msync(_mem: &mut [u8], _m: &mut Core, _a: Ptr, _n: u64, _f: i32) -> i32 {
    0
}
/// mremap: declined (callers unmap and map again).
pub fn mremap(mem: &mut [u8], m: &mut Core, _a: Ptr, _o: u64, _n: u64, _f: i32, _va: Ptr) -> Ptr {
    let m = &mut M { mem, core: m };
    m.set_errno(libc::ENOMEM);
    Ptr::from_addr(u64::MAX)
}

// ---- qsort (through the program's comparison dispatch)

pub fn qsort(mem: &mut [u8], m: &mut super::Mem, base: Ptr, n: u64, size: u64, cmp: Ptr) {
    if n < 2 || size == 0 {
        return;
    }
    let call = m.hooks.cmp.expect("qsort: the program registered no comparison dispatch");
    // a stable merge sort of the elements' indices (glibc's qsort is a
    // stable merge sort: equal elements keep their order), comparing the
    // elements where they are; then the elements in their new order
    let (n, size) = (n as usize, size as usize);
    let at = |i: usize| base.add((i * size) as i64);
    let mut idx: Vec<usize> = (0..n).collect();
    let mut tmp: Vec<usize> = vec![0; n];
    let mut width = 1;
    while width < n {
        let mut lo = 0;
        while lo < n {
            let mid = (lo + width).min(n);
            let hi = (lo + 2 * width).min(n);
            let (mut i, mut j, mut k) = (lo, mid, lo);
            while i < mid && j < hi {
                // (the right one first only when strictly smaller: stable)
                if call(mem, m, cmp, at(idx[j]), at(idx[i])) < 0 {
                    tmp[k] = idx[j];
                    j += 1;
                } else {
                    tmp[k] = idx[i];
                    i += 1;
                }
                k += 1;
            }
            tmp[k..k + (mid - i)].copy_from_slice(&idx[i..mid]);
            k += mid - i;
            tmp[k..k + (hi - j)].copy_from_slice(&idx[j..hi]);
            lo = hi;
        }
        std::mem::swap(&mut idx, &mut tmp);
        width *= 2;
    }
    let copy = m.malloc(mem, (n * size) as u64);
    for (k, &i) in idx.iter().enumerate() {
        mem.memcpy(copy.add((k * size) as i64), at(i), size as u64);
    }
    mem.memcpy(base, copy, (n * size) as u64);
    m.free(mem, copy);
}

// ---- math (std's, which calls the system libm)

macro_rules! math1 { ($($f:ident),*) => {$( pub fn $f(_mem: &mut [u8], _m: &mut Core, x: f64) -> f64 { x.$f() } )*}; }
math1!(acos, acosh, asin, asinh, atan, atanh, cos, cosh, exp, sin, sinh, sqrt, tan, tanh, trunc, floor, ceil);
pub fn log(_mem: &mut [u8], _m: &mut Core, x: f64) -> f64 {
    x.ln()
}
pub fn log10(_mem: &mut [u8], _m: &mut Core, x: f64) -> f64 {
    x.log10()
}
pub fn log2(_mem: &mut [u8], _m: &mut Core, x: f64) -> f64 {
    x.log2()
}
pub fn pow(_mem: &mut [u8], _m: &mut Core, x: f64, y: f64) -> f64 {
    x.powf(y)
}
pub fn atan2(_mem: &mut [u8], _m: &mut Core, y: f64, x: f64) -> f64 {
    y.atan2(x)
}
pub fn fmod(_mem: &mut [u8], _m: &mut Core, x: f64, y: f64) -> f64 {
    x % y
}

// ---- sscanf (the conversions C programs use: d i u x ld lld f lf s c n %[)

pub fn __isoc99_sscanf(mem: &mut [u8], m: &mut Core, s: Ptr, fmt: Ptr, va: Ptr) -> i32 {
    let m = &mut M { mem, core: m };
    let input = m.cstr(s).to_vec();
    let f = m.cstr(fmt).to_vec();
    let mut args = va;
    let mut next = |m: &mut M| -> Ptr {
        let p: Ptr = m.ld(args);
        args = args.add(8);
        p
    };
    let (mut i, mut k, mut assigned) = (0usize, 0usize, 0i32);
    let ws = |c: u8| matches!(c, 9..=13 | 32);
    while k < f.len() {
        let c = f[k];
        if ws(c) {
            while i < input.len() && ws(input[i]) {
                i += 1;
            }
            k += 1;
            continue;
        }
        if c != b'%' {
            if i < input.len() && input[i] == c {
                i += 1;
                k += 1;
                continue;
            }
            break;
        }
        k += 1;
        let skip = k < f.len() && f[k] == b'*';
        if skip {
            k += 1;
        }
        let mut width = 0usize;
        while k < f.len() && f[k].is_ascii_digit() {
            width = width * 10 + (f[k] - b'0') as usize;
            k += 1;
        }
        let mut long = 0;
        let mut short = 0;
        while k < f.len() && matches!(f[k], b'l' | b'h' | b'z' | b'j' | b'L') {
            match f[k] {
                b'h' => short += 1,
                b'l' | b'z' | b'j' | b'L' => long += 1,
                _ => {}
            }
            k += 1;
        }
        if k >= f.len() {
            break;
        }
        let conv = f[k];
        k += 1;
        if conv != b'c' && conv != b'[' && conv != b'n' {
            while i < input.len() && ws(input[i]) {
                i += 1;
            }
        }
        let lim = if width == 0 { usize::MAX } else { width };
        match conv {
            b'd' | b'i' | b'u' | b'x' => {
                let start = i;
                let mut j = i;
                if j < input.len() && (input[j] == b'-' || input[j] == b'+') {
                    j += 1;
                }
                let mut base = if conv == b'x' { 16 } else { 10 };
                if (conv == b'i' || conv == b'x')
                    && j + 2 < input.len()
                    && (j + 2 - start) < lim
                    && input[j] == b'0'
                    && (input[j + 1] | 32) == b'x'
                    && (input[j + 2] as char).is_ascii_hexdigit()
                {
                    base = 16;
                    j += 2;
                } else if conv == b'i' && j < input.len() && (j - start) < lim && input[j] == b'0' {
                    base = 8;
                }
                let dstart = j;
                while j < input.len() && j - start < lim && (input[j] as char).is_digit(base) {
                    j += 1;
                }
                if j == dstart {
                    break;
                }
                let digits = std::str::from_utf8(&input[dstart..j]).unwrap_or("");
                let neg = input[start] == b'-';
                let v = i128::from_str_radix(digits, base).unwrap_or(0) * if neg { -1 } else { 1 };
                i = j;
                if !skip {
                    let p = next(m);
                    if short >= 2 {
                        m.st(p, v as i8);
                    } else if short == 1 {
                        m.st(p, v as i16);
                    } else if long > 0 {
                        m.st(p, v as i64);
                    } else {
                        m.st(p, v as i32);
                    }
                    assigned += 1;
                }
            }
            b'f' | b'e' | b'g' => {
                let end = i.saturating_add(lim).min(input.len());
                let (v, used) = super::fmt::parse_double(&input[i..end]);
                if used == 0 {
                    break;
                }
                i += used;
                if !skip {
                    let p = next(m);
                    if long > 0 { m.st(p, v) } else { m.st(p, v as f32) }
                    assigned += 1;
                }
            }
            b's' => {
                let start = i;
                while i < input.len() && !ws(input[i]) && i - start < lim {
                    i += 1;
                }
                if i == start {
                    break;
                }
                if !skip {
                    let p = next(m);
                    let mut v = input[start..i].to_vec();
                    v.push(0);
                    m.bytes_mut(p, v.len()).copy_from_slice(&v);
                    assigned += 1;
                }
            }
            b'c' => {
                let n = if width == 0 { 1 } else { width };
                if i + n > input.len() {
                    break;
                }
                if !skip {
                    let p = next(m);
                    m.bytes_mut(p, n).copy_from_slice(&input[i..i + n]);
                    assigned += 1;
                }
                i += n;
            }
            b'n' => {
                if !skip {
                    let p = next(m);
                    m.st(p, i as i32);
                }
            }
            b'%' => {
                if i < input.len() && input[i] == b'%' {
                    i += 1;
                } else {
                    break;
                }
            }
            _ => break,
        }
    }
    if assigned == 0 && i >= input.len() && !input.is_empty() {
        return assigned;
    }
    if input.is_empty() { -1 } else { assigned }
}
pub fn sscanf(mem: &mut [u8], m: &mut Core, s: Ptr, fmt: Ptr, va: Ptr) -> i32 {
    let m = &mut M { mem, core: m };
    __isoc99_sscanf(m.mem, m.core, s, fmt, va)
}

/// alarm: no signal is delivered (signal handlers are not installed).
pub fn alarm(_mem: &mut [u8], _m: &mut Core, _s: u32) -> u32 {
    0
}

/// rdtsc for inline assembly: a monotonic count of nanoseconds (lo, hi).
pub fn rdtsc(_mem: &mut [u8], _m: &mut Core) -> (u32, u32) {
    use std::sync::OnceLock;
    static START: OnceLock<std::time::Instant> = OnceLock::new();
    let t = START.get_or_init(std::time::Instant::now).elapsed().as_nanos() as u64;
    (t as u32, (t >> 32) as u32)
}
