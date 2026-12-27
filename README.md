# ferrugo

> *ferrūgō* (Latin, noun): iron rust. Literally *rust*, ending in *go*.

A minimal Rust-to-Go transpiler for `#![no_std]`, `no_alloc`, `#![forbid(unsafe_code)]` crates with no `core` calls.

`ferrugo` reads monomorphized ULLBC JSON from Charon and outputs Go 1.18+ using only the Go standard library.

## Usage

```bash
charon rustc \
  --sysroot default \
  --ullbc \
  --monomorphize \
  --precise-drops \
  --desugar-drops \
  --reconstruct-panic-calls \
  --reconstruct-asserts \
  --reconstruct-fallible-operations \
  --reconstruct-matches \
  --erase-body-lifetimes \
  --hide-marker-traits \
  --no-dedup-serialized-ast \
  --dest-file crate.ullbc \
  -- --crate-type=lib src/lib.rs

ferrugo < crate.ullbc > crate.go
```

`ferrugo [INPUT] [-o OUTPUT]` reads from `INPUT` (default stdin, or `-`) and writes to `OUTPUT` (default stdout).

See [SPEC.md](SPEC.md) for details.
