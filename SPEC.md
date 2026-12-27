# Specification

`ferrugo` translates monomorphized Charon ULLBC directly into Go 1.18+. Generated Go is not meant to be idiomatic; the priority is a small, predictable transpiler that preserves Rust semantics.

## Input

Expects a Charon `.ullbc` file built with `--ullbc`, `--monomorphize`, `--no-dedup-serialized-ast`, `--sysroot default`, drop desugaring, and panic/assert/fallible/match reconstruction (see [README.md](README.md)). Use Charon's default `--consts initializers`; `--consts values` lowers promoted borrows to `MaybeUninit` and raw bytes, which `ferrugo` rejects.

## Lowering

- **Locals and CFG.** Every local `i` is declared at the top of the Go function as `var v{i} <T>` (`v0` is the return slot, `v1..vN` copy parameters). Reachable basic blocks emit sequentially with `bb{k}:` labels where jumped to, using `goto`, `switch`, `return`, and `panic`.
- **Panics.** Unwind edges are ignored. Normal exits run desugared `Drop` glue; panics abort via Go `panic` without running `Drop` (`panic = "abort"`).
- **Zero-sized types.** `()`, empty structs, empty tuples, and `!` map to `struct{}`.
- **Pointers, slices, and `str`.** Sized pointers and references map to `*T`; slice pointers and references map to `[]T`. `str` lowers identically to `[u8]` (`[]uint8`). Array-to-slice unsizing lowers to `(*p)[:]`; fixed-size array subslice patterns use `*(*[K]T)(b[f:t])`.
- **Enums.** Non-empty enums lower to a struct with a `tag` discriminant and one nested struct field `v{i}` per variant with fields, so mutable borrows into payloads take `&p.v{i}.f{j}` in place.
- **Globals.** Reachable constants and statics lower to package-level `var g{id}` initialized in `init()` in topological dependency order. Float constants emit from IEEE-754 bit patterns.

## Exports

Internal declarations use numeric IDs (`t{id}`, `f{id}`, `g{id}`). Reachability starts from crate-exported local non-generic functions and types (honoring `pub use` and ignoring `pub` items inside private modules or functions). Re-exported items keep their defining module path.

Exported Go symbols:

- Free `pub fn`s as `Mod_name`
- Inherent `impl` methods on exported non-generic types as `Type_method`
- Exported local non-generic types as `type Name = t{id}`

Struct fields, enum layouts, `const`/`static` items, 128-bit integer types, tuples, `Option`/`Result`, and monomorphized generic types remain package-private. External Go packages use exported structs as opaque handles through their exported functions and methods, or place Go glue inside the generated package. Name collisions are errors.

## Runtime Helpers

Only helpers referenced by the crate are emitted (using `math` and `math/bits` when needed):

- **128-bit integers.** `u128` and `i128` lower to `struct { lo, hi uint64 }` with helpers for arithmetic, shifts, comparisons, and float casts.
- **Primitive semantics.** Checked arithmetic and shifts (`OverflowMode::Panic`), wrapping shift-count masking, compiler-generated `add`/`sub`/`mul_with_overflow` intrinsics, saturating float-to-integer casts, and runtime wrappers for overflowing or div-by-zero constant expressions.

## Unsupported

`ferrugo` returns an error for:

- Reachable `core` functions, extern functions, or unrecognized intrinsics
- `dyn Trait`, custom unsized DST structs, `union`, and `Box`
- `f16`, `f128`, and inline assembly
- Pointer ordering (`<`, `<=`, `>`, `>=`), fat-pointer or function-pointer equality, pointer byte offsets, transmutes, and `RawMemory` constants
- Unmonomorphized generics, structured LLBC, deduplicated ASTs, cyclic global initializers, and export name collisions
