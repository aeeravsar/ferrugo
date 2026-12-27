use std::path::{Path, PathBuf};
use std::process::Command;

struct TempDir(PathBuf);

impl TempDir {
    fn new(label: &str) -> Self {
        let dir =
            std::env::temp_dir().join(format!("ferrugo_test_{}_{}", label, std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn find_charon() -> PathBuf {
    if let Ok(p) = std::env::var("CHARON") {
        return PathBuf::from(p);
    }
    if let Ok(out) = Command::new("which").arg("charon").output() {
        if out.status.success() {
            let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
            if !s.is_empty() {
                return PathBuf::from(s);
            }
        }
    }
    panic!("charon binary not found in PATH; set CHARON=/path/to/charon");
}

fn run_charon(
    rs_path: &Path,
    out_path: &Path,
    extra_charon_flags: &[&str],
    extra_rustc_flags: &[&str],
) {
    let charon = find_charon();
    let mut cmd = Command::new(&charon);
    cmd.args([
        "rustc",
        "--sysroot",
        "default",
        "--monomorphize",
        "--precise-drops",
        "--desugar-drops",
        "--reconstruct-panic-calls",
        "--reconstruct-asserts",
        "--reconstruct-fallible-operations",
        "--reconstruct-matches",
        "--erase-body-lifetimes",
        "--hide-marker-traits",
        "--dest-file",
    ])
    .arg(out_path)
    .args(extra_charon_flags)
    .args(["--", "--crate-type=lib"])
    .args(extra_rustc_flags)
    .arg(rs_path);

    let output = cmd.output().expect("failed to execute charon");
    assert!(
        output.status.success(),
        "charon failed:\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}

fn run_native_rust_driver(
    dir: &Path,
    crate_name: &str,
    lib_path: &Path,
    driver_src: &str,
    lib_rustc_flags: &[&str],
) -> String {
    let lib_out = dir.join(format!("lib{crate_name}.rlib"));
    let mut build_lib = Command::new("rustc");
    build_lib
        .args([
            "--edition=2021",
            "--crate-type=lib",
            "--crate-name",
            crate_name,
        ])
        .args(lib_rustc_flags)
        .arg("-o")
        .arg(&lib_out)
        .arg(lib_path);
    let out = build_lib.output().expect("failed to run rustc for lib");
    assert!(
        out.status.success(),
        "rustc lib build failed:\n{}",
        String::from_utf8_lossy(&out.stderr)
    );

    let driver_rs = dir.join(format!("{crate_name}_driver.rs"));
    let driver_bin = dir.join(format!("{crate_name}_driver"));
    std::fs::write(&driver_rs, driver_src).unwrap();

    let extern_arg = format!("{crate_name}={}", lib_out.display());
    let build_driver = Command::new("rustc")
        .args(["--edition=2021", "--extern", &extern_arg, "-o"])
        .arg(&driver_bin)
        .arg(&driver_rs)
        .output()
        .expect("failed to run rustc for driver");
    assert!(
        build_driver.status.success(),
        "rustc driver build failed:\n{}",
        String::from_utf8_lossy(&build_driver.stderr)
    );

    let run = Command::new(&driver_bin)
        .output()
        .expect("failed to execute native driver");
    assert!(
        run.status.success(),
        "native driver failed:\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&run.stdout),
        String::from_utf8_lossy(&run.stderr)
    );
    String::from_utf8(run.stdout).unwrap()
}

const CORE_RUST_SRC: &str = r#"
#![no_std]
#![forbid(unsafe_code)]

pub const C_U32: u32 = 42;
pub const C_ARR: [u8; 4] = [10, 20, 30, 40];
pub const C_SLICE: &[u32] = &[100, 200, 300];
pub const C_BSLICE: &[u8] = b"xyz";
pub const C_ARR_SLICE: &[u8] = &C_ARR;
pub const C_ELEM_REF: &u8 = &C_ARR[2];
pub const C_STR: &str = "hello";
pub const C_BSTR: &[u8; 3] = b"abc";
pub const C_NEG_ZERO: f64 = -0.0;
pub const C_U128: u128 = 0x1234_5678_9abc_def0_fedc_ba98_7654_3210;
pub const C_I128_MIN: i128 = -170141183460469231731687303715884105728;
pub static S_TABLE: [i32; 3] = [-7, 0, 19];

// Chained const refs: C_CHAIN_A -> C_CHAIN_B -> C_CHAIN_C.
const C_CHAIN_A: [u32; 2] = [11, 22];
const C_CHAIN_B: &[u32; 2] = &C_CHAIN_A;
const C_CHAIN_C: u32 = C_CHAIN_B[1];

// Const structs holding mutually referencing fn pointers (must not trigger false cycles).
pub struct Entry {
    pub val: u32,
    pub get_other: fn() -> u32,
}
fn get_entry_a() -> u32 {
    ENTRY_A.val
}
fn get_entry_b() -> u32 {
    ENTRY_B.val
}
const ENTRY_A: Entry = Entry { val: 1, get_other: get_entry_b };
const ENTRY_B: Entry = Entry { val: 2, get_other: get_entry_a };

// Lifetime-parameterized exported struct and inherent methods.
pub struct View<'a> {
    pub bytes: &'a [u8],
}
impl<'a> View<'a> {
    pub fn new(bytes: &'a [u8]) -> Self {
        Self { bytes }
    }
    pub fn first(&self) -> u8 {
        self.bytes[0]
    }
}
pub fn use_view(s: &[u8]) -> u8 {
    let v = View::new(s);
    v.first()
}

// Same-case pub const and pub fn must not collide in Go exports.
pub const X: u32 = 1;
pub fn x() -> u32 {
    X + Counter::ZERO
}

// Private module isolation: unused pub fn calling core::wrapping_add must NOT poison the crate
// or leak into Go exports, while pub use re-exports ARE exported.
mod priv_mod {
    #[allow(dead_code)]
    pub fn dead_poison(x: u32) -> u32 {
        x.wrapping_add(1)
    }

    pub fn reexported_add(x: u32) -> u32 {
        x + 7
    }
}
pub use priv_mod::reexported_add;

#[repr(i8)]
pub enum Dir {
    Neg = -5,
    Zero = 0,
    Pos = 7,
}

pub enum State {
    Empty,
    Pair(u32, i64),
    Named { active: bool, bytes: [u8; 2] },
}

pub struct UnitStruct;

pub struct PairS {
    pub a: u32,
    pub b: u32,
}

pub struct Wrapper {
    pub u: (),
    pub e: UnitStruct,
    pub v: i32,
}

pub trait Accum {
    fn add(&mut self, x: u32);
}

pub struct Counter {
    pub total: u32,
}

impl Counter {
    pub const ZERO: u32 = 0;

    pub fn new(start: u32) -> Self {
        Self { total: start }
    }

    pub fn inc(&mut self, by: u32) {
        self.total += by;
    }

    pub fn get(&self) -> u32 {
        self.total
    }
}

impl Accum for Counter {
    fn add(&mut self, x: u32) {
        self.total += x;
    }
}

fn apply_twice<T: Accum, F: Fn(u32) -> u32>(acc: &mut T, f: F, x: u32) {
    acc.add(f(x));
    acc.add(f(x + 1));
}

pub fn arith_i32(a: i32, b: i32) -> i32 {
    (a + b) - (a * 2) + (a / b) + (a % b) + (-b)
}

pub fn arith_u64_bits(a: u64, b: u64, sh: u32) -> u64 {
    (((a << sh) >> 1) ^ (a & b) | (!b)) + 1
}

pub fn bool_ops(a: bool, b: bool) -> (bool, bool, bool, bool, bool, bool, bool) {
    (a & b, a | b, a ^ b, a < b, a <= b, a > b, a >= b)
}

pub fn shift_i32(a: i32, sh: i32) -> i32 {
    (a >> sh) + (a << 1)
}

pub fn shift_size_and_128(u: usize, i: isize, sh_u128: u128, sh_i128: i128) -> (usize, isize, u32, i32) {
    (u << 2, i >> 1, 1u32 << sh_u128, (-16i32) >> sh_i128)
}

pub fn casts_f64_size(f: f64) -> (usize, isize) {
    (f as usize, f as isize)
}

#[allow(unconditional_panic)]
pub fn const_casts_and_div0(cond: bool, a: u32) -> (u32, u8, i8, u8, u32, u32) {
    let d = if cond { a / 0u32 } else { a };
    let r = if cond { a % 0u32 } else { a };
    ((-1i32) as u32, 'λ' as u8, 200u8 as i8, 300u32 as u8, d, r)
}

pub fn str_raw_ptr_cast(s: &str) -> bool {
    let p: *const [u8] = (s as *const str) as *const [u8];
    let _ = p;
    true
}

pub fn add_u8_panic(a: u8, b: u8) -> u8 { a + b }
pub fn sub_u8_panic(a: u8, b: u8) -> u8 { a - b }
pub fn mul_u8_panic(a: u8, b: u8) -> u8 { a * b }
pub fn add_i8_panic(a: i8, b: i8) -> i8 { a + b }
pub fn sub_i8_panic(a: i8, b: i8) -> i8 { a - b }
pub fn mul_i8_panic(a: i8, b: i8) -> i8 { a * b }
pub fn neg_i8_panic(a: i8) -> i8 { -a }
pub fn div_i8_panic(a: i8, b: i8) -> i8 { a / b }
pub fn rem_i8_panic(a: i8, b: i8) -> i8 { a % b }
pub fn shl_u32_panic(a: u32, sh: i32) -> u32 { a << sh }
pub fn shr_i32_panic(a: i32, sh: u32) -> i32 { a >> sh }

pub fn casts_scalar(b: bool, c: char, f: f64) -> (u8, u32, i32, u64, i64, u8, i8, u128, i128) {
    (
        b as u8,
        c as u32,
        f as i32,
        f as u64,
        f as i64,
        f as u8,
        f as i8,
        b as u128,
        b as i128,
    )
}

pub fn casts_f32_sat(f: f32) -> (u8, u16, u32, u64, i8, i16, i32, i64, u128, i128) {
    (
        f as u8,
        f as u16,
        f as u32,
        f as u64,
        f as i8,
        f as i16,
        f as i32,
        f as i64,
        f as u128,
        f as i128,
    )
}

pub fn float_ops(a: f64, b: f64, c: f32) -> (f64, f64, f32) {
    (a % b, C_NEG_ZERO, c % 2.5f32)
}

pub fn u128_arith(a: u128, b: u128, sh: u32) -> (u128, u128, u128, u128, u128, u128) {
    let q = a / b;
    let r = a % b;
    let s = (a << sh) ^ (b >> 3);
    let m = (q * b) + r;
    (q, r, s, m, C_U128 - b, !a)
}

pub fn i128_arith(a: i128, b: i128, sh: u32) -> (i128, i128, i128, i128, i128) {
    let q = a / b;
    let r = a % b;
    let shifted = (a >> sh) + (b << 2);
    let neg = -b;
    (q, r, shifted, neg, (q * b) + r)
}

pub fn i128_panic_add(a: i128, b: i128) -> i128 { a + b }
pub fn i128_panic_mul(a: i128, b: i128) -> i128 { a * b }
pub fn i128_panic_div(a: i128, b: i128) -> i128 { a / b }
pub fn i128_panic_neg(a: i128) -> i128 { -a }
pub fn u128_panic_shl(a: u128, sh: u128) -> u128 { a << sh }
pub fn i128_panic_shr(a: i128, sh: i128) -> i128 { a >> sh }

pub fn int128_float_casts(u: u128, i: i128, f: f64) -> (f64, f32, f64, f32, u128, i128) {
    (u as f64, u as f32, i as f64, i as f32, f as u128, f as i128)
}

pub fn u128_match(x: u128) -> u32 {
    match x {
        0 => 10,
        1 | 2 => 20,
        0x1234_5678_9abc_def0_fedc_ba98_7654_3210 => 99,
        _ => 1,
    }
}

pub fn generics_closures_fnptr(base: u32, bias: u32) -> u32 {
    fn double(x: u32) -> u32 { x * 2 }
    let mut c = Counter::new(base);
    apply_twice(&mut c, |v| v + bias, 3);
    let f: fn(u32) -> u32 = double;
    f(c.get())
}

pub fn array_subslice_patterns(a: [u32; 5], b: &mut [u32; 5]) -> ([u32; 3], u32) {
    let [_, mid_val @ .., _] = a;
    let [_, mid_mut @ .., _] = b;
    mid_mut[1] += 50;
    (mid_val, mid_mut[0] + mid_mut[1] + mid_mut[2])
}

pub fn const_slices_and_refs() -> u32 {
    C_SLICE[1] + C_BSLICE[2] as u32 + C_ARR_SLICE[3] as u32 + (*C_ELEM_REF) as u32 + C_CHAIN_C
}

pub fn promoted_borrows() -> u32 {
    let empty: &[u8] = &[];
    let unit_ref: &UnitStruct = &UnitStruct;
    let struct_ref: &PairS = &PairS { a: 5, b: 9 };
    let enum_ref: &State = &State::Pair(11, 20);
    let tuple_ref: &(u32, u32) = &(3, 4);
    let field_ref: &u32 = &(PairS { a: 100, b: 77 }.b);
    let _ = unit_ref;
    let mut sum = match empty {
        [] => 1u32,
        _ => 0u32,
    };
    sum += struct_ref.a + struct_ref.b;
    if let State::Pair(x, y) = enum_ref {
        sum += *x + (*y as u32);
    }
    sum += tuple_ref.0 + tuple_ref.1 + *field_ref;
    sum
}

pub fn const_fn_ptr_entries() -> u32 {
    (ENTRY_A.get_other)() + (ENTRY_B.get_other)()
}

pub fn niche_enums(a: u32, b: u8, flag: bool) -> u32 {
    let opt: Option<&u32> = if flag { Some(&a) } else { None };
    let v1 = match opt {
        Some(r) => *r + 10,
        None => 5,
    };
    let res: Result<&u32, &u8> = if flag { Ok(&a) } else { Err(&b) };
    let v2 = match res {
        Ok(r) => *r * 2,
        Err(e) => (*e as u32) + 100,
    };
    v1 + v2
}

pub fn enums_and_slices(st: &mut State, dir: Dir, arr: &mut [u32; 5]) -> i64 {
    let mut acc: i64 = match dir {
        Dir::Neg => -10,
        Dir::Zero => 0,
        Dir::Pos => 10,
    };
    let s: &mut [u32] = arr;
    if let [first, rest @ .., last] = s {
        *first += 1;
        *last += 2;
        if let [second, tail @ ..] = rest {
            *second += 3;
            if let [third, fourth] = tail {
                acc += (*first + *second + *third + *fourth + *last) as i64;
            }
        }
    }
    match st {
        State::Empty => {
            *st = State::Pair(7, acc);
            acc
        }
        State::Pair(a, b) => {
            *a += 5;
            *b += acc;
            (*a as i64) + *b
        }
        State::Named { active, bytes } => {
            if *active {
                bytes[0] += 1;
                acc + bytes[0] as i64 + bytes[1] as i64
            } else {
                0
            }
        }
    }
}

pub fn loops_globals_repeat(k: usize) -> i32 {
    let repeated = [3i32; 6];
    let empty_arr = [0u8; 0];
    let _ = empty_arr;
    let mut total = C_U32 as i32 + S_TABLE[k] + C_ARR[k] as i32 + C_BSTR[0] as i32 + repeated[5];
    let _s: &str = C_STR;
    let mut i = 0i32;
    let found = 'outer: loop {
        let mut j = 0i32;
        loop {
            j += 1;
            if j == 2 {
                continue;
            }
            total += j;
            if i == 2 && j == 3 {
                break 'outer total;
            }
            if j == 3 {
                break;
            }
        }
        i += 1;
    };
    found
}

pub fn zst_wrapper(w: Wrapper) -> i32 {
    let arr = [(); 4];
    let _ = (w.u, w.e, arr[2]);
    w.v + 1
}

pub fn explicit_panic(x: u32) -> u32 {
    if x == 0 {
        panic!("zero");
    }
    x + 1
}

pub struct DropLog {
    pub items: [u32; 16],
    pub len: usize,
}

impl DropLog {
    fn push(&mut self, tag: u32) {
        let idx = self.len;
        self.items[idx] = tag;
        self.len += 1;
    }
}

struct Rec<'a> {
    log: &'a mut DropLog,
    tag: u32,
}

impl<'a> Drop for Rec<'a> {
    fn drop(&mut self) {
        self.log.push(self.tag);
    }
}

enum DropEnum<'a> {
    One(Rec<'a>),
    Empty,
}

pub fn drop_order_complex() -> [u32; 16] {
    let mut log = DropLog { items: [0; 16], len: 0 };
    // Nested scopes + reverse declaration order
    {
        let _a = Rec { log: &mut log, tag: 1 };
    }
    // Array drop order
    {
        let mut log2 = DropLog { items: [0; 16], len: 0 };
        {
            let _e = DropEnum::One(Rec { log: &mut log2, tag: 2 });
        }
        log.push(log2.items[0]);
    }
    // Overwrite drops old value before scope exit
    {
        let mut log3 = DropLog { items: [0; 16], len: 0 };
        {
            let mut e = DropEnum::One(Rec { log: &mut log3, tag: 3 });
            e = DropEnum::Empty;
            let _ = e;
        }
        log.push(log3.items[0]);
    }
    // Loop break drops local created inside loop
    {
        let mut k = 0u32;
        loop {
            let _r = Rec { log: &mut log, tag: 10 + k };
            k += 1;
            if k == 2 {
                break;
            }
        }
    }
    // Partial move out of tuple (only remaining element dropped)
    {
        let mut log4 = DropLog { items: [0; 16], len: 0 };
        {
            let pair = (Rec { log: &mut log4, tag: 40 }, 99u32);
            let moved = pair.0;
            let _ = pair.1;
            let _ = moved;
        }
        log.push(log4.items[0]);
    }
    log.items
}
"#;

const NATIVE_CORE_DRIVER: &str = r#"
use coreprobe::*;

fn fmt_u128(v: u128) -> String {
    format!("{:016x}:{:016x}", (v >> 64) as u64, v as u64)
}

fn fmt_i128(v: i128) -> String {
    fmt_u128(v as u128)
}

fn main() {
    println!("arith_i32_pos={}", arith_i32(17, 5));
    println!("arith_i32_neg={}", arith_i32(-17, 5));
    println!("arith_u64_bits={:016x}", arith_u64_bits(0x123456789abcdef0, 0x0fedcba987654321, 5));
    println!("bool_ft={:?}", bool_ops(false, true));
    println!("bool_tf={:?}", bool_ops(true, false));
    println!("shift_i32={}", shift_i32(-16, 2));
    println!("shift_size_128={:?}", shift_size_and_128(3, -16, 4, 2));
    println!("casts_f64_size_nan={:?}", casts_f64_size(f64::NAN));
    println!("casts_f64_size_pinf={:?}", casts_f64_size(f64::INFINITY));
    println!("casts_f64_size_ninf={:?}", casts_f64_size(f64::NEG_INFINITY));
    println!("casts_f64_size_frac={:?}", casts_f64_size(42.9));
    println!("const_casts_div0={:?}", const_casts_and_div0(false, 19));
    println!("str_raw_ptr_cast={}", str_raw_ptr_cast("abc"));
    println!("use_view={}", use_view(&[9, 8, 7]));
    println!("x_fn={}", x());
    println!("reexported_add={}", reexported_add(35));

    let mut c = Counter::new(10);
    c.inc(7);
    println!("counter={}", c.get());

    for (label, f) in [
        ("nan", f64::NAN),
        ("pinf", f64::INFINITY),
        ("ninf", f64::NEG_INFINITY),
        ("neg0", -0.0f64),
        ("u64_hi", 18446744073709551616.0f64),
        ("u64_below", 18446744073709549568.0f64),
        ("i64_lo", -9223372036854775808.0f64),
        ("i64_hi", 9223372036854775808.0f64),
        ("frac", 254.9f64),
    ] {
        let r = casts_scalar(true, 'λ', f);
        println!(
            "casts_scalar_{label}={} {} {} {} {} {} {} {} {}",
            r.0, r.1, r.2, r.3, r.4, r.5, r.6, fmt_u128(r.7), fmt_i128(r.8)
        );
    }

    for (label, f) in [
        ("nan", f32::NAN),
        ("pinf", f32::INFINITY),
        ("ninf", f32::NEG_INFINITY),
        ("max", f32::MAX),
        ("min", f32::MIN),
        ("frac", -127.7f32),
    ] {
        let r = casts_f32_sat(f);
        println!(
            "casts_f32_{label}={} {} {} {} {} {} {} {} {} {}",
            r.0, r.1, r.2, r.3, r.4, r.5, r.6, r.7, fmt_u128(r.8), fmt_i128(r.9)
        );
    }

    let fo = float_ops(7.5, 2.0, -7.0);
    println!("float_ops={:016x} {:016x} {:08x}", fo.0.to_bits(), fo.1.to_bits(), fo.2.to_bits());

    let big_a: u128 = 0x1234_5678_9abc_def0_fedc_ba98_7654_3210;
    let big_b: u128 = 0x0000_0001_0000_0002_0000_0000_1111_1111;
    let u1 = u128_arith(big_a, big_b, 5);
    println!(
        "u128_1={} {} {} {} {} {}",
        fmt_u128(u1.0), fmt_u128(u1.1), fmt_u128(u1.2), fmt_u128(u1.3), fmt_u128(u1.4), fmt_u128(u1.5)
    );
    let u2 = u128_arith((5u128 << 64) | 7, 3, 65);
    println!(
        "u128_2={} {} {} {} {} {}",
        fmt_u128(u2.0), fmt_u128(u2.1), fmt_u128(u2.2), fmt_u128(u2.3), fmt_u128(u2.4), fmt_u128(u2.5)
    );

    let ia: i128 = -(((987654321u128 << 64) | 123456789u128) as i128);
    let ib: i128 = ((7u128 << 64) | 1000003u128) as i128;
    let ir = i128_arith(ia, ib, 70);
    println!(
        "i128={} {} {} {} {}",
        fmt_i128(ir.0), fmt_i128(ir.1), fmt_i128(ir.2), fmt_i128(ir.3), fmt_i128(ir.4)
    );

    // Ties-to-even boundaries for u128/i128 -> f64/f32
    for (label, u, i, f) in [
        ("max", u128::MAX, i128::MIN, f64::INFINITY),
        ("tie_even_f64", (1u128 << 100) + (1u128 << 46), -((1i128 << 100) + (1i128 << 46)), f64::NEG_INFINITY),
        ("tie_above_f64", (1u128 << 100) + (1u128 << 46) + 1, -((1i128 << 100) + (1i128 << 46) + 1), 1.5e20),
        ("tie_odd_f64", (1u128 << 100) + (1u128 << 47) + (1u128 << 46), -((1i128 << 100) + (1i128 << 47) + (1i128 << 46)), -1.5e20),
        ("tie_even_f32", (1u128 << 50) + (1u128 << 25), -((1i128 << 50) + (1i128 << 25)), 0.0),
        ("tie_above_f32", (1u128 << 50) + (1u128 << 25) + 1, -((1i128 << 50) + (1i128 << 25) + 1), f64::NAN),
    ] {
        let r = int128_float_casts(u, i, f);
        println!(
            "i128_f_{label}={:016x} {:08x} {:016x} {:08x} {} {}",
            r.0.to_bits(), r.1.to_bits(), r.2.to_bits(), r.3.to_bits(), fmt_u128(r.4), fmt_i128(r.5)
        );
    }

    println!(
        "u128_match={} {} {} {}",
        u128_match(0), u128_match(2), u128_match(big_a), u128_match(5)
    );
    println!("generics_closures_fnptr={}", generics_closures_fnptr(10, 5));

    let mut arr_b = [1u32, 2, 3, 4, 5];
    let sub = array_subslice_patterns([10, 20, 30, 40, 50], &mut arr_b);
    println!("subslice={:?} {} {:?}", sub.0, sub.1, arr_b);

    println!("const_slices_and_refs={}", const_slices_and_refs());
    println!("promoted_borrows={}", promoted_borrows());
    println!("const_fn_ptr_entries={}", const_fn_ptr_entries());
    println!("niche_t={}", niche_enums(21, 9, true));
    println!("niche_f={}", niche_enums(21, 9, false));

    let mut arr = [10u32, 20, 30, 40, 50];
    let mut st = State::Empty;
    let r1 = enums_and_slices(&mut st, Dir::Pos, &mut arr);
    let r2 = enums_and_slices(&mut st, Dir::Neg, &mut arr);
    println!("enums_and_slices={} {} {:?}", r1, r2, arr);

    println!("loops_globals_repeat={}", loops_globals_repeat(1));
    println!("zst_wrapper={}", zst_wrapper(Wrapper { u: (), e: UnitStruct, v: 41 }));
    println!("explicit_panic_ok={}", explicit_panic(5));
    println!("drop_order={:?}", drop_order_complex());
}
"#;

const GO_TEST_SRC: &str = r#"package coreprobe

import (
	"fmt"
	"math"
	"os"
	"strings"
	"testing"
)

func fmtU128(v _fgU128) string {
	return fmt.Sprintf("%016x:%016x", v.hi, v.lo)
}

func fmtI128(v _fgI128) string {
	return fmt.Sprintf("%016x:%016x", v.hi, v.lo)
}

func fmtU32Slice(s []uint32) string {
	parts := make([]string, len(s))
	for i, v := range s {
		parts[i] = fmt.Sprintf("%d", v)
	}
	return "[" + strings.Join(parts, ", ") + "]"
}

func assertPanics(t *testing.T, name string, f func()) {
	t.Helper()
	defer func() {
		if r := recover(); r == nil {
			t.Fatalf("%s: expected panic, got none", name)
		}
	}()
	f()
}

func TestDifferential(t *testing.T) {
	var b strings.Builder
	p := func(format string, args ...any) {
		fmt.Fprintf(&b, format+"\n", args...)
	}

	p("arith_i32_pos=%d", Arith_i32(17, 5))
	p("arith_i32_neg=%d", Arith_i32(-17, 5))
	p("arith_u64_bits=%016x", Arith_u64_bits(0x123456789abcdef0, 0x0fedcba987654321, 5))
	bo1 := Bool_ops(false, true)
	p("bool_ft=(%t, %t, %t, %t, %t, %t, %t)", bo1.f0, bo1.f1, bo1.f2, bo1.f3, bo1.f4, bo1.f5, bo1.f6)
	bo2 := Bool_ops(true, false)
	p("bool_tf=(%t, %t, %t, %t, %t, %t, %t)", bo2.f0, bo2.f1, bo2.f2, bo2.f3, bo2.f4, bo2.f5, bo2.f6)
	p("shift_i32=%d", Shift_i32(-16, 2))
	ss := Shift_size_and_128(3, -16, _fgU128{lo: 4}, _fgI128{lo: 2})
	p("shift_size_128=(%d, %d, %d, %d)", ss.f0, ss.f1, ss.f2, ss.f3)
	szNan := Casts_f64_size(math.NaN())
	p("casts_f64_size_nan=(%d, %d)", szNan.f0, szNan.f1)
	szPinf := Casts_f64_size(math.Inf(1))
	p("casts_f64_size_pinf=(%d, %d)", szPinf.f0, szPinf.f1)
	szNinf := Casts_f64_size(math.Inf(-1))
	p("casts_f64_size_ninf=(%d, %d)", szNinf.f0, szNinf.f1)
	szFrac := Casts_f64_size(42.9)
	p("casts_f64_size_frac=(%d, %d)", szFrac.f0, szFrac.f1)
	cc := Const_casts_and_div0(false, 19)
	p("const_casts_div0=(%d, %d, %d, %d, %d, %d)", cc.f0, cc.f1, cc.f2, cc.f3, cc.f4, cc.f5)
	p("str_raw_ptr_cast=%t", Str_raw_ptr_cast([]uint8("abc")))
	p("use_view=%d", Use_view([]uint8{9, 8, 7}))
	p("x_fn=%d", X())
	p("reexported_add=%d", Priv_mod_reexported_add(35))

	c := Counter_new(10)
	Counter_inc(&c, 7)
	p("counter=%d", Counter_get(&c))

	f64Cases := []struct {
		label string
		val   float64
	}{
		{"nan", math.NaN()},
		{"pinf", math.Inf(1)},
		{"ninf", math.Inf(-1)},
		{"neg0", math.Copysign(0, -1)},
		{"u64_hi", 18446744073709551616.0},
		{"u64_below", 18446744073709549568.0},
		{"i64_lo", -9223372036854775808.0},
		{"i64_hi", 9223372036854775808.0},
		{"frac", 254.9},
	}
	for _, tc := range f64Cases {
		r := Casts_scalar(true, 'λ', tc.val)
		p("casts_scalar_%s=%d %d %d %d %d %d %d %s %s",
			tc.label, r.f0, r.f1, r.f2, r.f3, r.f4, r.f5, r.f6, fmtU128(r.f7), fmtI128(r.f8))
	}

	f32Cases := []struct {
		label string
		val   float32
	}{
		{"nan", float32(math.NaN())},
		{"pinf", float32(math.Inf(1))},
		{"ninf", float32(math.Inf(-1))},
		{"max", math.MaxFloat32},
		{"min", -math.MaxFloat32},
		{"frac", -127.7},
	}
	for _, tc := range f32Cases {
		r := Casts_f32_sat(tc.val)
		p("casts_f32_%s=%d %d %d %d %d %d %d %d %s %s",
			tc.label, r.f0, r.f1, r.f2, r.f3, r.f4, r.f5, r.f6, r.f7, fmtU128(r.f8), fmtI128(r.f9))
	}

	fo := Float_ops(7.5, 2.0, -7.0)
	p("float_ops=%016x %016x %08x", math.Float64bits(fo.f0), math.Float64bits(fo.f1), math.Float32bits(fo.f2))

	bigA := _fgU128{lo: 0xfedcba9876543210, hi: 0x123456789abcdef0}
	bigB := _fgU128{lo: 0x0000000011111111, hi: 0x0000000100000002}
	u1 := U128_arith(bigA, bigB, 5)
	p("u128_1=%s %s %s %s %s %s", fmtU128(u1.f0), fmtU128(u1.f1), fmtU128(u1.f2), fmtU128(u1.f3), fmtU128(u1.f4), fmtU128(u1.f5))
	u2 := U128_arith(_fgU128{lo: 7, hi: 5}, _fgU128{lo: 3, hi: 0}, 65)
	p("u128_2=%s %s %s %s %s %s", fmtU128(u2.f0), fmtU128(u2.f1), fmtU128(u2.f2), fmtU128(u2.f3), fmtU128(u2.f4), fmtU128(u2.f5))

	iA := _fgI128NegWrap(_fgI128{lo: 123456789, hi: 987654321})
	iB := _fgI128{lo: 1000003, hi: 7}
	ir := I128_arith(iA, iB, 70)
	p("i128=%s %s %s %s %s", fmtI128(ir.f0), fmtI128(ir.f1), fmtI128(ir.f2), fmtI128(ir.f3), fmtI128(ir.f4))

	u128Max := _fgU128{lo: ^uint64(0), hi: ^uint64(0)}
	i128Min := _fgI128{lo: 0, hi: 1 << 63}
	tieCases := []struct {
		label string
		u     _fgU128
		i     _fgI128
		f     float64
	}{
		{"max", u128Max, i128Min, math.Inf(1)},
		{"tie_even_f64", _fgU128{lo: 1 << 46, hi: 1 << 36}, _fgI128NegWrap(_fgI128{lo: 1 << 46, hi: 1 << 36}), math.Inf(-1)},
		{"tie_above_f64", _fgU128{lo: (1 << 46) + 1, hi: 1 << 36}, _fgI128NegWrap(_fgI128{lo: (1 << 46) + 1, hi: 1 << 36}), 1.5e20},
		{"tie_odd_f64", _fgU128{lo: (1 << 47) + (1 << 46), hi: 1 << 36}, _fgI128NegWrap(_fgI128{lo: (1 << 47) + (1 << 46), hi: 1 << 36}), -1.5e20},
		{"tie_even_f32", _fgU128{lo: (1 << 50) + (1 << 25), hi: 0}, _fgI128NegWrap(_fgI128{lo: (1 << 50) + (1 << 25), hi: 0}), 0.0},
		{"tie_above_f32", _fgU128{lo: (1 << 50) + (1 << 25) + 1, hi: 0}, _fgI128NegWrap(_fgI128{lo: (1 << 50) + (1 << 25) + 1, hi: 0}), math.NaN()},
	}
	for _, tc := range tieCases {
		r := Int128_float_casts(tc.u, tc.i, tc.f)
		p("i128_f_%s=%016x %08x %016x %08x %s %s",
			tc.label, math.Float64bits(r.f0), math.Float32bits(r.f1), math.Float64bits(r.f2), math.Float32bits(r.f3), fmtU128(r.f4), fmtI128(r.f5))
	}

	p("u128_match=%d %d %d %d", U128_match(_fgU128{}), U128_match(_fgU128{lo: 2}), U128_match(bigA), U128_match(_fgU128{lo: 5}))
	p("generics_closures_fnptr=%d", Generics_closures_fnptr(10, 5))

	arrB := [5]uint32{1, 2, 3, 4, 5}
	sub := Array_subslice_patterns([5]uint32{10, 20, 30, 40, 50}, &arrB)
	p("subslice=%s %d %s", fmtU32Slice(sub.f0[:]), sub.f1, fmtU32Slice(arrB[:]))

	p("const_slices_and_refs=%d", Const_slices_and_refs())
	p("promoted_borrows=%d", Promoted_borrows())
	p("const_fn_ptr_entries=%d", Const_fn_ptr_entries())
	p("niche_t=%d", Niche_enums(21, 9, true))
	p("niche_f=%d", Niche_enums(21, 9, false))

	arr := [5]uint32{10, 20, 30, 40, 50}
	st := State{tag: 0}
	r1 := Enums_and_slices(&st, Dir{tag: 7}, &arr)
	r2 := Enums_and_slices(&st, Dir{tag: -5}, &arr)
	p("enums_and_slices=%d %d %s", r1, r2, fmtU32Slice(arr[:]))

	p("loops_globals_repeat=%d", Loops_globals_repeat(1))
	p("zst_wrapper=%d", Zst_wrapper(Wrapper{f2: 41}))
	p("explicit_panic_ok=%d", Explicit_panic(5))
	drops := Drop_order_complex()
	p("drop_order=%s", fmtU32Slice(drops[:]))

	wantBytes, err := os.ReadFile("expected.txt")
	if err != nil {
		t.Fatalf("failed to read expected.txt: %v", err)
	}
	want := string(wantBytes)
	got := b.String()
	if got != want {
		t.Fatalf("differential output mismatch:\n--- WANT (native rustc) ---\n%s\n--- GOT (ferrugo Go) ---\n%s", want, got)
	}

	// Panic cases
	i128Max := _fgI128{lo: ^uint64(0), hi: (1 << 63) - 1}
	i128Neg1 := _fgI128{lo: ^uint64(0), hi: ^uint64(0)}
	assertPanics(t, "Add_u8_panic overflow", func() { Add_u8_panic(200, 56) })
	assertPanics(t, "Sub_u8_panic underflow", func() { Sub_u8_panic(10, 11) })
	assertPanics(t, "Mul_u8_panic overflow", func() { Mul_u8_panic(16, 16) })
	assertPanics(t, "Add_i8_panic overflow", func() { Add_i8_panic(127, 1) })
	assertPanics(t, "Add_i8_panic underflow", func() { Add_i8_panic(-128, -1) })
	assertPanics(t, "Sub_i8_panic(0, -128)", func() { Sub_i8_panic(0, -128) })
	assertPanics(t, "Mul_i8_panic(-128, -1)", func() { Mul_i8_panic(-128, -1) })
	assertPanics(t, "Mul_i8_panic(-1, -128)", func() { Mul_i8_panic(-1, -128) })
	assertPanics(t, "Mul_i8_panic(16, 8)", func() { Mul_i8_panic(16, 8) })
	assertPanics(t, "Neg_i8_panic(-128)", func() { Neg_i8_panic(-128) })
	assertPanics(t, "Div_i8_panic(-128, -1)", func() { Div_i8_panic(-128, -1) })
	assertPanics(t, "Div_i8_panic(1, 0)", func() { Div_i8_panic(1, 0) })
	assertPanics(t, "Rem_i8_panic(-128, -1)", func() { Rem_i8_panic(-128, -1) })
	assertPanics(t, "Shl_u32_panic neg", func() { Shl_u32_panic(1, -1) })
	assertPanics(t, "Shl_u32_panic 32", func() { Shl_u32_panic(1, 32) })
	assertPanics(t, "Shr_i32_panic 32", func() { Shr_i32_panic(-1, 32) })
	assertPanics(t, "i128 add overflow", func() { I128_panic_add(i128Max, _fgI128{lo: 1}) })
	assertPanics(t, "i128 mul MIN*-1", func() { I128_panic_mul(i128Min, i128Neg1) })
	assertPanics(t, "i128 div MIN/-1", func() { I128_panic_div(i128Min, i128Neg1) })
	assertPanics(t, "i128 neg MIN", func() { I128_panic_neg(i128Min) })
	assertPanics(t, "u128 shl hi!=0", func() { U128_panic_shl(_fgU128{lo: 1}, _fgU128{lo: 0, hi: 1}) })
	assertPanics(t, "u128 shl 128", func() { U128_panic_shl(_fgU128{lo: 1}, _fgU128{lo: 128, hi: 0}) })
	assertPanics(t, "i128 shr neg", func() { I128_panic_shr(_fgI128{lo: 8}, i128Neg1) })
	assertPanics(t, "Explicit_panic(0)", func() { Explicit_panic(0) })
}
"#;

const GO_EXTERNAL_TEST_SRC: &str = r#"package coreprobe_test

import (
	"coreprobe"
	"testing"
)

func TestExternalPackageExports(t *testing.T) {
	if got := coreprobe.Arith_i32(17, 5); got != (17+5)-(17*2)+(17/5)+(17%5)+(-5) {
		t.Fatalf("external Arith_i32 mismatch: %d", got)
	}
	if got := coreprobe.Priv_mod_reexported_add(10); got != 17 {
		t.Fatalf("external reexported_add mismatch: %d", got)
	}
	var c coreprobe.Counter = coreprobe.Counter_new(20)
	coreprobe.Counter_inc(&c, 22)
	if got := coreprobe.Counter_get(&c); got != 42 {
		t.Fatalf("external Counter methods mismatch: %d", got)
	}
	if got := coreprobe.X(); got != 1 {
		t.Fatalf("external X() mismatch: %d", got)
	}
	var v coreprobe.View = coreprobe.View_new([]uint8{9, 8, 7})
	if got := coreprobe.View_first(&v); got != 9 {
		t.Fatalf("external View methods mismatch: %d", got)
	}
}
"#;

const WRAP_RUST_SRC: &str = r#"
#![no_std]
#![forbid(unsafe_code)]

pub fn wrap_u8(a: u8, b: u8, sh: u32) -> (u8, u8, u8, u8, u8) {
    (a + b, a - b, a * b, a << sh, a >> sh)
}

pub fn wrap_i8(a: i8, b: i8, sh: i32) -> (i8, i8, i8, i8, i8, i8) {
    (a + b, a - b, a * b, -a, a << sh, a >> sh)
}

pub fn wrap_u128(a: u128, b: u128, sh: u32) -> (u128, u128, u128, u128, u128) {
    (a + b, a - b, a * b, a << sh, a >> sh)
}

pub fn wrap_i128(a: i128, b: i128, sh: i32) -> (i128, i128, i128, i128, i128, i128) {
    (a + b, a - b, a * b, -a, a << sh, a >> sh)
}

#[allow(arithmetic_overflow)]
pub fn wrap_consts(a: u32) -> (u8, i8, u32) {
    (200u8 + 100u8, -(-128i8), a << (-1i32))
}
"#;

const NATIVE_WRAP_DRIVER: &str = r#"
use wrapprobe::*;

fn fmt_u128(v: u128) -> String {
    format!("{:016x}:{:016x}", (v >> 64) as u64, v as u64)
}

fn fmt_i128(v: i128) -> String {
    fmt_u128(v as u128)
}

fn main() {
    let r1 = wrap_u8(200, 100, 10);
    println!("u8={} {} {} {} {}", r1.0, r1.1, r1.2, r1.3, r1.4);
    let r2 = wrap_i8(-128, -1, 11);
    println!("i8={} {} {} {} {} {}", r2.0, r2.1, r2.2, r2.3, r2.4, r2.5);
    let r3 = wrap_u128(u128::MAX, 5, 130);
    println!(
        "u128={} {} {} {} {}",
        fmt_u128(r3.0), fmt_u128(r3.1), fmt_u128(r3.2), fmt_u128(r3.3), fmt_u128(r3.4)
    );
    let r4 = wrap_i128(i128::MIN, -1, 131);
    println!(
        "i128={} {} {} {} {} {}",
        fmt_i128(r4.0), fmt_i128(r4.1), fmt_i128(r4.2), fmt_i128(r4.3), fmt_i128(r4.4), fmt_i128(r4.5)
    );
    let r5 = wrap_consts(3);
    println!("consts={} {} {}", r5.0, r5.1, r5.2);
}
"#;

const GO_WRAP_TEST_SRC: &str = r#"package wrapprobe

import (
	"fmt"
	"os"
	"strings"
	"testing"
)

func fmtU128(v _fgU128) string {
	return fmt.Sprintf("%016x:%016x", v.hi, v.lo)
}

func fmtI128(v _fgI128) string {
	return fmt.Sprintf("%016x:%016x", v.hi, v.lo)
}

func TestWrappingDifferential(t *testing.T) {
	var b strings.Builder
	r1 := Wrap_u8(200, 100, 10)
	fmt.Fprintf(&b, "u8=%d %d %d %d %d\n", r1.f0, r1.f1, r1.f2, r1.f3, r1.f4)
	r2 := Wrap_i8(-128, -1, 11)
	fmt.Fprintf(&b, "i8=%d %d %d %d %d %d\n", r2.f0, r2.f1, r2.f2, r2.f3, r2.f4, r2.f5)
	r3 := Wrap_u128(_fgU128{lo: ^uint64(0), hi: ^uint64(0)}, _fgU128{lo: 5}, 130)
	fmt.Fprintf(&b, "u128=%s %s %s %s %s\n", fmtU128(r3.f0), fmtU128(r3.f1), fmtU128(r3.f2), fmtU128(r3.f3), fmtU128(r3.f4))
	r4 := Wrap_i128(_fgI128{lo: 0, hi: 1 << 63}, _fgI128{lo: ^uint64(0), hi: ^uint64(0)}, 131)
	fmt.Fprintf(&b, "i128=%s %s %s %s %s %s\n", fmtI128(r4.f0), fmtI128(r4.f1), fmtI128(r4.f2), fmtI128(r4.f3), fmtI128(r4.f4), fmtI128(r4.f5))
	r5 := Wrap_consts(3)
	fmt.Fprintf(&b, "consts=%d %d %d\n", r5.f0, r5.f1, r5.f2)

	want, err := os.ReadFile("expected.txt")
	if err != nil {
		t.Fatalf("failed to read expected.txt: %v", err)
	}
	if b.String() != string(want) {
		t.Fatalf("wrapping mismatch:\nwant:\n%s\ngot:\n%s", string(want), b.String())
	}
}
"#;

fn run_differential_probe(
    crate_name: &str,
    rust_src: &str,
    native_driver_src: &str,
    go_test_src: &str,
    extra_go_test: Option<(&str, &str)>,
    rustc_flags: &[&str],
) -> String {
    let dir = TempDir::new(crate_name);
    let rs_path = dir.path().join(format!("{crate_name}.rs"));
    let ullbc_path = dir.path().join(format!("{crate_name}.ullbc"));
    let go_path = dir.path().join(format!("{crate_name}.go"));
    let go_test_path = dir.path().join(format!("{crate_name}_test.go"));
    let go_mod_path = dir.path().join("go.mod");

    std::fs::write(&rs_path, rust_src).unwrap();

    let expected = run_native_rust_driver(
        dir.path(),
        crate_name,
        &rs_path,
        native_driver_src,
        rustc_flags,
    );
    std::fs::write(dir.path().join("expected.txt"), &expected).unwrap();

    run_charon(
        &rs_path,
        &ullbc_path,
        &["--ullbc", "--no-dedup-serialized-ast"],
        rustc_flags,
    );

    let json = std::fs::read_to_string(&ullbc_path).unwrap();
    let go_src = ferrugo::transpile_json(&json).unwrap_or_else(|e| panic!("ferrugo failed: {e}"));

    std::fs::write(&go_path, &go_src).unwrap();
    std::fs::write(&go_test_path, go_test_src).unwrap();
    if let Some((filename, src)) = extra_go_test {
        std::fs::write(dir.path().join(filename), src).unwrap();
    }
    std::fs::write(&go_mod_path, format!("module {crate_name}\n\ngo 1.18\n")).unwrap();

    let vet = Command::new("go")
        .args(["vet", "./..."])
        .current_dir(dir.path())
        .output()
        .expect("failed to execute go vet");
    assert!(
        vet.status.success(),
        "go vet failed:\nstdout:\n{}\nstderr:\n{}\ngenerated go:\n{}",
        String::from_utf8_lossy(&vet.stdout),
        String::from_utf8_lossy(&vet.stderr),
        go_src
    );

    let test = Command::new("go")
        .args(["test", "-v", "./..."])
        .current_dir(dir.path())
        .output()
        .expect("failed to execute go test");
    assert!(
        test.status.success(),
        "go test failed:\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&test.stdout),
        String::from_utf8_lossy(&test.stderr)
    );

    go_src
}

fn expect_reject(
    dir: &Path,
    name: &str,
    rust_src: &str,
    charon_flags: &[&str],
    expected_any: &[&str],
) {
    let rs_path = dir.join(format!("{name}.rs"));
    let out_path = dir.join(format!("{name}.out"));
    std::fs::write(&rs_path, rust_src).unwrap();
    run_charon(&rs_path, &out_path, charon_flags, &[]);
    let err = ferrugo::transpile_json(&std::fs::read_to_string(&out_path).unwrap())
        .expect_err(&format!("{name}: expected transpile error"));
    assert!(
        expected_any.iter().any(|s| err.contains(s)),
        "{name}: expected error containing one of {expected_any:?}, got: {err}"
    );
}

#[test]
fn differential_semantics() {
    let go_src = run_differential_probe(
        "coreprobe",
        CORE_RUST_SRC,
        NATIVE_CORE_DRIVER,
        GO_TEST_SRC,
        Some(("external_test.go", GO_EXTERNAL_TEST_SRC)),
        &[],
    );
    assert!(
        !go_src.contains("func C_U32(")
            && !go_src.contains("func S_TABLE(")
            && !go_src.contains("func Counter_ZERO("),
        "pub const/static initializer leaked into Go exports:\n{go_src}"
    );
}

#[test]
fn differential_overflow_checks_off() {
    run_differential_probe(
        "wrapprobe",
        WRAP_RUST_SRC,
        NATIVE_WRAP_DRIVER,
        GO_WRAP_TEST_SRC,
        None,
        &["-C", "overflow-checks=off"],
    );
}

#[test]
fn rejects_out_of_scope_inputs() {
    let dir = TempDir::new("rejects");
    let ullbc = &["--ullbc", "--no-dedup-serialized-ast"];
    let simple = "#![no_std]\n#![forbid(unsafe_code)]\npub fn f(a: u32) -> u32 { a + 1 }\n";

    expect_reject(
        dir.path(),
        "core_call",
        "#![no_std]\n#![forbid(unsafe_code)]\npub fn f(a: u32, b: u32) -> u32 { a.wrapping_add(b) }\n",
        ullbc,
        &["wrapping_add"],
    );
    expect_reject(
        dir.path(),
        "dedup",
        simple,
        &["--ullbc"],
        &["--no-dedup-serialized-ast"],
    );
    expect_reject(
        dir.path(),
        "llbc",
        simple,
        &["--no-dedup-serialized-ast"],
        &["--ullbc"],
    );
    expect_reject(
        dir.path(),
        "dyn_trait",
        "#![no_std]\n#![forbid(unsafe_code)]\npub trait T { fn get(&self) -> u32; }\npub fn f(x: &dyn T) -> u32 { x.get() }\n",
        ullbc,
        &["dyn Trait", "unmonomorphized"],
    );
    expect_reject(
        dir.path(),
        "dst_struct",
        "#![no_std]\n#![forbid(unsafe_code)]\npub struct Pkt { pub len: u32, pub data: [u8] }\n",
        ullbc,
        &["unsized type"],
    );
    expect_reject(
        dir.path(),
        "ptr_cmp",
        "#![no_std]\n#![forbid(unsafe_code)]\npub fn f(a: &u32, b: &u32) -> bool { (a as *const u32) < (b as *const u32) }\n",
        ullbc,
        &["ordering comparison"],
    );
    expect_reject(
        dir.path(),
        "slice_eq",
        "#![no_std]\n#![forbid(unsafe_code)]\npub fn f(a: &[u8], b: &[u8]) -> bool { (a as *const [u8]) == (b as *const [u8]) }\n",
        ullbc,
        &["equality comparison"],
    );
    expect_reject(
        dir.path(),
        "coll",
        "#![no_std]\n#![forbid(unsafe_code)]\npub fn m_f() -> u32 { 1 }\npub mod m { pub fn f() -> u32 { 2 } }\n",
        ullbc,
        &["collision"],
    );
    expect_reject(
        dir.path(),
        "cyclic_statics",
        "#![no_std]\n#![forbid(unsafe_code)]\npub struct N { pub v: u32, pub n: &'static N }\nstatic A: N = N { v: 1, n: &B };\nstatic B: N = N { v: 2, n: &A };\npub fn f() -> u32 { A.v }\n",
        ullbc,
        &["cyclic global initialization"],
    );
}
