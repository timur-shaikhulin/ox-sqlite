#![forbid(unsafe_code)]

//! The C library over `Core`: what C programs translated in checked mode
//! call (named as in C). Behaviour follows glibc where a program can see it
//! (stdout buffering, printf formats, strtol's edge cases).

pub use super::posix::*;
#[cfg(feature = "host")]
pub use super::host::*;
use super::{Kind, Core, Ptr};
use std::io::{IsTerminal, Read, Seek, SeekFrom, Write};

// ---- streams

/// A FILE: its handle, its output buffer and its state.
pub struct Stream {
    handle: Handle,
    buf: Vec<u8>,
    /// 0: unbuffered, 1: line, 2: full (glibc's _IONBF / _IOLBF / _IOFBF)
    mode: u8,
    cap: usize,
    unread: Vec<u8>,
    eof: bool,
    err: bool,
}

enum Handle {
    Stdin,
    Stdout,
    Stderr,
    File(std::fs::File),
    /// popen(cmd, "r") / popen(cmd, "w")
    PipeIn(std::process::Child),
    PipeOut(std::process::Child),
    Closed,
}

#[derive(Default)]
pub struct Files {
    streams: Vec<Stream>,
    free_streams: Vec<usize>,
    /// FILE* (a 4-byte block holding its stream index) of each stream
    ptrs: Vec<Ptr>,
    /// the variables stdin, stdout, stderr (each holds a FILE*)
    vars: [Ptr; 3],
    /// open file descriptors (index = fd; 0-2 are the standard ones)
    fds: Vec<Option<std::fs::File>>,
}

fn blksize_of(fd: u32) -> usize {
    use std::os::unix::fs::MetadataExt;
    std::fs::metadata(format!("/proc/self/fd/{fd}")).map(|m| m.blksize() as usize).unwrap_or(4096).max(1)
}

pub(super) fn init(m: &mut Core) {
    let out_tty = std::io::stdout().is_terminal();
    for (i, h) in [Handle::Stdin, Handle::Stdout, Handle::Stderr].into_iter().enumerate() {
        let (mode, cap) = match i {
            1 if out_tty => (1, 1024),
            1 => (2, blksize_of(1)),
            2 => (0, 0),
            _ => (2, 4096),
        };
        add_stream(m, Stream { handle: h, buf: Vec::new(), mode, cap, unread: Vec::new(), eof: false, err: false });
    }
    for i in 0..3 {
        let v = m.block(8, Kind::Global);
        let f = m.files.ptrs[i];
        m.st(v, f);
        m.files.vars[i] = v;
    }
    m.files.fds = vec![None, None, None];
}

fn add_stream(m: &mut Core, s: Stream) -> Ptr {
    let i = match m.files.free_streams.pop() {
        Some(idx) => {
            m.files.streams[idx] = s;
            idx as u32
        }
        None => {
            let idx = m.files.streams.len() as u32;
            m.files.streams.push(s);
            m.files.ptrs.push(Ptr::NULL);
            idx
        }
    };
    let p = m.block(4, Kind::File);
    m.st(p, i);
    m.files.ptrs[i as usize] = p;
    p
}

/// The address of the C library's variable `name` (stdin, stdout, stderr).
pub fn var(m: &Core, name: &str) -> Ptr {
    match name {
        "stdin" => m.files.vars[0],
        "stdout" => m.files.vars[1],
        "stderr" => m.files.vars[2],
        _ => panic!("the C library variable {name} is not provided"),
    }
}

fn stream_index(m: &mut Core, f: Ptr) -> usize {
    if f.is_null() {
        panic!("stdio call with a null FILE*");
    }
    let b = m.live(f, "stdio");
    if b.kind != Kind::File {
        panic!("{f:?} is not a FILE*");
    }
    m.ld::<u32>(f) as usize
}

fn raw_write(h: &mut Handle, b: &[u8]) -> bool {
    match h {
        Handle::Stdout => {
            let mut o = std::io::stdout().lock();
            o.write_all(b).is_ok() && o.flush().is_ok()
        }
        Handle::Stderr => {
            let mut o = std::io::stderr().lock();
            o.write_all(b).is_ok() && o.flush().is_ok()
        }
        Handle::File(f) => f.write_all(b).is_ok(),
        Handle::PipeOut(c) => c.stdin.as_mut().is_some_and(|w| w.write_all(b).is_ok()),
        _ => false,
    }
}

fn flush_stream(s: &mut Stream) -> bool {
    if s.buf.is_empty() {
        return true;
    }
    let b = std::mem::take(&mut s.buf);
    let ok = raw_write(&mut s.handle, &b);
    if !ok {
        s.err = true;
    }
    ok
}

/// Writes bytes to a stream as glibc would (its buffering mode).
pub fn stream_write(m: &mut Core, f: Ptr, b: &[u8]) -> bool {
    let i = stream_index(m, f);
    // reading stdin first flushes stdout's line buffer in glibc: not modelled
    let s = &mut m.files.streams[i];
    match s.mode {
        0 => {
            let ok = flush_stream(s) && raw_write(&mut s.handle, b);
            if !ok {
                s.err = true;
            }
            ok
        }
        1 => {
            s.buf.extend_from_slice(b);
            if let Some(n) = s.buf.iter().rposition(|&c| c == b'\n') {
                let rest = s.buf.split_off(n + 1);
                let ok = flush_stream(s);
                s.buf = rest;
                ok
            } else if s.buf.len() >= s.cap {
                flush_stream(s)
            } else {
                true
            }
        }
        _ => {
            if s.buf.len() + b.len() > s.cap {
                // glibc: fill the buffer, write it, then the rest in whole blocks
                let room = s.cap - s.buf.len();
                s.buf.extend_from_slice(&b[..room]);
                if !flush_stream(s) {
                    return false;
                }
                let mut rest = &b[room..];
                while rest.len() >= s.cap {
                    if !raw_write(&mut s.handle, &rest[..s.cap]) {
                        s.err = true;
                        return false;
                    }
                    rest = &rest[s.cap..];
                }
                s.buf.extend_from_slice(rest);
                true
            } else {
                s.buf.extend_from_slice(b);
                true
            }
        }
    }
}

pub fn fflush(m: &mut Core, f: Ptr) -> i32 {
    if f.is_null() {
        let mut ok = true;
        for s in &mut m.files.streams {
            ok &= flush_stream(s);
        }
        return if ok { 0 } else { -1 };
    }
    let i = stream_index(m, f);
    if flush_stream(&mut m.files.streams[i]) { 0 } else { -1 }
}

pub fn fputs(m: &mut Core, s: Ptr, f: Ptr) -> i32 {
    let b = m.cstr(s).to_vec();
    if stream_write(m, f, &b) { 1 } else { -1 }
}

pub fn puts(m: &mut Core, s: Ptr) -> i32 {
    let mut b = m.cstr(s).to_vec();
    b.push(b'\n');
    let out = m.files.ptrs[1];
    if stream_write(m, out, &b) { 1 } else { -1 }
}

pub fn fputc(m: &mut Core, c: i32, f: Ptr) -> i32 {
    if stream_write(m, f, &[c as u8]) { c & 0xff } else { -1 }
}

pub fn putc(m: &mut Core, c: i32, f: Ptr) -> i32 {
    fputc(m, c, f)
}

pub fn putchar(m: &mut Core, c: i32) -> i32 {
    let out = m.files.ptrs[1];
    fputc(m, c, out)
}

pub fn fwrite(m: &mut Core, p: Ptr, size: u64, n: u64, f: Ptr) -> u64 {
    let t = size * n;
    if t == 0 {
        return 0;
    }
    let b = m.bytes(p, t as usize).to_vec();
    if stream_write(m, f, &b) { n } else { 0 }
}

fn read_some(m: &mut Core, i: usize, want: usize) -> Vec<u8> {
    let s = &mut m.files.streams[i];
    let mut out = Vec::new();
    while !s.unread.is_empty() && out.len() < want {
        out.push(s.unread.pop().unwrap());
    }
    if out.len() == want {
        return out;
    }
    let mut buf = vec![0u8; want - out.len()];
    let n = match &mut s.handle {
        Handle::Stdin => std::io::stdin().lock().read(&mut buf),
        Handle::File(f) => f.read(&mut buf),
        Handle::PipeIn(c) => match c.stdout.as_mut() {
            Some(r) => r.read(&mut buf),
            None => Ok(0),
        },
        _ => Ok(0),
    };
    match n {
        Ok(0) => s.eof = true,
        Ok(n) => out.extend_from_slice(&buf[..n]),
        Err(_) => s.err = true,
    }
    out
}

pub fn fgetc(m: &mut Core, f: Ptr) -> i32 {
    let i = stream_index(m, f);
    match read_some(m, i, 1).first() {
        Some(&c) => c as i32,
        None => -1,
    }
}

pub fn getc(m: &mut Core, f: Ptr) -> i32 {
    fgetc(m, f)
}

pub fn getchar(m: &mut Core) -> i32 {
    let i = m.files.ptrs[0];
    fgetc(m, i)
}

pub fn ungetc(m: &mut Core, c: i32, f: Ptr) -> i32 {
    if c < 0 {
        return -1;
    }
    let i = stream_index(m, f);
    m.files.streams[i].unread.push(c as u8);
    m.files.streams[i].eof = false;
    c
}

pub fn fgets(m: &mut Core, s: Ptr, n: i32, f: Ptr) -> Ptr {
    if n <= 0 {
        return Ptr::NULL;
    }
    let i = stream_index(m, f);
    let mut line = Vec::new();
    while line.len() + 1 < n as usize {
        match read_some(m, i, 1).first() {
            Some(&c) => {
                line.push(c);
                if c == b'\n' {
                    break;
                }
            }
            None => break,
        }
    }
    if line.is_empty() {
        return Ptr::NULL;
    }
    line.push(0);
    m.bytes_mut(s, line.len()).copy_from_slice(&line);
    s
}

pub fn fread(m: &mut Core, p: Ptr, size: u64, n: u64, f: Ptr) -> u64 {
    let t = (size * n) as usize;
    if t == 0 {
        return 0;
    }
    let i = stream_index(m, f);
    let mut got = Vec::new();
    while got.len() < t {
        let b = read_some(m, i, t - got.len());
        if b.is_empty() {
            break;
        }
        got.extend_from_slice(&b);
    }
    m.bytes_mut(p, got.len()).copy_from_slice(&got);
    (got.len() as u64) / size
}

pub fn feof(m: &mut Core, f: Ptr) -> i32 {
    let i = stream_index(m, f);
    m.files.streams[i].eof as i32
}

pub fn ferror(m: &mut Core, f: Ptr) -> i32 {
    let i = stream_index(m, f);
    m.files.streams[i].err as i32
}

pub fn clearerr(m: &mut Core, f: Ptr) {
    let i = stream_index(m, f);
    m.files.streams[i].eof = false;
    m.files.streams[i].err = false;
}

pub fn fopen(m: &mut Core, path: Ptr, mode: Ptr) -> Ptr {
    use std::os::unix::ffi::OsStrExt;
    let raw_path = m.cstr(path).to_vec();
    let p = std::ffi::OsStr::from_bytes(&raw_path);
    let md = m.cstr(mode).to_vec();
    let mut o = std::fs::OpenOptions::new();
    let plus = md.contains(&b'+');
    match md.first() {
        Some(b'r') => o.read(true).write(plus),
        Some(b'w') => o.write(true).create(true).truncate(true).read(plus),
        Some(b'a') => o.append(true).create(true).read(plus),
        _ => {
            m.set_errno(22);
            return Ptr::NULL;
        }
    };
    match o.open(p) {
        Ok(f) => {
            let cap = blksize_of(0).max(4096);
            add_stream(m, Stream { handle: Handle::File(f), buf: Vec::new(), mode: 2, cap, unread: Vec::new(), eof: false, err: false })
        }
        Err(e) => {
            m.set_errno(e.raw_os_error().unwrap_or(5));
            Ptr::NULL
        }
    }
}

pub fn fopen64(m: &mut Core, path: Ptr, mode: Ptr) -> Ptr {
    fopen(m, path, mode)
}

pub fn popen(m: &mut Core, cmd: Ptr, mode: Ptr) -> Ptr {
    use std::os::unix::ffi::OsStrExt;
    use std::process::{Command, Stdio};
    flush_all(m);
    let raw_cmd = m.cstr(cmd).to_vec();
    let c = std::ffi::OsStr::from_bytes(&raw_cmd);
    let w = m.cstr(mode).first() == Some(&b'w');
    let mut k = Command::new("/bin/sh");
    k.arg("-c").arg(c);
    if w { k.stdin(Stdio::piped()); } else { k.stdout(Stdio::piped()); }
    match k.spawn() {
        Ok(child) => {
            let h = if w { Handle::PipeOut(child) } else { Handle::PipeIn(child) };
            add_stream(m, Stream { handle: h, buf: Vec::new(), mode: 2, cap: 4096, unread: Vec::new(), eof: false, err: false })
        }
        Err(e) => {
            m.set_errno(e.raw_os_error().unwrap_or(12));
            Ptr::NULL
        }
    }
}

pub fn pclose(m: &mut Core, f: Ptr) -> i32 {
    use std::os::unix::process::ExitStatusExt;
    let i = stream_index(m, f);
    flush_stream(&mut m.files.streams[i]);
    let h = std::mem::replace(&mut m.files.streams[i].handle, Handle::Closed);
    if i >= 3 {
        m.files.streams[i].buf = Vec::new();
        m.files.streams[i].unread = Vec::new();
        m.files.ptrs[i] = Ptr::NULL;
        m.files.free_streams.push(i);
        m.release(f.block());
    }
    match h {
        Handle::PipeIn(mut c) | Handle::PipeOut(mut c) => {
            drop(c.stdin.take());
            c.wait().map(|s| s.into_raw()).unwrap_or(-1)
        }
        _ => -1,
    }
}

pub fn fclose(m: &mut Core, f: Ptr) -> i32 {
    let i = stream_index(m, f);
    let ok = flush_stream(&mut m.files.streams[i]);
    m.files.streams[i].handle = Handle::Closed;
    if i >= 3 {
        m.files.streams[i].buf = Vec::new();
        m.files.streams[i].unread = Vec::new();
        m.files.ptrs[i] = Ptr::NULL;
        m.files.free_streams.push(i);
        m.release(f.block());
    }
    if ok { 0 } else { -1 }
}

pub fn fseek(m: &mut Core, f: Ptr, off: i64, whence: i32) -> i32 {
    let i = stream_index(m, f);
    let s = &mut m.files.streams[i];
    flush_stream(s);
    s.unread.clear();
    s.eof = false;
    let pos = match whence {
        0 => SeekFrom::Start(off as u64),
        1 => SeekFrom::Current(off),
        _ => SeekFrom::End(off),
    };
    match &mut s.handle {
        Handle::File(f) => {
            if f.seek(pos).is_ok() {
                0
            } else {
                -1
            }
        }
        _ => -1,
    }
}

pub fn ftell(m: &mut Core, f: Ptr) -> i64 {
    let i = stream_index(m, f);
    let s = &mut m.files.streams[i];
    let pending = s.buf.len() as i64 - s.unread.len() as i64;
    match &mut s.handle {
        Handle::File(f) => f.stream_position().map(|p| p as i64 + pending).unwrap_or(-1),
        _ => -1,
    }
}

pub fn rewind(m: &mut Core, f: Ptr) {
    fseek(m, f, 0, 0);
    let i = stream_index(m, f);
    m.files.streams[i].err = false;
}

pub fn setvbuf(m: &mut Core, f: Ptr, _buf: Ptr, mode: i32, size: u64) -> i32 {
    let i = stream_index(m, f);
    let s = &mut m.files.streams[i];
    flush_stream(s);
    s.mode = match mode {
        2 => 0,
        1 => 1,
        _ => 2,
    };
    if size > 0 {
        s.cap = size as usize;
    }
    0
}

/// Flushes every stream (exit and returning from main do this).
pub fn flush_all(m: &mut Core) {
    fflush(m, Ptr::NULL);
}

pub fn exit(m: &mut super::Mem, code: i32) -> ! {
    super::posix::run_atexit(m);
    flush_all(m);
    m.write_local_counts();
    if std::env::var_os("CRT_STATS").is_some() {
        eprintln!("{}", m.stats());
    }
    std::process::exit(code)
}

pub fn abort(m: &mut Core) -> ! {
    let _ = m;
    std::process::abort()
}

pub fn __assert_fail(m: &mut Core, expr: Ptr, file: Ptr, line: u32, func: Ptr) -> ! {
    let e = String::from_utf8_lossy(m.cstr(expr)).into_owned();
    let f = String::from_utf8_lossy(m.cstr(file)).into_owned();
    let fun = String::from_utf8_lossy(m.cstr(func)).into_owned();
    flush_all(m);
    let prog = std::env::args().next().unwrap_or_default();
    eprintln!("{prog}: {f}:{line}: {fun}: Assertion `{e}' failed.");
    std::process::abort()
}

// ---- memory and strings

pub fn malloc(m: &mut Core, n: u64) -> Ptr {
    m.malloc(n)
}
pub fn calloc(m: &mut Core, n: u64, s: u64) -> Ptr {
    m.calloc(n, s)
}
pub fn realloc(m: &mut Core, p: Ptr, n: u64) -> Ptr {
    m.realloc(p, n)
}
pub fn free(m: &mut Core, p: Ptr) {
    m.free(p)
}
pub fn memcpy(m: &mut Core, d: Ptr, s: Ptr, n: u64) -> Ptr {
    m.memcpy(d, s, n)
}
pub fn memmove(m: &mut Core, d: Ptr, s: Ptr, n: u64) -> Ptr {
    m.memcpy(d, s, n)
}
pub fn memset(m: &mut Core, d: Ptr, c: i32, n: u64) -> Ptr {
    m.memset(d, c, n)
}

pub fn memcmp(m: &mut Core, a: Ptr, b: Ptr, n: u64) -> i32 {
    if n == 0 {
        return 0;
    }
    let (x, y) = (m.bytes(a, n as usize), m.bytes(b, n as usize));
    for (p, q) in x.iter().zip(y) {
        if p != q {
            return *p as i32 - *q as i32;
        }
    }
    0
}

pub fn memchr(m: &mut Core, s: Ptr, c: i32, n: u64) -> Ptr {
    if n == 0 {
        return Ptr::NULL;
    }
    match m.bytes(s, n as usize).iter().position(|&x| x == c as u8) {
        Some(i) => s.add(i as i64),
        None => Ptr::NULL,
    }
}

pub fn strlen(m: &mut Core, s: Ptr) -> u64 {
    m.cstr(s).len() as u64
}

pub fn strnlen(m: &mut Core, s: Ptr, n: u64) -> u64 {
    let r = m.rest(s);
    let lim = r.len().min(n as usize);
    r[..lim].iter().position(|&c| c == 0).unwrap_or(lim) as u64
}

pub fn strcmp(m: &mut Core, a: Ptr, b: Ptr) -> i32 {
    cmp_bytes(m.cstr(a), m.cstr(b), usize::MAX)
}

pub fn strncmp(m: &mut Core, a: Ptr, b: Ptr, n: u64) -> i32 {
    if n == 0 {
        return 0;
    }
    let x = bounded(m, a, n as usize);
    let y = bounded(m, b, n as usize);
    cmp_bytes(&x, &y, n as usize)
}

/// The bytes of the string at p up to its NUL or n bytes.
fn bounded(m: &mut Core, p: Ptr, n: usize) -> Vec<u8> {
    let r = m.rest(p);
    let mut v = Vec::new();
    for &c in r.iter().take(n) {
        if c == 0 {
            break;
        }
        v.push(c);
    }
    if v.len() < n && v.len() == r.len() {
        panic!("C string at {p:?} has no NUL in its object");
    }
    v
}

/// strcasecmp (POSIX): strcmp of the strings with ASCII letters lowered
/// (the C locale's tolower, as glibc's in it).
pub fn strcasecmp(m: &mut Core, a: Ptr, b: Ptr) -> i32 {
    let x: Vec<u8> = m.cstr(a).to_ascii_lowercase();
    let y: Vec<u8> = m.cstr(b).to_ascii_lowercase();
    cmp_bytes(&x, &y, usize::MAX)
}

/// strncasecmp (POSIX): strcasecmp of at most n bytes.
pub fn strncasecmp(m: &mut Core, a: Ptr, b: Ptr, n: u64) -> i32 {
    if n == 0 {
        return 0;
    }
    let x = bounded(m, a, n as usize).to_ascii_lowercase();
    let y = bounded(m, b, n as usize).to_ascii_lowercase();
    cmp_bytes(&x, &y, n as usize)
}

fn cmp_bytes(a: &[u8], b: &[u8], n: usize) -> i32 {
    let mut i = 0;
    loop {
        if i == n {
            return 0;
        }
        let x = a.get(i).copied().unwrap_or(0);
        let y = b.get(i).copied().unwrap_or(0);
        if x != y {
            return x as i32 - y as i32;
        }
        if x == 0 {
            return 0;
        }
        i += 1;
    }
}

pub fn strcpy(m: &mut Core, d: Ptr, s: Ptr) -> Ptr {
    let mut b = m.cstr(s).to_vec();
    b.push(0);
    m.bytes_mut(d, b.len()).copy_from_slice(&b);
    d
}

pub fn strncpy(m: &mut Core, d: Ptr, s: Ptr, n: u64) -> Ptr {
    let mut b = bounded(m, s, n as usize);
    b.resize(n as usize, 0);
    m.bytes_mut(d, n as usize).copy_from_slice(&b);
    d
}

pub fn strcat(m: &mut Core, d: Ptr, s: Ptr) -> Ptr {
    let n = m.cstr(d).len();
    strcpy(m, d.add(n as i64), s);
    d
}

pub fn strncat(m: &mut Core, d: Ptr, s: Ptr, n: u64) -> Ptr {
    let at = d.add(m.cstr(d).len() as i64);
    let mut b = bounded(m, s, n as usize);
    b.push(0);
    m.bytes_mut(at, b.len()).copy_from_slice(&b);
    d
}

pub fn strdup(m: &mut Core, s: Ptr) -> Ptr {
    let b = m.cstr(s).to_vec();
    m.new_cstr(&b)
}

pub fn strndup(m: &mut Core, s: Ptr, n: u64) -> Ptr {
    let b = bounded(m, s, n as usize);
    m.new_cstr(&b)
}

pub fn strchr(m: &mut Core, s: Ptr, c: i32) -> Ptr {
    let b = m.cstr(s);
    let c = c as u8;
    if c == 0 {
        return s.add(b.len() as i64);
    }
    match b.iter().position(|&x| x == c) {
        Some(i) => s.add(i as i64),
        None => Ptr::NULL,
    }
}

pub fn strrchr(m: &mut Core, s: Ptr, c: i32) -> Ptr {
    let b = m.cstr(s);
    let c = c as u8;
    if c == 0 {
        return s.add(b.len() as i64);
    }
    match b.iter().rposition(|&x| x == c) {
        Some(i) => s.add(i as i64),
        None => Ptr::NULL,
    }
}

pub fn strstr(m: &mut Core, h: Ptr, n: Ptr) -> Ptr {
    let (hb, nb) = (m.cstr(h), m.cstr(n));
    if nb.is_empty() {
        return h;
    }
    match hb.windows(nb.len()).position(|w| w == nb) {
        Some(i) => h.add(i as i64),
        None => Ptr::NULL,
    }
}

pub fn strspn(m: &mut Core, s: Ptr, a: Ptr) -> u64 {
    let acc = m.cstr(a).to_vec();
    m.cstr(s).iter().take_while(|c| acc.contains(c)).count() as u64
}

pub fn strcspn(m: &mut Core, s: Ptr, r: Ptr) -> u64 {
    let rej = m.cstr(r).to_vec();
    m.cstr(s).iter().take_while(|c| !rej.contains(c)).count() as u64
}

pub fn strpbrk(m: &mut Core, s: Ptr, a: Ptr) -> Ptr {
    let acc = m.cstr(a).to_vec();
    match m.cstr(s).iter().position(|c| acc.contains(c)) {
        Some(i) => s.add(i as i64),
        None => Ptr::NULL,
    }
}

// ---- ctype (the "C" locale)

// (the ctype functions take m like every C library function here: the
// translation calls them all the same way)
fn c_isspace(c: i32) -> i32 {
    matches!(c, 9..=13 | 32) as i32
}
fn c_isdigit(c: i32) -> i32 {
    (48..=57).contains(&c) as i32
}
fn c_isxdigit(c: i32) -> i32 {
    (c_isdigit(c) != 0 || (65..=70).contains(&c) || (97..=102).contains(&c)) as i32
}
fn c_isalpha(c: i32) -> i32 {
    ((65..=90).contains(&c) || (97..=122).contains(&c)) as i32
}
fn c_isalnum(c: i32) -> i32 {
    (c_isalpha(c) != 0 || c_isdigit(c) != 0) as i32
}
fn c_isupper(c: i32) -> i32 {
    (65..=90).contains(&c) as i32
}
fn c_islower(c: i32) -> i32 {
    (97..=122).contains(&c) as i32
}
fn c_isprint(c: i32) -> i32 {
    (32..=126).contains(&c) as i32
}
fn c_ispunct(c: i32) -> i32 {
    (c_isprint(c) != 0 && c_isalnum(c) == 0 && c != 32) as i32
}
fn c_iscntrl(c: i32) -> i32 {
    ((0..32).contains(&c) || c == 127) as i32
}
fn c_toupper(c: i32) -> i32 {
    if c_islower(c) != 0 { c - 32 } else { c }
}
fn c_tolower(c: i32) -> i32 {
    if c_isupper(c) != 0 { c + 32 } else { c }
}

pub fn isspace(_m: &mut Core, c: i32) -> i32 {
    c_isspace(c)
}
pub fn isdigit(_m: &mut Core, c: i32) -> i32 {
    c_isdigit(c)
}
pub fn isxdigit(_m: &mut Core, c: i32) -> i32 {
    c_isxdigit(c)
}
pub fn isalpha(_m: &mut Core, c: i32) -> i32 {
    c_isalpha(c)
}
pub fn isalnum(_m: &mut Core, c: i32) -> i32 {
    c_isalnum(c)
}
pub fn isupper(_m: &mut Core, c: i32) -> i32 {
    c_isupper(c)
}
pub fn islower(_m: &mut Core, c: i32) -> i32 {
    c_islower(c)
}
pub fn isprint(_m: &mut Core, c: i32) -> i32 {
    c_isprint(c)
}
pub fn ispunct(_m: &mut Core, c: i32) -> i32 {
    c_ispunct(c)
}
pub fn iscntrl(_m: &mut Core, c: i32) -> i32 {
    c_iscntrl(c)
}
pub fn toupper(_m: &mut Core, c: i32) -> i32 {
    c_toupper(c)
}
pub fn tolower(_m: &mut Core, c: i32) -> i32 {
    c_tolower(c)
}

// ---- numbers

/// strtol's core: the value, the bytes used, overflow.
fn parse_int(b: &[u8], base: i32, signed: bool) -> (i128, usize, bool) {
    let mut i = 0;
    while i < b.len() && c_isspace(b[i] as i32) != 0 {
        i += 1;
    }
    let mut neg = false;
    if i < b.len() && (b[i] == b'+' || b[i] == b'-') {
        neg = b[i] == b'-';
        i += 1;
    }
    let mut base = base as u32;
    let start = i;
    if (base == 0 || base == 16) && i + 1 < b.len() && b[i] == b'0' && (b[i + 1] | 32) == b'x' && i + 2 < b.len()
        && (b[i + 2] as char).is_ascii_hexdigit()
    {
        base = 16;
        i += 2;
    } else if base == 0 {
        base = if i < b.len() && b[i] == b'0' { 8 } else { 10 };
    }
    let digits = i;
    let mut v: i128 = 0;
    let mut over = false;
    while i < b.len() {
        let d = match (b[i] as char).to_digit(36) {
            Some(d) if d < base => d,
            _ => break,
        };
        v = v * base as i128 + d as i128;
        if v > u64::MAX as i128 * 2 {
            over = true;
            v = u64::MAX as i128 * 2;
        }
        i += 1;
    }
    if i == digits {
        return (0, if base == 16 && digits > start { start + 1 } else { 0 }, false);
    }
    let _ = signed;
    (if neg { -v } else { v }, i, over)
}

fn strto(m: &mut Core, s: Ptr, end: Ptr, base: i32, lo: i128, hi: i128, unsigned: bool) -> i128 {
    let b = m.cstr(s).to_vec();
    let (v, used, over) = parse_int(&b, base, !unsigned);
    if !end.is_null() {
        m.st(end, s.add(used as i64));
    }
    if unsigned {
        let mag = v.unsigned_abs();
        if over || mag > hi as u128 {
            m.set_errno(34);
            return hi;
        }
        return if v < 0 { (hi as u128 + 1 - mag) as i128 } else { v };
    }
    if over {
        m.set_errno(34);
        return if v < 0 { lo } else { hi };
    }
    if v > hi {
        m.set_errno(34);
        return hi;
    }
    if v < lo {
        m.set_errno(34);
        return lo;
    }
    v
}

pub fn strtol(m: &mut Core, s: Ptr, end: Ptr, base: i32) -> i64 {
    strto(m, s, end, base, i64::MIN as i128, i64::MAX as i128, false) as i64
}
pub fn strtoll(m: &mut Core, s: Ptr, end: Ptr, base: i32) -> i64 {
    strtol(m, s, end, base)
}
pub fn strtoul(m: &mut Core, s: Ptr, end: Ptr, base: i32) -> u64 {
    strto(m, s, end, base, 0, u64::MAX as i128, true) as u64
}
pub fn strtoull(m: &mut Core, s: Ptr, end: Ptr, base: i32) -> u64 {
    strtoul(m, s, end, base)
}
pub fn atoi(m: &mut Core, s: Ptr) -> i32 {
    strtol(m, s, Ptr::NULL, 10) as i32
}
pub fn atol(m: &mut Core, s: Ptr) -> i64 {
    strtol(m, s, Ptr::NULL, 10)
}
pub fn atoll(m: &mut Core, s: Ptr) -> i64 {
    strtol(m, s, Ptr::NULL, 10)
}

pub fn strtod(m: &mut Core, s: Ptr, end: Ptr) -> f64 {
    let b = m.cstr(s).to_vec();
    let (v, used) = super::fmt::parse_double(&b);
    if !end.is_null() {
        m.st(end, s.add(used as i64));
    }
    v
}
pub fn atof(m: &mut Core, s: Ptr) -> f64 {
    strtod(m, s, Ptr::NULL)
}

pub fn abs(_m: &mut Core, x: i32) -> i32 {
    x.wrapping_abs()
}
pub fn labs(_m: &mut Core, x: i64) -> i64 {
    x.wrapping_abs()
}
pub fn llabs(_m: &mut Core, x: i64) -> i64 {
    x.wrapping_abs()
}

// ---- environment and time

pub fn getenv(m: &mut Core, name: Ptr) -> Ptr {
    use std::os::unix::ffi::OsStrExt;
    let key = m.cstr(name).to_vec();
    let val = match m.posix.env.get(&key) {
        Some(Some(v)) => Some(v.clone()),
        Some(None) => None,
        None => std::env::var_os(std::ffi::OsStr::from_bytes(&key)).map(|v| v.as_bytes().to_vec()),
    };
    let Some(bytes) = val else {
        if let Some((_, old)) = m.posix.env_ptrs.remove(&key) {
            if !old.is_null() {
                m.free(old);
            }
        }
        return Ptr::NULL;
    };
    if let Some((cached, ptr)) = m.posix.env_ptrs.get(&key) {
        if *cached == bytes && m.is_live(*ptr) {
            return *ptr;
        }
    }
    if let Some((_, old)) = m.posix.env_ptrs.remove(&key) {
        if !old.is_null() {
            m.free(old);
        }
    }
    let ptr = m.new_cstr(&bytes);
    m.posix.env_ptrs.insert(key, (bytes, ptr));
    ptr
}

pub fn time(m: &mut Core, t: Ptr) -> i64 {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
    if !t.is_null() {
        m.st(t, now);
    }
    now
}

pub fn __errno_location(m: &mut Core) -> Ptr {
    m.errno()
}

// ---- printf family

fn vformat(m: &mut Core, fmt: Ptr, ap: Ptr) -> Vec<u8> {
    let mut at: Ptr = m.ld(ap.add(8));
    let out = super::fmt::format(m, fmt, &mut at);
    m.st(ap.add(8), at);
    out
}

fn put_n(m: &mut Core, s: Ptr, n: u64, b: &[u8]) {
    if n == 0 {
        return;
    }
    let k = b.len().min(n as usize - 1);
    let mut v = b[..k].to_vec();
    v.push(0);
    m.bytes_mut(s, v.len()).copy_from_slice(&v);
}

pub fn printf(m: &mut Core, fmt: Ptr, va: Ptr) -> i32 {
    let mut at = va;
    let b = super::fmt::format(m, fmt, &mut at);
    let out = m.files.ptrs[1];
    if stream_write(m, out, &b) { b.len() as i32 } else { -1 }
}

pub fn fprintf(m: &mut Core, f: Ptr, fmt: Ptr, va: Ptr) -> i32 {
    let mut at = va;
    let b = super::fmt::format(m, fmt, &mut at);
    if stream_write(m, f, &b) { b.len() as i32 } else { -1 }
}

pub fn sprintf(m: &mut Core, s: Ptr, fmt: Ptr, va: Ptr) -> i32 {
    let mut at = va;
    let b = super::fmt::format(m, fmt, &mut at);
    put_n(m, s, b.len() as u64 + 1, &b);
    b.len() as i32
}

pub fn snprintf(m: &mut Core, s: Ptr, n: u64, fmt: Ptr, va: Ptr) -> i32 {
    let mut at = va;
    let b = super::fmt::format(m, fmt, &mut at);
    put_n(m, s, n, &b);
    b.len() as i32
}

pub fn vprintf(m: &mut Core, fmt: Ptr, ap: Ptr) -> i32 {
    let b = vformat(m, fmt, ap);
    let out = m.files.ptrs[1];
    if stream_write(m, out, &b) { b.len() as i32 } else { -1 }
}

pub fn vfprintf(m: &mut Core, f: Ptr, fmt: Ptr, ap: Ptr) -> i32 {
    let b = vformat(m, fmt, ap);
    if stream_write(m, f, &b) { b.len() as i32 } else { -1 }
}

pub fn vsnprintf(m: &mut Core, s: Ptr, n: u64, fmt: Ptr, ap: Ptr) -> i32 {
    let b = vformat(m, fmt, ap);
    put_n(m, s, n, &b);
    b.len() as i32
}

pub fn vsprintf(m: &mut Core, s: Ptr, fmt: Ptr, ap: Ptr) -> i32 {
    let b = vformat(m, fmt, ap);
    put_n(m, s, b.len() as u64 + 1, &b);
    b.len() as i32
}

// ---- the program's arguments

/// argc, argv and envp in memory, as the C program's main gets them.
pub fn args(m: &mut Core) -> (i32, Ptr, Ptr) {
    use std::os::unix::ffi::OsStrExt;
    let args: Vec<Vec<u8>> = std::env::args_os().map(|a| a.as_bytes().to_vec()).collect();
    let env: Vec<Vec<u8>> = std::env::vars_os()
        .map(|(k, v)| {
            let mut e = k.as_bytes().to_vec();
            e.push(b'=');
            e.extend_from_slice(v.as_bytes());
            e
        })
        .collect();
    let table = |m: &mut Core, items: &[Vec<u8>]| {
        let t = m.block(8 * (items.len() + 1), Kind::Global);
        for (i, a) in items.iter().enumerate() {
            let s = m.block(a.len() + 1, Kind::Global);
            m.bytes_mut(s, a.len()).copy_from_slice(a);
            m.st(t.add(8 * i as i64), s);
        }
        t
    };
    let argv = table(m, &args);
    let envp = table(m, &env);
    (args.len() as i32, argv, envp)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cs(m: &mut Core, s: &str) -> Ptr {
        let p = m.malloc(s.len() as u64 + 1);
        m.bytes_mut(p, s.len()).copy_from_slice(s.as_bytes());
        m.st(p.add(s.len() as i64), 0u8);
        p
    }

    #[test]
    fn case_insensitive_compare() {
        let mut m = Core::new(&[]);
        let (a, b, c, d) = (cs(&mut m, "Hello"), cs(&mut m, "hELLO"), cs(&mut m, "help"), cs(&mut m, "Hel"));
        assert_eq!(strcasecmp(&mut m, a, b), 0);
        assert!(strcasecmp(&mut m, a, c) < 0); // 'l' < 'p'
        assert!(strcasecmp(&mut m, c, a) > 0);
        assert!(strcasecmp(&mut m, a, d) > 0); // longer
        assert_eq!(strncasecmp(&mut m, a, c, 3), 0);
        assert!(strncasecmp(&mut m, a, c, 4) < 0);
        assert_eq!(strncasecmp(&mut m, a, c, 0), 0);
        let (e, f) = (cs(&mut m, "["), cs(&mut m, "a")); // as glibc: lowered first
        assert!(strcasecmp(&mut m, e, f) < 0);
    }
}
