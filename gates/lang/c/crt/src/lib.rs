//! crt: the runtime of oxlift's translations (docs/safe.md). A translated C
//! program keeps every object whose address it uses in its `Mem`, as
//! checked bytes (one block per allocation, local or global); a C pointer
//! is a `Ptr` into them, and a record is reached through its generated
//! view (`Record`; backlog D29). An access out of bounds, through null or
//! to a freed block panics: undefined behaviour in C is a deterministic
//! stop here, never corruption.
//!
//! Safe Rust only: the operating system through `std`, `nix` and `jiff`
//! (`posix`); what only the programs call, with `unsafe`, in `host`.

#![deny(unsafe_code)]

pub mod c;
pub mod posix;
pub mod objects;
pub use objects::{call_object, call_object_any};
// (only the programs': the safe crate is made without it, and without these
// two lines: lang/c/translate.py)
#[cfg(feature = "host")]
pub mod host;
pub mod fmt;
pub mod ops;

use std::fmt as sfmt;

/// A C pointer: block (24 bits) | generation (8) | offset (32). Block 0 is
/// null; each block has its own 4 GiB range, so alignment and the order of
/// pointers into one block are the C program's. The integer a C program
/// gets from a pointer is this value.
///
/// Order and difference read the offset as a signed 32-bit number, so a
/// pointer a few bytes before an object is below its start, as in C
/// (SQLite's `accessPayload` tests `&pBuf[-4] >= pBufStart`; S-PTRORD).
/// Every object is under 2 GiB (`MAX_OBJECT`), so an offset into one, or
/// one past its end, is never negative. Pointers into different blocks
/// order by block, then generation: deterministic, where C leaves it
/// undefined.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Default)]
#[repr(transparent)]
pub struct Ptr(pub u64);

/// The largest object crt makes (2 GiB - 1): its offsets, and the one past
/// its end, are non-negative as signed 32-bit numbers, which `Ptr`'s order
/// relies on. malloc and realloc of more return null; SQLite asks for at
/// most `SQLITE_MAX_ALLOCATION_SIZE`, 2,147,483,391 bytes.
pub const MAX_OBJECT: u64 = 0x7fff_ffff;

impl Ord for Ptr {
    #[inline(always)]
    fn cmp(&self, o: &Ptr) -> std::cmp::Ordering {
        self.ordered().cmp(&o.ordered())
    }
}

impl PartialOrd for Ptr {
    #[inline(always)]
    fn partial_cmp(&self, o: &Ptr) -> Option<std::cmp::Ordering> {
        Some(self.cmp(o))
    }
}

/// The block number of function pointers: the offset is the function's index.
const FN_BLOCK: u64 = 0xff_fffe;

/// The most blocks a memory has.
const MAX_BLOCKS: u32 = 0xf0_0000;

/// How many freed heap blocks wait before the oldest is reused (S-STALE).
/// A block's generation has 8 bits, so a pointer to a freed block is
/// taken for a live one again after 256 reuses of that block; reusing the
/// oldest of more than 4,096 freed blocks puts at least 256 x 4,097
/// (about a million) allocations between a free and the first such
/// reuse. The cost: up to 4,097 more entries in the block table (32 bytes
/// each, their data released). Locals (`alloca`) reuse their blocks at
/// once and keep the 256 limit.
const QUARANTINE: usize = 4096;

impl Ptr {
    pub const NULL: Ptr = Ptr(0);

    /// The value whose unsigned order is the pointer's: the offset's sign
    /// bit flipped (block and generation unchanged).
    #[inline(always)]
    fn ordered(self) -> u64 {
        self.0 ^ 0x8000_0000
    }

    #[inline]
    const fn new(block: u32, generation: u8, off: u32) -> Ptr {
        Ptr(((block as u64) << 40) | ((generation as u64) << 32) | off as u64)
    }

    /// Global i of the program's table (`Core::new` makes global i block
    /// 1 + i, never freed: its address is a constant).
    #[inline(always)]
    pub const fn global(i: u32) -> Ptr {
        Ptr::new(1 + i, 0, 0)
    }
    #[inline]
    pub fn block(self) -> u32 {
        (self.0 >> 40) as u32
    }
    #[inline]
    pub fn generation(self) -> u8 {
        (self.0 >> 32) as u8
    }
    #[inline]
    pub fn off(self) -> u32 {
        self.0 as u32
    }
    #[inline]
    pub fn is_null(self) -> bool {
        self.0 == 0
    }
    /// p + n bytes (the offset wraps within the block: out of range is caught
    /// at the access).
    #[inline]
    pub fn add(self, n: i64) -> Ptr {
        Ptr((self.0 & !0xffff_ffff) | (self.off() as i64).wrapping_add(n) as u32 as u64)
    }
    /// p + i elements of `size` bytes.
    #[inline]
    pub fn at(self, i: i64, size: i64) -> Ptr {
        self.add(i.wrapping_mul(size))
    }
    /// p - q in bytes. Across objects C leaves it undefined; the difference
    /// of the two addresses is deterministic, and no access is made (an
    /// access through a pointer built from it is checked like any other).
    /// SQLite computes one (sqlite3EndTable's addColOffset after a nested
    /// parse) and never uses it.
    #[inline]
    pub fn diff(self, q: Ptr) -> i64 {
        (self.ordered() as i64).wrapping_sub(q.ordered() as i64)
    }
    /// A function pointer: function `i` of the program's table.
    #[inline]
    pub const fn func(i: u32) -> Ptr {
        Ptr((FN_BLOCK << 40) | i as u64)
    }
    /// The function index of a function pointer.
    #[inline]
    pub fn func_index(self) -> Option<u32> {
        if (self.0 >> 40) == FN_BLOCK {
            Some(self.off())
        } else {
            None
        }
    }
    #[inline]
    pub fn addr(self) -> u64 {
        self.0
    }
    #[inline]
    pub fn from_addr(a: u64) -> Ptr {
        Ptr(a)
    }
}

impl sfmt::Debug for Ptr {
    fn fmt(&self, f: &mut sfmt::Formatter<'_>) -> sfmt::Result {
        if Ptr::is_null(*self) {
            write!(f, "NULL")
        } else {
            write!(f, "#{}:{}+{}", self.block(), self.generation(), self.off())
        }
    }
}

/// What a block holds (for messages and for free's checks).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Heap,
    Stack,
    Global,
    File,
    /// an emulated memory map (mmap)
    Map,
}

struct Block {
    data: Vec<u8>,
    generation: u8,
    live: bool,
    kind: Kind,
    /// the access check in one compare: generation | TAG_DEAD == the
    /// pointer's generation
    rtag: u16,
}

const _: () = assert!(std::mem::size_of::<Block>() == 32);

const TAG_DEAD: u16 = 0x100;

impl Block {
    #[inline]
    fn retag(&mut self) {
        self.rtag = self.generation as u16 | if self.live { 0 } else { TAG_DEAD };
    }
}

/// A value that lives in memory as little-endian bytes.
pub trait Scalar: Copy {
    const SIZE: usize;
    fn read(b: &[u8]) -> Self;
    fn write(self, b: &mut [u8]);
}

macro_rules! scalar {
    ($($t:ty),*) => {$(
        impl Scalar for $t {
            const SIZE: usize = std::mem::size_of::<$t>();
            #[inline(always)]
            fn read(b: &[u8]) -> Self {
                <$t>::from_le_bytes(b[..Self::SIZE].try_into().unwrap())
            }
            #[inline(always)]
            fn write(self, b: &mut [u8]) {
                b[..Self::SIZE].copy_from_slice(&self.to_le_bytes());
            }
        }
    )*};
}
scalar!(u8, i8, u16, i16, u32, i32, u64, i64, u128, i128, f32, f64);

impl Scalar for bool {
    const SIZE: usize = 1;
    fn read(b: &[u8]) -> Self {
        b[0] != 0
    }
    fn write(self, b: &mut [u8]) {
        b[0] = self as u8;
    }
}

impl Scalar for Ptr {
    const SIZE: usize = 8;
    #[inline(always)]
    fn read(b: &[u8]) -> Self {
        Ptr(u64::read(b))
    }
    #[inline(always)]
    fn write(self, b: &mut [u8]) {
        self.0.write(b)
    }
}

/// A record of the program: its size and its views (generated; backlog
/// D29: records are named views over C's bytes). A view holds the
/// record's bytes, as far as its block has them (C allocates a record
/// shorter than its type, SQLite's reduced Expr: the fields it reaches
/// are there; a field past them fails).
pub trait Record {
    const SIZE: usize;
    type View<'a>;
    type ViewMut<'a>;
    fn view(b: &[u8]) -> Self::View<'_>;
    fn view_mut(b: &mut [u8]) -> Self::ViewMut<'_>;
}

/// Where a C pointer parameter that is only used as a place points
/// (backlog R-PLACE): checked memory (`Ptr`, the C library's and the heap's
/// objects), a Rust local (`&mut T`), or a local read as another scalar of
/// its size (`Pun`). A translated function generic over it is compiled once
/// per kind its callers pass (monomorphized: no run-time cost); a NULL is
/// `Ptr::NULL`.
pub trait Place<T> {
    type Re<'a>: Place<T>
    where
        Self: 'a;
    fn get(&self, m: &Core) -> T;
    fn set(&mut self, m: &mut Core, v: T);
    fn is_null(&self) -> bool;
    /// The place lent on to a callee (a reborrow; a `Ptr` is copied).
    fn re(&mut self) -> Self::Re<'_>;
}

impl<T: Scalar> Place<T> for Ptr {
    type Re<'a> = Ptr;
    #[inline(always)]
    fn get(&self, m: &Core) -> T {
        m.ld(*self)
    }
    #[inline(always)]
    fn set(&mut self, m: &mut Core, v: T) {
        m.st(*self, v)
    }
    #[inline(always)]
    fn is_null(&self) -> bool {
        Ptr::is_null(*self)
    }
    #[inline(always)]
    fn re(&mut self) -> Ptr {
        *self
    }
}

impl<'b, T: Copy> Place<T> for &'b mut T {
    type Re<'a>
        = &'a mut T
    where
        Self: 'a;
    #[inline(always)]
    fn get(&self, _m: &Core) -> T {
        **self
    }
    #[inline(always)]
    fn set(&mut self, _m: &mut Core, v: T) {
        **self = v
    }
    #[inline(always)]
    fn is_null(&self) -> bool {
        false
    }
    #[inline(always)]
    fn re(&mut self) -> &mut T {
        &mut **self
    }
}

/// A local of scalar type A lent where C passes `(B *)&a` (B the same size):
/// its bytes read and written as a B, as C sees them.
pub struct Pun<'b, A, B>(&'b mut A, std::marker::PhantomData<B>);

#[inline(always)]
pub fn pun_mut<A, B>(a: &mut A) -> Pun<'_, A, B> {
    Pun(a, std::marker::PhantomData)
}

impl<'b, A: Scalar, B: Scalar> Place<B> for Pun<'b, A, B> {
    type Re<'a>
        = Pun<'a, A, B>
    where
        Self: 'a;
    #[inline(always)]
    fn get(&self, _m: &Core) -> B {
        pun(*self.0)
    }
    #[inline(always)]
    fn set(&mut self, _m: &mut Core, v: B) {
        *self.0 = pun(v)
    }
    #[inline(always)]
    fn is_null(&self) -> bool {
        false
    }
    #[inline(always)]
    fn re(&mut self) -> Pun<'_, A, B> {
        Pun(&mut *self.0, std::marker::PhantomData)
    }
}

/// A record parameter used only as a place: its bytes, where its views and
/// whole copies read and write them (checked memory, or a record local's
/// `[u8; N]`). n is the record's size.
pub trait Bytes {
    type Re<'a>: Bytes
    where
        Self: 'a;
    fn bytes<'a>(&'a self, m: &'a Core, n: usize) -> &'a [u8];
    fn bytes_mut<'a>(&'a mut self, m: &'a mut Core, n: usize) -> &'a mut [u8];
    fn is_null(&self) -> bool;
    fn re(&mut self) -> Self::Re<'_>;
}

impl Bytes for Ptr {
    type Re<'a> = Ptr;
    #[inline(always)]
    fn bytes<'a>(&'a self, m: &'a Core, n: usize) -> &'a [u8] {
        m.bytes(*self, m.rec_len(*self, n))
    }
    #[inline(always)]
    fn bytes_mut<'a>(&'a mut self, m: &'a mut Core, n: usize) -> &'a mut [u8] {
        let k = m.rec_len(*self, n);
        m.bytes_mut(*self, k)
    }
    #[inline(always)]
    fn is_null(&self) -> bool {
        Ptr::is_null(*self)
    }
    #[inline(always)]
    fn re(&mut self) -> Ptr {
        *self
    }
}

impl<'b, const N: usize> Bytes for &'b mut [u8; N] {
    type Re<'a>
        = &'a mut [u8; N]
    where
        Self: 'a;
    #[inline(always)]
    fn bytes<'a>(&'a self, _m: &'a Core, _n: usize) -> &'a [u8] {
        &self[..]
    }
    #[inline(always)]
    fn bytes_mut<'a>(&'a mut self, _m: &'a mut Core, _n: usize) -> &'a mut [u8] {
        &mut self[..]
    }
    #[inline(always)]
    fn is_null(&self) -> bool {
        false
    }
    #[inline(always)]
    fn re(&mut self) -> &mut [u8; N] {
        &mut **self
    }
}

/// One scalar's bytes read as another's of the same size (C's `*(T *)&x`,
/// `memcpy(&y, &x, sizeof y)`): exactly the bytes C sees (backlog R-LOCAL2).
#[inline(always)]
pub fn pun<A: Scalar, B: Scalar>(a: A) -> B {
    let mut b = [0u8; 16];
    a.write(&mut b);
    B::read(&b)
}

/// A scalar's N bytes (N its size).
#[inline(always)]
pub fn to_bytes<A: Scalar, const N: usize>(a: A) -> [u8; N] {
    let mut b = [0u8; N];
    a.write(&mut b);
    b
}

/// A scalar from bytes.
#[inline(always)]
pub fn from_bytes<B: Scalar>(b: &[u8]) -> B {
    B::read(b)
}

/// A field of a view: the T at offset o of its record's bytes.
#[inline(always)]
pub fn get<T: Scalar>(b: &[u8], o: usize) -> T {
    match b.get(o..o + T::SIZE) {
        Some(f) => T::read(f),
        None => field_fail(b.len(), o, T::SIZE),
    }
}

#[inline(always)]
pub fn set<T: Scalar>(b: &mut [u8], o: usize, v: T) {
    let n = b.len();
    match b.get_mut(o..o + T::SIZE) {
        Some(f) => v.write(f),
        None => field_fail(n, o, T::SIZE),
    }
}

/// A bit-field of a view: `size` bits from bit `at` of the unit of `w`
/// bits at offset o (little-endian), sign-extended when `signed`.
#[inline(always)]
pub fn get_bits(b: &[u8], o: usize, w: u32, at: u32, size: u32, signed: bool) -> i128 {
    let n = w.div_ceil(8) as usize;
    let Some(u) = b.get(o..o + n) else { field_fail(b.len(), o, n) };
    let mut v = 0u128;
    for (i, x) in u.iter().enumerate() {
        v |= (*x as u128) << (8 * i);
    }
    let v = v << (128 - at - size);
    if signed { (v as i128) >> (128 - size) } else { (v >> (128 - size)) as i128 }
}

#[inline(always)]
pub fn set_bits(b: &mut [u8], o: usize, w: u32, at: u32, size: u32, _signed: bool, v: i128) {
    let n = w.div_ceil(8) as usize;
    let have = b.len();
    let Some(u) = b.get_mut(o..o + n) else { field_fail(have, o, n) };
    let mut cur = 0u128;
    for (i, x) in u.iter().enumerate() {
        cur |= (*x as u128) << (8 * i);
    }
    let mask = if size == 128 { !0u128 } else { ((1u128 << size) - 1) << at };
    let nw = (cur & !mask) | (((v as u128) << at) & mask);
    for (i, x) in u.iter_mut().enumerate() {
        *x = (nw >> (8 * i)) as u8;
    }
}

#[cold]
#[inline(never)]
fn field_fail(have: usize, o: usize, n: usize) -> ! {
    panic!("a field of {n} bytes at offset {o} of a record: past the end of its object ({have} bytes of it there)")
}

/// A global's definition: its size, initial bytes (shorter: zeros after)
/// and the addresses written into it at start.
pub struct Global {
    pub size: u32,
    pub init: &'static [u8],
    pub relocs: &'static [Reloc],
}

/// At `off` in a global: the address of another global or a function, plus
/// `add` bytes.
pub struct Reloc {
    pub off: u32,
    pub to: Target,
    pub add: i64,
}

pub enum Target {
    Global(u32),
    Func(u32),
}

/// A variadic argument as the caller passes it (C's promotions done).
#[derive(Clone, Debug)]
pub enum Va {
    I(i64),
    U(u64),
    F(f64),
    P(Ptr),
    /// a record passed by value: its bytes
    R(Vec<u8>),
}

/// The checked memory and the C library's state.
pub struct Core {
    id: u64,
    blocks: Vec<Block>,
    /// freed heap blocks, oldest first: reused only while more than
    /// `QUARANTINE` others wait (S-STALE)
    free: std::collections::VecDeque<u32>,
    /// the frame's locals: their blocks (byte or typed)
    stack: Vec<(u32, u32)>,
    /// dead stack blocks keeping their buffers
    stack_free: Vec<u32>,
    globals: Vec<Ptr>,
    pub(crate) errno: Ptr,
    pub(crate) files: c::Files,
    /// bytes allocated by malloc/realloc and not freed (for statistics)
    pub heap_bytes: usize,
    pub(crate) posix: posix::State,
    /// a counted run (cir-rust --count-locals): how often each
    /// address-taken local is made, by its id in the locals report
    pub(crate) local_counts: Vec<u64>,
}

static NEXT_CORE_ID: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

/// Calls into the translated program through a function pointer.
pub struct Hooks {
    /// int (*)(const void *, const void *): f, a, b
    pub cmp: Option<fn(&mut Mem, Ptr, Ptr, Ptr) -> i32>,
    /// void (*)(void)
    pub void0: Option<fn(&mut Mem, Ptr)>,
    /// void *(*)(void *)
    pub thread: Option<fn(&mut Mem, Ptr, Ptr) -> Ptr>,
}

impl Default for Hooks {
    fn default() -> Self {
        Hooks { cmp: None, void0: None, thread: None }
    }
}

/// The program's memory: the checked memory and C library state (Core,
/// which it derefs to) and the program's callbacks.
pub struct Mem {
    pub core: Core,
    /// the program's dispatch functions, for C library functions that call
    /// back (qsort, atexit, pthread_create); set by the translated main
    pub hooks: Hooks,
    /// Rust objects the program holds as pointers: closures, values
    pub objects: objects::Objects,
}

impl std::ops::Deref for Mem {
    type Target = Core;
    #[inline(always)]
    fn deref(&self) -> &Core {
        &self.core
    }
}

impl std::ops::DerefMut for Mem {
    #[inline(always)]
    fn deref_mut(&mut self) -> &mut Core {
        &mut self.core
    }
}

impl Core {
    /// No blocks, no C library state (Mem::empty).
    fn empty() -> Core {
        Core {
            id: 0,
            blocks: Vec::new(),
            free: std::collections::VecDeque::new(),
            stack: Vec::new(),
            stack_free: Vec::new(),
            globals: Vec::new(),
            errno: Ptr::NULL,
            files: c::Files::default(),
            heap_bytes: 0,
            posix: posix::State::default(),
            local_counts: Vec::new(),
        }
    }

    /// A memory with the program's globals, in table order (global i is
    /// `g(i)`).
    pub fn new(globals: &[Global]) -> Core {
        let mut m = Core {
            id: NEXT_CORE_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
            blocks: vec![Block { data: Vec::new(), generation: 0, live: false, kind: Kind::Global, rtag: TAG_DEAD }],
            free: std::collections::VecDeque::new(),
            stack: Vec::new(),
            stack_free: Vec::new(),
            globals: Vec::new(),
            errno: Ptr::NULL,
            files: c::Files::default(),
            heap_bytes: 0,
            posix: posix::State::default(),
            local_counts: Vec::new(),
        };
        for g in globals {
            let p = m.block(g.size as usize, Kind::Global);
            let n = g.init.len().min(g.size as usize);
            m.bytes_mut(p, n).copy_from_slice(&g.init[..n]);
            debug_assert_eq!(p, Ptr::global(m.globals.len() as u32));
            m.globals.push(p);
        }
        for (i, g) in globals.iter().enumerate() {
            for r in g.relocs {
                let to = match r.to {
                    Target::Global(j) => m.globals[j as usize],
                    Target::Func(f) => Ptr::func(f),
                }
                .add(r.add);
                let at = m.globals[i].add(r.off as i64);
                m.st(at, to);
            }
        }
        m.errno = m.block(4, Kind::Global);
        c::init(&mut m);
        m
    }

    /// Unique non-zero instance id (`0` for `Mem::empty`).
    #[inline(always)]
    pub fn id(&self) -> u64 {
        self.id
    }

    /// Global `i` of the table (= Ptr::global(i)).
    #[inline]
    pub fn g(&self, i: u32) -> Ptr {
        self.globals[i as usize]
    }

    #[inline]
    pub fn is_live(&self, p: Ptr) -> bool {
        !p.is_null()
            && self
                .blocks
                .get(p.block() as usize)
                .is_some_and(|b| b.rtag == p.generation() as u16)
    }

    #[inline]
    pub(crate) fn try_block(&mut self, n: usize, kind: Kind) -> Ptr {
        if n as u64 > MAX_OBJECT {
            return Ptr::NULL;
        }
        let i = self.blocks.len() as u32;
        if self.free.len() > QUARANTINE || i >= MAX_BLOCKS {
            if let Some(i) = self.free.pop_front() {
                return self.reuse(i, n, kind);
            }
        }
        if i >= MAX_BLOCKS {
            return Ptr::NULL;
        }
        let mut data = Vec::new();
        if data.try_reserve_exact(n).is_err() {
            return Ptr::NULL;
        }
        data.resize(n, 0);
        self.blocks.push(Block { data, generation: 0, live: true, kind, rtag: 0 });
        Ptr::new(i, 0, 0)
    }

    /// Freed block `i` live again, at its next generation.
    #[inline]
    fn reuse(&mut self, i: u32, n: usize, kind: Kind) -> Ptr {
        let b = &mut self.blocks[i as usize];
        if b.data.try_reserve_exact(n).is_err() {
            self.free.push_front(i);
            return Ptr::NULL;
        }
        b.generation = b.generation.wrapping_add(1);
        b.live = true;
        b.retag();
        b.kind = kind;
        b.data.clear();
        b.data.resize(n, 0);
        Ptr::new(i, b.generation, 0)
    }

    #[inline]
    fn block(&mut self, n: usize, kind: Kind) -> Ptr {
        let p = self.try_block(n, kind);
        if p.is_null() {
            self.out_of_blocks();
        }
        p
    }

    #[inline]
    pub(crate) fn release(&mut self, i: u32) {
        trace_block(i, self.blocks[i as usize].generation);
        remember_release(i);
        let b = &mut self.blocks[i as usize];
        b.live = false;
        b.retag();
        b.data = Vec::new();
        self.free.push_back(i);
    }


    #[inline]
    fn live(&self, p: Ptr, what: &str) -> &Block {
        if p.is_null() {
            panic!("{what} through a null pointer");
        }
        match self.blocks.get(p.block() as usize) {
            Some(b) if b.live && b.generation == p.generation() => b,
            Some(_) => panic!("{what} through a dangling pointer {p:?}{}", released_by(p.block())),
            None => panic!("{what} through an invalid pointer {p:?}"),
        }
    }

    /// The n bytes at p (the checks inline; their failure is `fail`).
    #[inline(always)]
    pub fn bytes(&self, p: Ptr, n: usize) -> &[u8] {
        if let Some(b) = self.blocks.get(p.block() as usize) {
            if b.rtag == p.generation() as u16 {
                let o = p.off() as usize;
                if let Some(end) = o.checked_add(n) {
                    if let Some(s) = b.data.get(o..end) {
                        return s;
                    }
                }
            }
        }
        self.fail(p, n, "read")
    }

    #[inline(always)]
    pub fn bytes_mut(&mut self, p: Ptr, n: usize) -> &mut [u8] {
        let (i, o) = (p.block() as usize, p.off() as usize);
        let ok = match self.blocks.get(i) {
            Some(b) => b.rtag == p.generation() as u16 && o.checked_add(n).is_some_and(|end| end <= b.data.len()),
            None => false,
        };
        if !ok {
            self.fail(p, n, "write");
        }
        &mut self.blocks[i].data[o..o + n]
    }

    /// The block numbers are all used: what holds them.
    #[cold]
    #[inline(never)]
    fn out_of_blocks(&self) -> ! {
        let mut by: std::collections::BTreeMap<String, usize> = Default::default();
        for b in self.blocks.iter().filter(|b| b.live) {
            let k = format!("{:?}", b.kind);
            *by.entry(k).or_default() += 1;
        }
        let mut v: Vec<_> = by.into_iter().collect();
        v.sort_by(|a, b| b.1.cmp(&a.1));
        let dead = self.blocks.iter().filter(|b| !b.live).count();
        panic!(
            "out of memory blocks: live {:?}; dead {dead}, of them free {} and stack_free {}",
            &v[..v.len().min(8)],
            self.free.len(),
            self.stack_free.len()
        )
    }

    /// Why an access failed (a panic: undefined behaviour in C).
    #[cold]
    #[inline(never)]
    fn fail(&self, p: Ptr, n: usize, what: &str) -> ! {
        let b = self.live(p, what);
        panic!("{what} of {n} bytes at {p:?}: past the end of a {} byte object", b.data.len())
    }

    /// How many of a record's n bytes at p its block has (n, or fewer
    /// where the object is shorter than its record; at least one, so a
    /// pointer past its object fails where it is used).
    #[inline(always)]
    pub fn rec_len(&self, p: Ptr, n: usize) -> usize {
        match self.blocks.get(p.block() as usize) {
            Some(b) if b.rtag == p.generation() as u16 => n.min(b.data.len().saturating_sub(p.off() as usize)).max(1),
            _ => n,
        }
    }

    /// The bytes from p to the end of its object.
    #[inline]
    pub fn rest(&self, p: Ptr) -> &[u8] {
        let b = self.live(p, "read");
        match b.data.get(p.off() as usize..) {
            Some(s) => s,
            None => panic!("read at {p:?}: past the end of a {} byte object", b.data.len()),
        }
    }

    /// The size of p's object (from its start).
    pub fn size_of(&self, p: Ptr) -> usize {
        self.live(p, "size").data.len()
    }

    /// Load a value.
    #[inline]
    pub fn ld<T: Scalar>(&self, p: Ptr) -> T {
        T::read(self.bytes(p, T::SIZE))
    }

    /// Store a value.
    #[inline]
    pub fn st<T: Scalar>(&mut self, p: Ptr, v: T) {
        v.write(self.bytes_mut(p, T::SIZE))
    }

    /// A record (or any N bytes) by value.
    #[inline]
    pub fn ld_rec<const N: usize>(&self, p: Ptr) -> [u8; N] {
        self.bytes(p, N).try_into().unwrap()
    }

    #[inline]
    pub fn st_rec<const N: usize>(&mut self, p: Ptr, v: &[u8; N]) {
        self.bytes_mut(p, N).copy_from_slice(v)
    }

    // ---- the heap

    pub fn malloc(&mut self, n: u64) -> Ptr {
        if n > MAX_OBJECT {
            return Ptr::NULL;
        }
        let p = self.try_block(n as usize, Kind::Heap);
        if !p.is_null() {
            self.heap_bytes += n as usize;
        }
        p
    }

    pub fn calloc(&mut self, n: u64, size: u64) -> Ptr {
        match n.checked_mul(size) {
            Some(t) => self.malloc(t),
            None => Ptr::NULL,
        }
    }

    pub fn free(&mut self, p: Ptr) {
        if p.is_null() {
            return;
        }
        let b = self.live(p, "free");
        if b.kind != Kind::Heap || p.off() != 0 {
            panic!("free of {p:?}: not a block malloc returned");
        }
        self.heap_bytes -= b.data.len();
        self.release(p.block());
    }

    pub fn realloc(&mut self, p: Ptr, n: u64) -> Ptr {
        if p.is_null() {
            return self.malloc(n);
        }
        if n > MAX_OBJECT {
            return Ptr::NULL;
        }
        let b = self.live(p, "realloc");
        if b.kind != Kind::Heap || p.off() != 0 {
            panic!("realloc of {p:?}: not a block malloc returned");
        }
        let old = b.data.len();
        let i = p.block() as usize;
        let new_len = n as usize;
        let d = &mut self.blocks[i].data;
        if new_len > d.len() && d.try_reserve_exact(new_len - d.len()).is_err() {
            return Ptr::NULL;
        }
        d.resize(new_len, 0);
        self.heap_bytes = self.heap_bytes + new_len - old;
        p
    }

    // ---- the stack

    /// A local in memory, freed when the enclosing `framed` returns. A
    /// stack block keeps its buffer when it dies (a small one): the next
    /// call's locals reuse it without allocating.
    #[inline]
    pub fn alloca(&mut self, n: u64) -> Ptr {
        if n > MAX_OBJECT {
            panic!("a local of {n} bytes: over crt's object limit of 2 GiB");
        }
        let p = match self.stack_free.pop() {
            Some(i) => {
                let b = &mut self.blocks[i as usize];
                b.generation = b.generation.wrapping_add(1);
                b.live = true;
                b.retag();
                b.data.clear();
                b.data.resize(n as usize, 0);
                Ptr::new(i, b.generation, 0)
            }
            None => self.block(n as usize, Kind::Stack),
        };
        self.stack.push((p.block(), 0));
        p
    }

    /// `alloca` of address-taken local `id` in a counted run (cir-rust
    /// --count-locals; written to CRT_COUNT_LOCALS at exit).
    pub fn alloca_counted(&mut self, n: u64, id: u32) -> Ptr {
        let i = id as usize;
        if self.local_counts.len() <= i {
            self.local_counts.resize(i + 1, 0);
        }
        self.local_counts[i] += 1;
        self.alloca(n)
    }

    /// The counts of a counted run, "id count" lines, to CRT_COUNT_LOCALS.
    pub(crate) fn write_local_counts(&self) {
        if let Some(path) = std::env::var_os("CRT_COUNT_LOCALS") {
            let mut s = String::new();
            for (i, n) in self.local_counts.iter().enumerate() {
                if *n > 0 {
                    s += &format!("{i} {n}\n");
                }
            }
            let _ = std::fs::write(path, s);
        }
    }

    /// A local's end (a frame or a stack mark).
    #[inline]
    fn pop_local(&mut self, (b, _): (u32, u32)) {
        self.release_stack(b);
    }

    #[inline]
    fn release_stack(&mut self, i: u32) {
        let b = &mut self.blocks[i as usize];
        b.live = false;
        b.retag();
        if b.data.capacity() > 1024 {
            b.data = Vec::new();
        }
        self.stack_free.push(i);
    }

    /// stacksave: the stack's height (as a pointer-sized value).
    pub fn stack_mark(&mut self) -> Ptr {
        Ptr::from_addr(self.stack.len() as u64)
    }

    /// stackrestore: frees what was allocated since the mark (a
    /// variable-length array's scope ends).
    pub fn stack_release(&mut self, mark: Ptr) {
        while self.stack.len() as u64 > mark.addr() {
            let e = self.stack.pop().unwrap();
            self.pop_local(e);
        }
    }

    /// The locals above `mark` end (a frame's end).
    #[inline]
    fn pop_to(&mut self, mark: usize) {
        while self.stack.len() > mark {
            let e = self.stack.pop().unwrap();
            self.pop_local(e);
        }
    }

    // ---- C variadics

    /// The variadic arguments of a call, in a stack block: 8 bytes each (a
    /// record: its bytes, rounded up to 8).
    pub fn va(&mut self, args: &[Va]) -> Ptr {
        let n: usize = args.iter().map(|a| if let Va::R(b) = a { b.len().div_ceil(8) * 8 } else { 8 }).sum();
        let p = self.alloca(n.max(8) as u64);
        self.va_into(p, args);
        p
    }

    fn va_into(&mut self, p: Ptr, args: &[Va]) {
        let mut at = p;
        for a in args {
            match a {
                Va::I(v) => self.st(at, *v),
                Va::U(v) => self.st(at, *v),
                Va::F(v) => self.st(at, *v),
                Va::P(v) => self.st(at, *v),
                Va::R(b) => {
                    self.bytes_mut(at, b.len()).copy_from_slice(b);
                    at = at.add((b.len().div_ceil(8) * 8) as i64);
                    continue;
                }
            }
            at = at.add(8);
        }
    }

    /// va_start: the va_list object at ap (x86-64's: gp_offset, fp_offset,
    /// overflow_arg_area, reg_save_area) reads the arguments at args. The
    /// register areas are marked used, so ClangIR's expanded va_arg and this
    /// one both read every argument from the overflow area, 8 bytes each.
    pub fn va_start(&mut self, ap: Ptr, args: Ptr) {
        self.st(ap, 48u32);
        self.st(ap.add(4), 304u32);
        self.st(ap.add(8), args);
        self.st(ap.add(16), Ptr::NULL);
    }

    /// va_arg: the next argument, read as T (records: `va_arg_rec`).
    pub fn va_arg<T: Scalar>(&mut self, ap: Ptr) -> T {
        let at: Ptr = self.ld(ap.add(8));
        let v = self.ld::<T>(at);
        self.st(ap.add(8), at.add(8));
        v
    }

    pub fn va_arg_rec<const N: usize>(&mut self, ap: Ptr) -> [u8; N] {
        let at: Ptr = self.ld(ap.add(8));
        let v = self.ld_rec::<N>(at);
        self.st(ap.add(8), at.add((N.div_ceil(8) * 8) as i64));
        v
    }

    pub fn va_copy(&mut self, to: Ptr, from: Ptr) {
        let v = self.ld_rec::<24>(from);
        self.st_rec(to, &v);
    }

    /// The `bits` bits of a bit-field's storage at p (little-endian).
    #[inline]
    pub fn ld_bits(&self, p: Ptr, bits: u32) -> u128 {
        let n = bits.div_ceil(8) as usize;
        let mut v = 0u128;
        for (i, b) in self.bytes(p, n).iter().enumerate() {
            v |= (*b as u128) << (8 * i);
        }
        v
    }

    #[inline]
    pub fn st_bits(&mut self, p: Ptr, bits: u32, v: u128) {
        let n = bits.div_ceil(8) as usize;
        for (i, b) in self.bytes_mut(p, n).iter_mut().enumerate() {
            *b = (v >> (8 * i)) as u8;
        }
    }

    // ---- bytes

    #[inline]
    pub fn memcpy(&mut self, d: Ptr, s: Ptr, n: u64) -> Ptr {
        if n == 0 {
            return d;
        }
        let n = n as usize;
        // both checked first (bounds, liveness), then copied in place
        self.bytes(s, n);
        self.bytes_mut(d, n);
        let (bs, bd) = (s.block() as usize, d.block() as usize);
        let (os, od) = (s.off() as usize, d.off() as usize);
        if bs == bd {
            self.blocks[bs].data.copy_within(os..os + n, od);
        } else if bs < bd {
            let (lo, hi) = self.blocks.split_at_mut(bd);
            hi[0].data[od..od + n].copy_from_slice(&lo[bs].data[os..os + n]);
        } else {
            let (lo, hi) = self.blocks.split_at_mut(bs);
            lo[bd].data[od..od + n].copy_from_slice(&hi[0].data[os..os + n]);
        }
        d
    }

    #[inline]
    pub fn memset(&mut self, d: Ptr, c: i32, n: u64) -> Ptr {
        if n == 0 {
            return d;
        }
        self.bytes_mut(d, n as usize).fill(c as u8);
        d
    }

    /// The C string at p, without its NUL.
    pub fn cstr(&self, p: Ptr) -> &[u8] {
        let r = self.rest(p);
        match r.iter().position(|&c| c == 0) {
            Some(n) => &r[..n],
            None => panic!("C string at {p:?} has no NUL in its object"),
        }
    }

    /// The C string at p, with its NUL (the safe API's borrowed text).
    pub fn c_str(&self, p: Ptr) -> &std::ffi::CStr {
        let n = self.cstr(p).len();
        match std::ffi::CStr::from_bytes_with_nul(self.bytes(p, n + 1)) {
            Ok(c) => c,
            Err(_) => unreachable!(),
        }
    }

    fn cstr16_with(&self, p: Ptr, decode: fn([u8; 2]) -> u16) -> Vec<u16> {
        let r = self.rest(p);
        let mut out = Vec::new();
        for c in r.chunks_exact(2) {
            let u = decode([c[0], c[1]]);
            if u == 0 {
                return out;
            }
            out.push(u);
        }
        panic!("UTF-16 string at {p:?} has no 0 in its object")
    }

    /// The UTF-16 string at p (native byte order), without its 0.
    pub fn cstr16(&self, p: Ptr) -> Vec<u16> {
        self.cstr16_with(p, u16::from_ne_bytes)
    }

    /// The UTF-16LE string at p, without its 0.
    pub fn cstr16_le(&self, p: Ptr) -> Vec<u16> {
        self.cstr16_with(p, u16::from_le_bytes)
    }

    /// The UTF-16BE string at p, without its 0.
    pub fn cstr16_be(&self, p: Ptr) -> Vec<u16> {
        self.cstr16_with(p, u16::from_be_bytes)
    }

    /// A new heap block holding s's bytes (the safe API's copies in).
    pub fn new_bytes(&mut self, s: &[u8]) -> Ptr {
        let p = self.malloc(s.len() as u64);
        if !s.is_empty() {
            self.bytes_mut(p, s.len()).copy_from_slice(s);
        }
        p
    }

    /// A new heap C string with s's bytes and a NUL.
    pub fn new_cstr(&mut self, s: &[u8]) -> Ptr {
        let p = self.malloc(s.len() as u64 + 1);
        self.bytes_mut(p, s.len()).copy_from_slice(s);
        p
    }

    /// Memory statistics (CRT_STATS=1 prints them at exit): blocks by kind,
    /// live ones and their bytes, and bytes held by buffers.
    pub fn stats(&self) -> String {
        let mut by: std::collections::BTreeMap<String, (usize, usize, usize)> = Default::default();
        for b in &self.blocks {
            let e = by.entry(format!("{:?}", b.kind)).or_default();
            e.0 += 1;
            if b.live {
                e.1 += 1;
                e.2 += b.data.len();
            }
        }
        let cap: usize = self.blocks.iter().map(|b| b.data.capacity()).sum();
        format!("crt: {} blocks, {} free, {} bytes held; {by:?}", self.blocks.len(), self.free.len(), cap)
    }

    /// errno's address.
    pub fn errno(&self) -> Ptr {
        self.errno
    }

    pub fn set_errno(&mut self, e: i32) {
        let p = self.errno;
        self.st(p, e);
    }

    /// Memory barrier (an instance's memory is its own: no other process
    /// maps it, backlog D50).
    #[inline]
    pub fn fence(&mut self, ord: std::sync::atomic::Ordering) {
        std::sync::atomic::fence(ord);
    }
}

/// A member of a record value (its bytes): a scalar at off.
pub fn rec_ld<T: Scalar>(b: &[u8], off: usize) -> T {
    T::read(&b[off..])
}

/// An array member of a record value (an array of scalars at off).
pub fn rec_ld_arr<T: Scalar, const N: usize>(b: &[u8], off: usize) -> [T; N] {
    std::array::from_fn(|i| T::read(&b[off + i * T::SIZE..]))
}

/// Sets an array member of a record value.
pub fn rec_st_arr<T: Scalar, const N: usize>(b: &mut [u8], off: usize, v: &[T; N]) {
    for (i, x) in v.iter().enumerate() {
        x.write(&mut b[off + i * T::SIZE..]);
    }
}

/// A member of a record value that is itself bytes.
/// UTF-16 text as the bytes of a C string of it (native byte order, a 0
/// after it): what the library reads where it takes `const void *` text.
pub fn utf16_nul(s: &[u16]) -> Vec<u8> {
    s.iter().chain(std::iter::once(&0u16)).flat_map(|c| c.to_ne_bytes()).collect()
}

pub fn rec_bytes<const N: usize>(b: &[u8], off: usize) -> [u8; N] {
    b[off..off + N].try_into().unwrap()
}

/// Sets a member of a record value (a scalar, or bytes: `RecMember`).
pub fn rec_st<T: RecMember>(b: &mut [u8], off: usize, v: T) {
    v.put(&mut b[off..]);
}

pub trait RecMember {
    fn put(self, b: &mut [u8]);
}
impl<T: Scalar> RecMember for T {
    fn put(self, b: &mut [u8]) {
        self.write(b)
    }
}
impl<const N: usize> RecMember for [u8; N] {
    fn put(self, b: &mut [u8]) {
        b[..N].copy_from_slice(&self)
    }
}

impl Mem {
    /// A memory with the program's globals, in table order (global i is
    /// `g(i)`).
    pub fn new(globals: &[Global]) -> Self {
        Mem { core: Core::new(globals), hooks: Hooks::default(), objects: Default::default() }
    }

    /// A memory with nothing in it (no blocks: any access panics): what a
    /// memory leaves behind while it is lent by value (`std::mem::replace`),
    /// as while a closure the library calls has it.
    pub fn empty() -> Self {
        Mem { core: Core::empty(), hooks: Hooks::default(), objects: Default::default() }
    }

    /// Runs a function body whose locals live in memory: they are freed on
    /// every return from it (including panics via Drop guard).
    #[inline]
    pub fn framed<R>(&mut self, body: impl FnOnce(&mut Self) -> R) -> R {
        struct Guard<'a>(&'a mut Mem, usize);
        impl Drop for Guard<'_> {
            #[inline]
            fn drop(&mut self) {
                self.0.core.pop_to(self.1);
            }
        }
        let g = Guard(self, self.core.stack.len());
        body(g.0)
    }

    /// A record's view at p, to read its fields (D29).
    #[inline(always)]
    pub fn view<R: Record>(&mut self, p: Ptr) -> R::View<'_> {
        let n = self.core.rec_len(p, R::SIZE);
        R::view(self.core.bytes(p, n))
    }

    /// A record's view at p, to write its fields.
    #[inline(always)]
    pub fn view_mut<R: Record>(&mut self, p: Ptr) -> R::ViewMut<'_> {
        let n = self.core.rec_len(p, R::SIZE);
        R::view_mut(self.core.bytes_mut(p, n))
    }
}

/// CRT_TRACE_BLOCK=N (a debugging aid): where block N is released, with a
/// backtrace.
#[inline]
fn trace_block(i: u32, g: u8) {
    static N: std::sync::OnceLock<Option<u32>> = std::sync::OnceLock::new();
    if *N.get_or_init(|| std::env::var("CRT_TRACE_BLOCK").ok().and_then(|v| v.parse().ok())) == Some(i) {
        eprintln!("crt trace block {i}: released (generation {g})\n{}", std::backtrace::Backtrace::force_capture());
    }
}

/// CRT_TRACE_RELEASE=1 (a debugging aid): every block's last release is
/// remembered, and a dangling access says where it was.
fn releases() -> Option<&'static std::sync::Mutex<std::collections::HashMap<u32, String>>> {
    static R: std::sync::OnceLock<Option<std::sync::Mutex<std::collections::HashMap<u32, String>>>> = std::sync::OnceLock::new();
    R.get_or_init(|| std::env::var_os("CRT_TRACE_RELEASE").map(|_| Default::default())).as_ref()
}

#[inline]
fn remember_release(i: u32) {
    if let Some(r) = releases() {
        r.lock().unwrap().insert(i, std::backtrace::Backtrace::force_capture().to_string());
    }
}

fn released_by(i: u32) -> String {
    releases().and_then(|r| r.lock().unwrap().get(&i).cloned()).map(|b| format!("; released at\n{b}")).unwrap_or_default()
}

/// Calling a function pointer that is not one of the program's functions
/// (or has another type): undefined behaviour in C.
pub fn bad_call(p: Ptr) -> ! {
    panic!("call through {p:?}: not a function of this type")
}

#[cfg(test)]
mod tests {
    use super::*;
    use nix::libc;

    /// Held by the tests that start processes and by the one that checks
    /// a lock is gone once its descriptors are closed: a process being
    /// started holds copies of every descriptor until it execs, and so the
    /// lock a moment longer (as in C).
    static PROCESSES: std::sync::Mutex<()> = std::sync::Mutex::new(());
    fn processes() -> std::sync::MutexGuard<'static, ()> {
        PROCESSES.lock().unwrap_or_else(|e| e.into_inner())
    }

    #[test]
    fn instances_lock_as_processes() {
        let _p = processes();
        // two instances (each a Core) on one file exclude each other, as two
        // processes would; one instance's descriptors share its locks, kept
        // until its last descriptor of the file is closed
        let path = std::env::temp_dir().join(format!("crt-locks-{}", std::process::id()));
        std::fs::write(&path, b"x").unwrap();
        let mut name = path.to_str().unwrap().as_bytes().to_vec();
        name.push(0);
        let open = |m: &mut Core| {
            let p = m.new_bytes(&name);
            posix::open(m, p, libc::O_RDWR, Ptr::NULL)
        };
        let lock = |m: &mut Core, fd: i32, ty: i32| {
            let fl = m.malloc(posix::FLOCK_SIZE as u64);
            m.bytes_mut(fl, posix::FLOCK_SIZE).fill(0);
            m.st(fl, ty as i16);
            m.st(fl.add(8), 0i64);
            m.st(fl.add(16), 1i64);
            let va = m.malloc(8);
            m.st(va, fl);
            posix::fcntl(m, fd, libc::F_SETLK, va)
        };
        let (mut a, mut b) = (Core::new(&[]), Core::new(&[]));
        let (a1, a2, b1) = (open(&mut a), open(&mut a), open(&mut b));
        assert!(a1 >= 0 && a2 >= 0 && b1 >= 0);
        assert_eq!(lock(&mut a, a1, libc::F_WRLCK), 0);
        assert_eq!(lock(&mut b, b1, libc::F_RDLCK), -1);
        assert_eq!(lock(&mut a, a2, libc::F_WRLCK), 0);
        posix::close(&mut a, a1);
        assert_eq!(lock(&mut b, b1, libc::F_RDLCK), -1);
        posix::close(&mut a, a2);
        assert_eq!(lock(&mut b, b1, libc::F_RDLCK), 0);
        assert_eq!(lock(&mut b, b1, libc::F_UNLCK), 0);
        drop(b);
        std::fs::remove_file(&path).unwrap();
    }

    #[test]
    fn heap_and_bounds() {
        let mut m = Core::new(&[]);
        let p = m.malloc(8);
        m.st(p.add(4), 7i32);
        assert_eq!(m.ld::<i32>(p.add(4)), 7);
        let q = m.realloc(p, 16);
        assert_eq!(m.ld::<i32>(q.add(4)), 7);
        m.free(q);
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| m.ld::<i32>(q)));
        assert!(r.is_err());
    }

    #[test]
    fn globals_and_relocs() {
        static G: [Global; 2] = [
            Global { size: 4, init: &[1, 0, 0, 0], relocs: &[] },
            Global { size: 8, init: &[], relocs: &[Reloc { off: 0, to: Target::Global(0), add: 0 }] },
        ];
        let m = Core::new(&G);
        let p: Ptr = m.ld(m.g(1));
        assert_eq!(m.ld::<i32>(p), 1);
    }

    #[test]
    fn frames_free_locals() {
        let mut m: Mem = Mem::new(&[]);
        let kept = m.framed(|m| {
            let a = m.alloca(4);
            m.st(a, 5i32);
            a
        });
        assert!(std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| m.ld::<i32>(kept))).is_err());
    }

    #[test]
    fn views() {
        // struct r { int a; void *p; unsigned f : 3, g : 5; } through its
        // views, as the translator generates them; a record shorter than
        // its type (an allocation that stops after `a`) reaches `a` only
        struct R {}
        struct RView<'a>(&'a [u8]);
        struct RViewMut<'a>(&'a mut [u8]);
        impl Record for R {
            const SIZE: usize = 24;
            type View<'a> = RView<'a>;
            type ViewMut<'a> = RViewMut<'a>;
            fn view(b: &[u8]) -> RView<'_> {
                RView(b)
            }
            fn view_mut(b: &mut [u8]) -> RViewMut<'_> {
                RViewMut(b)
            }
        }
        let mut m: Mem = Mem::new(&[]);
        let p = m.malloc(24);
        let v = m.view_mut::<R>(p);
        set(v.0, 0, -5i32);
        set(v.0, 8, p);
        set_bits(v.0, 16, 8, 3, 5, false, 21);
        set_bits(v.0, 16, 8, 0, 3, false, 6);
        let v = m.view::<R>(p);
        assert_eq!(get::<i32>(v.0, 0), -5);
        assert_eq!(get::<Ptr>(v.0, 8), p);
        assert_eq!(get_bits(v.0, 16, 8, 3, 5, false), 21);
        assert_eq!(get_bits(v.0, 16, 8, 0, 3, true), -2);
        assert_eq!(m.ld::<u8>(p.add(16)), 21 << 3 | 6);
        let short = m.malloc(4);
        m.st(short, 7i32);
        assert_eq!(get::<i32>(m.view::<R>(short).0, 0), 7);
        assert!(std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| get::<Ptr>(m.view::<R>(short).0, 8))).is_err());
        m.free(p);
        assert!(std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            m.view::<R>(p);
        }))
        .is_err());
    }

    #[test]
    fn varargs() {
        let mut m = Core::new(&[]);
        let ap = m.alloca(24);
        let args = m.va(&[Va::I(3), Va::F(2.5), Va::P(Ptr::NULL)]);
        m.va_start(ap, args);
        assert_eq!(m.va_arg::<i32>(ap), 3);
        assert_eq!(m.va_arg::<f64>(ap), 2.5);
        assert!(m.va_arg::<Ptr>(ap).is_null());
    }

    #[test]
    fn maps_are_private_and_shared_ones_are_refused() {
        let path = std::env::temp_dir().join(format!("crt-map-{}", std::process::id()));
        std::fs::write(&path, [7u8; 8192]).unwrap();
        let mut m = Mem::new(&[]);
        let name = m.new_cstr(path.to_str().unwrap().as_bytes());
        let fd = posix::open(&mut m, name, libc::O_RDWR, Ptr::NULL);
        assert!(fd >= 0);
        let rw = libc::PROT_READ | libc::PROT_WRITE;
        // MAP_SHARED: refused (backlog D50), as a system without shared memory would
        for prot in [libc::PROT_READ, rw] {
            let p = posix::mmap64(&mut m, Ptr::NULL, 4096, prot, libc::MAP_SHARED, fd, 0);
            assert_eq!(p.addr(), u64::MAX);
            assert_eq!(m.ld::<i32>(m.errno()), libc::ENODEV);
        }
        // MAP_PRIVATE: a copy of the file's bytes, which sees the program's writes to the file
        let p = posix::mmap64(&mut m, Ptr::NULL, 8192, rw, libc::MAP_PRIVATE, fd, 0);
        assert_ne!(p.addr(), u64::MAX);
        assert_eq!(m.ld::<u8>(p.add(5000)), 7);
        let b = m.block(4, Kind::Heap);
        m.st(b, 0x0102_0304u32);
        assert_eq!(posix::pwrite64(&mut m, fd, b, 4, 4096), 4);
        assert_eq!(m.ld::<u32>(p.add(4096)), 0x0102_0304u32);
        // its own changes stay its own: not in the file, after msync or munmap
        m.st(p.add(16), 0xffff_ffffu32);
        assert_eq!(posix::msync(&mut m, p, 8192, libc::MS_SYNC), 0);
        assert_eq!(posix::munmap(&mut m, p, 8192), 0);
        assert_eq!(std::fs::read(&path).unwrap()[16..20], [7u8; 4]);
        assert_eq!(posix::munmap(&mut m, p, 8192), -1);
        drop(m);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn env_is_isolated_per_instance() {
        let (mut a, mut b) = (Core::new(&[]), Core::new(&[]));
        let k = a.new_cstr(b"CRT_TEST_ISO_KEY");
        let v = a.new_cstr(b"from_a");
        assert_eq!(posix::setenv(&mut a, k, v, 1), 0);
        assert!(std::env::var_os("CRT_TEST_ISO_KEY").is_none());
        let ka = c::getenv(&mut a, k);
        assert!(!ka.is_null());
        assert_eq!(a.cstr(ka), b"from_a");
        let kb = b.new_cstr(b"CRT_TEST_ISO_KEY");
        assert!(c::getenv(&mut b, kb).is_null());

        // overwrite = 0 keeps existing key; unsetenv masks host env only in that instance
        let v2 = a.new_cstr(b"from_a_2");
        assert_eq!(posix::setenv(&mut a, k, v2, 0), 0);
        let got = c::getenv(&mut a, k);
        assert_eq!(a.cstr(got), b"from_a");
        assert_eq!(posix::unsetenv(&mut a, k), 0);
        assert!(c::getenv(&mut a, k).is_null());

        // Invalid key ("", "A=B") rejected with EINVAL
        let bad = a.new_cstr(b"A=B");
        assert_eq!(posix::setenv(&mut a, bad, v, 1), -1);
        assert_eq!(a.ld::<i32>(a.errno()), libc::EINVAL);
        assert_eq!(posix::unsetenv(&mut a, bad), -1);
        assert_eq!(a.ld::<i32>(a.errno()), libc::EINVAL);
    }

    #[test]
    fn call_object_and_framed_recover_after_panic() {
        type F = dyn FnMut(&mut Mem, i32) -> i32 + Send;
        let mut m = Mem::new(&[]);
        let f = m.new_object(Box::new(Box::new(|m: &mut Mem, x: i32| {
            m.framed(|m| {
                let _s = m.alloca(16);
                if x == 0 {
                    panic!("boom");
                }
                x + 1
            })
        }) as Box<F>));
        let mark_before = m.core.stack.len();
        let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            objects::call_object::<F, _>(&mut m, f, |m, c| c(m, 0))
        }));
        assert!(res.is_err());
        assert_eq!(m.core.stack.len(), mark_before);
        // Slot must be restored so subsequent calls work cleanly.
        assert_eq!(objects::call_object::<F, _>(&mut m, f, |m, c| c(m, 41)), 42);
        assert_eq!(m.core.stack.len(), mark_before);
    }

    #[test]
    fn localtime_getenv_opendir_do_not_leak_blocks() {
        let mut m = Core::new(&[]);
        let t = m.malloc(8);
        m.st(t, 1_700_000_000i64);
        let k = m.new_cstr(b"PATH");
        let dir = std::env::temp_dir().join(format!("crt-dir-noleak-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut dbytes = dir.to_str().unwrap().as_bytes().to_vec();
        dbytes.push(0);
        let dp = m.new_bytes(&dbytes);

        // Warm up caches once.
        assert!(!posix::localtime(&mut m, t).is_null());
        let gp0 = c::getenv(&mut m, k);
        let blocks_base = m.blocks.iter().filter(|b| b.live).count();

        for _ in 0..500 {
            assert!(!posix::localtime(&mut m, t).is_null());
            let gp = c::getenv(&mut m, k);
            assert_eq!(gp, gp0);
            let dh = posix::opendir(&mut m, dp);
            assert!(!dh.is_null());
            let _ = posix::readdir(&mut m, dh);
            assert_eq!(posix::closedir(&mut m, dh), 0);
        }
        let blocks_after = m.blocks.iter().filter(|b| b.live).count();
        assert_eq!(blocks_after, blocks_base);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn strtol_negative_overflow_and_sscanf_modifiers() {
        let mut m = Core::new(&[]);
        let big_neg = m.new_cstr(b"-999999999999999999999999999");
        assert_eq!(c::strtol(&mut m, big_neg, Ptr::NULL, 10), i64::MIN);
        assert_eq!(m.ld::<i32>(m.errno()), 34);

        let inp = m.new_cstr(b"127 -30000 0x1a 077 1.259");
        let fmt = m.new_cstr(b"%hhd %hd %i %i %4f");
        let a = m.malloc(4);
        let b = m.malloc(4);
        let c_ = m.malloc(4);
        let d = m.malloc(4);
        let e = m.malloc(4);
        m.st(a.add(1), 0xaau8);
        m.st(b.add(2), 0xbbu8);
        let va = m.va(&[Va::P(a), Va::P(b), Va::P(c_), Va::P(d), Va::P(e)]);
        assert_eq!(posix::sscanf(&mut m, inp, fmt, va), 5);
        assert_eq!(m.ld::<i8>(a), 127);
        assert_eq!(m.ld::<u8>(a.add(1)), 0xaau8);
        assert_eq!(m.ld::<i16>(b), -30000);
        assert_eq!(m.ld::<u8>(b.add(2)), 0xbbu8);
        assert_eq!(m.ld::<i32>(c_), 0x1a);
        assert_eq!(m.ld::<i32>(d), 63);
        assert_eq!(m.ld::<f32>(e), 1.25f32);
    }

    /// S-PTRORD: a pointer before an object's start is below it, as in C
    /// (SQLite's `accessPayload` tests `&pBuf[-4] >= pBufStart`).
    #[test]
    fn pointer_order_before_at_and_past_an_object() {
        let mut m = Core::new(&[]);
        let p = m.malloc(16);
        for k in 1..=8i64 {
            assert!(p.add(-k) < p, "p - {k}");
            assert!(p.add(-k) < p.add(1 - k));
            assert_eq!(p.add(-k).diff(p), -k);
            assert_eq!(p.diff(p.add(-k)), k);
        }
        assert!(p >= p && p <= p);
        assert!(p.add(16) > p && p.add(16) > p.add(15));
        assert_eq!(p.add(16).diff(p), 16);
        assert_eq!(p.add(-4).add(4), p);
        // across blocks: by block, then generation (deterministic)
        let q = m.malloc(16);
        assert_eq!(p < q, p.block() < q.block());
        assert_eq!(p.add(-4) < q, p.block() < q.block());
        assert!(Ptr::NULL < p && Ptr::NULL < p.add(-4));
        m.free(q);
        m.free(p);
    }

    #[test]
    fn objects_are_under_2_gib() {
        let mut m = Core::new(&[]);
        assert!(m.malloc(MAX_OBJECT + 1).is_null());
        let p = m.malloc(8);
        assert!(m.realloc(p, MAX_OBJECT + 1).is_null());
        m.free(p);
    }

    /// S-STALE: a freed block is reused only after QUARANTINE others, so a
    /// stale pointer is caught for at least 256 x (QUARANTINE + 1)
    /// allocations, and only then can its generation come round again.
    #[test]
    fn a_freed_block_waits_before_reuse() {
        let mut m = Core::new(&[]);
        let p = m.malloc(8);
        m.free(p);
        let mut seen = 0u64;
        // the 256 x (QUARANTINE + 1)th allocation is the first that can
        // bring the generation round
        let n = 256 * (QUARANTINE as u64 + 1) - 1;
        for k in 0..n {
            let q = m.malloc(8);
            assert!(!m.is_live(p), "stale pointer live after {k} allocations");
            if q.block() == p.block() {
                seen += 1;
            }
            m.free(q);
        }
        assert!(seen <= 256, "block reused {seen} times");
    }

    #[test]
    fn malloc_and_realloc_oom_return_null() {
        let mut m = Core::new(&[]);
        assert!(m.malloc(u32::MAX as u64 + 1).is_null());
        let p = m.malloc(8);
        assert!(!p.is_null());
        m.st(p, 0x1234_5678u32);
        assert!(m.realloc(p, u32::MAX as u64 + 1).is_null());
        assert_eq!(m.ld::<u32>(p), 0x1234_5678u32);
        // Reserve-exact OOM (above u32::MAX) fails cleanly; also test huge allocation under MAX_BLOCKS.
        assert!(m.calloc(1 << 20, 1 << 20).is_null());
        m.free(p);
    }

    /// A path as the C program's NUL-terminated string.
    fn c_path(m: &mut Core, p: &std::path::Path) -> Ptr {
        m.new_cstr(p.to_str().unwrap().as_bytes())
    }

    fn errno_of(m: &Core) -> i32 {
        m.ld::<i32>(m.errno())
    }

    #[test]
    fn open_flags_and_descriptors() {
        // the OS through std (backlog F-OS): C's flags, counts and errno
        let dir = std::env::temp_dir().join(format!("crt-open-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("f");
        let mut m = Core::new(&[]);
        let name = c_path(&mut m, &path);
        let mode = m.malloc(4);
        m.st(mode, 0o640u32);
        let rw_new = libc::O_RDWR | libc::O_CREAT | libc::O_EXCL;
        let fd = posix::open(&mut m, name, rw_new, mode);
        assert!(fd > 2);
        {
            use std::os::unix::fs::PermissionsExt;
            let md = std::fs::metadata(&path).unwrap();
            assert_eq!(md.permissions().mode() & 0o777 & !0o022, 0o640 & !0o022);
        }
        assert_eq!(posix::open(&mut m, name, rw_new, mode), -1);
        assert_eq!(errno_of(&m), libc::EEXIST);
        let b = m.new_bytes(b"hello, world");
        assert_eq!(posix::write(&mut m, fd, b, 12), 12);
        assert_eq!(posix::pwrite64(&mut m, fd, b, 5, 100), 5);
        let r = m.malloc(16);
        assert_eq!(posix::pread64(&mut m, fd, r, 5, 7), 5);
        assert_eq!(m.bytes(r, 5), b"world");
        assert_eq!(posix::pread64(&mut m, fd, r, 16, 200), 0);
        assert_eq!(posix::ftruncate(&mut m, fd, 3), 0);
        assert_eq!(std::fs::read(&path).unwrap(), b"hel");
        assert_eq!(posix::fsync(&mut m, fd), 0);
        assert_eq!(posix::close(&mut m, fd), 0);
        // after close, and for a number this instance never opened: EBADF
        for bad in [fd, 9999] {
            assert_eq!(posix::read(&mut m, bad, r, 1), -1);
            assert_eq!(errno_of(&m), libc::EBADF);
        }
        assert_eq!(posix::close(&mut m, fd), -1);
        // read-only: a write is EBADF; O_TRUNC empties
        let ro = posix::open(&mut m, name, libc::O_RDONLY, Ptr::NULL);
        assert_eq!(posix::write(&mut m, ro, b, 1), -1);
        assert_eq!(errno_of(&m), libc::EBADF);
        assert_eq!(posix::read(&mut m, ro, r, 16), 3);
        posix::close(&mut m, ro);
        let t = posix::open(&mut m, name, libc::O_WRONLY | libc::O_TRUNC, Ptr::NULL);
        assert!(t > 2);
        posix::close(&mut m, t);
        assert_eq!(std::fs::metadata(&path).unwrap().len(), 0);
        // a file that is not there; a directory opens (for fsync), as in C
        let none = c_path(&mut m, &dir.join("none"));
        assert_eq!(posix::open(&mut m, none, libc::O_RDONLY, Ptr::NULL), -1);
        assert_eq!(errno_of(&m), libc::ENOENT);
        let d = c_path(&mut m, &dir);
        let dfd = posix::open(&mut m, d, libc::O_RDONLY, Ptr::NULL);
        assert!(dfd > 2);
        assert_eq!(posix::fsync(&mut m, dfd), 0);
        posix::close(&mut m, dfd);
        // access, unlink, mkdir, rmdir, getcwd
        assert_eq!(posix::access(&mut m, name, libc::R_OK | libc::W_OK), 0);
        assert_eq!(posix::access(&mut m, none, libc::F_OK), -1);
        assert_eq!(posix::unlink(&mut m, name), 0);
        assert_eq!(posix::unlink(&mut m, name), -1);
        assert_eq!(errno_of(&m), libc::ENOENT);
        let sub = c_path(&mut m, &dir.join("sub"));
        assert_eq!(posix::mkdir(&mut m, sub, 0o755), 0);
        assert_eq!(posix::mkdir(&mut m, sub, 0o755), -1);
        assert_eq!(errno_of(&m), libc::EEXIST);
        assert_eq!(posix::rmdir(&mut m, sub), 0);
        let cwd = m.malloc(4096);
        assert_eq!(posix::getcwd(&mut m, cwd, 4096), cwd);
        assert_eq!(m.cstr(cwd), std::env::current_dir().unwrap().to_str().unwrap().as_bytes());
        assert!(posix::getcwd(&mut m, cwd, 1).is_null());
        assert_eq!(errno_of(&m), libc::ERANGE);
        assert_eq!(posix::sysconf(&mut m, libc::_SC_PAGESIZE), 4096);
        assert_eq!(posix::getpid(&mut m), std::process::id() as i32);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn stat_is_glibc_s_struct() {
        use std::os::unix::fs::MetadataExt;
        let dir = std::env::temp_dir().join(format!("crt-stat-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("f");
        std::fs::write(&path, [1u8; 5000]).unwrap();
        std::os::unix::fs::symlink(&path, dir.join("l")).unwrap();
        let mut m = Core::new(&[]);
        let st = m.malloc(posix::STAT_SIZE as u64);
        let name = c_path(&mut m, &path);
        assert_eq!(posix::stat64(&mut m, name, st), 0);
        let md = std::fs::metadata(&path).unwrap();
        assert_eq!(m.ld::<u64>(st), md.dev());
        assert_eq!(m.ld::<u64>(st.add(8)), md.ino());
        assert_eq!(m.ld::<u64>(st.add(16)), md.nlink());
        assert_eq!(m.ld::<u32>(st.add(24)), md.mode());
        assert_eq!(m.ld::<u32>(st.add(28)), md.uid());
        assert_eq!(m.ld::<i64>(st.add(48)), 5000);
        assert_eq!(m.ld::<i64>(st.add(64)), md.blocks() as i64);
        assert_eq!(m.ld::<i64>(st.add(88)), md.mtime());
        assert_eq!(m.ld::<i64>(st.add(96)), md.mtime_nsec());
        // fstat of an open file: the same; lstat of a link: the link
        let fd = posix::open(&mut m, name, libc::O_RDONLY, Ptr::NULL);
        let st2 = m.malloc(posix::STAT_SIZE as u64);
        assert_eq!(posix::fstat64(&mut m, fd, st2), 0);
        assert_eq!(m.bytes(st, 64), m.bytes(st2, 64));
        posix::close(&mut m, fd);
        let link = c_path(&mut m, &dir.join("l"));
        assert_eq!(posix::lstat64(&mut m, link, st), 0);
        assert_eq!(m.ld::<u32>(st.add(24)) & libc::S_IFMT, libc::S_IFLNK);
        assert_eq!(posix::stat64(&mut m, link, st), 0);
        assert_eq!(m.ld::<u32>(st.add(24)) & libc::S_IFMT, libc::S_IFREG);
        let buf = m.malloc(4096);
        let n = posix::readlink(&mut m, link, buf, 4096);
        assert_eq!(m.bytes(buf, n as usize), path.to_str().unwrap().as_bytes());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Run again by `locks_between_processes`: an instance in another
    /// process tries the lock and says what it got.
    #[test]
    fn lock_probe_in_another_process() {
        let Ok(path) = std::env::var("CRT_LOCK_PROBE") else { return };
        let mut m = Core::new(&[]);
        let name = m.new_cstr(path.as_bytes());
        let fd = posix::open(&mut m, name, libc::O_RDWR, Ptr::NULL);
        let fl = m.malloc(posix::FLOCK_SIZE as u64);
        m.st(fl, libc::F_WRLCK as i16);
        m.st(fl.add(8), 0i64);
        m.st(fl.add(16), 1i64);
        let va = m.malloc(8);
        m.st(va, fl);
        let r = posix::fcntl(&mut m, fd, libc::F_SETLK, va);
        let e = errno_of(&m);
        // F_GETLK on another byte range held by the other process
        m.st(fl, libc::F_RDLCK as i16);
        m.st(fl.add(8), 10i64);
        posix::fcntl(&mut m, fd, libc::F_GETLK, va);
        println!("LOCK {r} {e} {}", m.ld::<i16>(fl));
    }

    #[test]
    fn locks_between_processes() {
        let _p = processes();
        let path = std::env::temp_dir().join(format!("crt-plocks-{}", std::process::id()));
        std::fs::write(&path, b"x").unwrap();
        let probe = || {
            let out = std::process::Command::new(std::env::current_exe().unwrap())
                .args(["lock_probe_in_another_process", "--nocapture", "--test-threads=1"])
                .env("CRT_LOCK_PROBE", &path)
                .output()
                .unwrap();
            let text = String::from_utf8_lossy(&out.stdout).to_string();
            text.lines().find_map(|l| l.split_once("LOCK ").map(|(_, a)| a.trim().to_owned())).unwrap_or(text)
        };
        let mut m = Core::new(&[]);
        let name = c_path(&mut m, &path);
        let fd = posix::open(&mut m, name, libc::O_RDWR, Ptr::NULL);
        let fl = m.malloc(posix::FLOCK_SIZE as u64);
        let va = m.malloc(8);
        m.st(va, fl);
        let lock = |m: &mut Core, ty: i32, start: i64| {
            m.st(fl, ty as i16);
            m.st(fl.add(8), start);
            m.st(fl.add(16), 1i64);
            posix::fcntl(m, fd, libc::F_SETLK, va)
        };
        // nothing held: the other process gets the lock (and sees no lock at 10)
        assert_eq!(probe(), format!("0 0 {}", libc::F_UNLCK));
        // held here: the other process is refused (EAGAIN) and sees the write lock at 10
        assert_eq!(lock(&mut m, libc::F_WRLCK, 0), 0);
        assert_eq!(lock(&mut m, libc::F_WRLCK, 10), 0);
        assert_eq!(probe(), format!("-1 {} {}", libc::EAGAIN, libc::F_WRLCK));
        assert_eq!(lock(&mut m, libc::F_UNLCK, 0), 0);
        assert_eq!(lock(&mut m, libc::F_UNLCK, 10), 0);
        assert_eq!(probe(), format!("0 0 {}", libc::F_UNLCK));
        posix::close(&mut m, fd);
        std::fs::remove_file(&path).unwrap();
    }

    #[test]
    fn localtime_is_c_s() {
        let _p = processes();
        // localtime_r through jiff against the system's `date` (C's), for
        // zones by name and by POSIX rule, in and out of summer time
        let Ok(probe) = std::process::Command::new("date").arg("-d").arg("@0").output() else { return };
        if !probe.status.success() {
            return;
        }
        let mut m = Core::new(&[]);
        let t = m.malloc(8);
        let tm = m.malloc(56);
        let key = m.new_cstr(b"TZ");
        for zone in ["UTC", "America/New_York", "Europe/Berlin", "Asia/Kolkata", "EST5EDT", "<+0330>-3:30"] {
            let v = m.new_cstr(zone.as_bytes());
            assert_eq!(posix::setenv(&mut m, key, v, 1), 0);
            for secs in [0i64, 1_700_000_000, 1_720_000_000, -86_400 * 365 * 30] {
                m.st(t, secs);
                assert_eq!(posix::localtime_r(&mut m, t, tm), tm);
                let f: Vec<i32> = (0..9).map(|i| m.ld::<i32>(tm.add(4 * i))).collect();
                let off: i64 = m.ld(tm.add(40));
                let z: Ptr = m.ld(tm.add(48));
                let ours = format!(
                    "{:02} {:02} {:02} {:02} {:02} {} {} {:03} {} {} {}",
                    f[0], f[1], f[2], f[3], f[4] + 1, f[5] + 1900, f[6], f[7] + 1, f[8],
                    off, String::from_utf8_lossy(m.cstr(z))
                );
                let out = std::process::Command::new("date")
                    .env("TZ", zone)
                    .args(["-d", &format!("@{secs}"), "+%S %M %H %d %m %Y %w %j %z %Z"])
                    .output()
                    .unwrap();
                let c = String::from_utf8_lossy(&out.stdout).trim().to_owned();
                // (date prints the offset as +hhmm: turn it into seconds, and
                // read isdst from glibc's own struct tm via %Z/%z alone)
                let parts: Vec<&str> = c.split(' ').collect();
                let z = parts[8];
                let sign = if z.starts_with('-') { -1 } else { 1 };
                let digits = z.trim_start_matches(['+', '-']);
                let (h, mi) = digits.split_at(digits.len() - 2);
                let off_c = sign * (h.parse::<i64>().unwrap() * 3600 + mi.parse::<i64>().unwrap() * 60);
                let mine: Vec<&str> = ours.split(' ').collect();
                assert_eq!(&mine[..8], &parts[..8], "{zone} at {secs}");
                assert_eq!(mine[9].parse::<i64>().unwrap(), off_c, "{zone} at {secs}: offset");
                assert_eq!(mine[10], parts[9], "{zone} at {secs}: zone name");
            }
        }
    }
}
