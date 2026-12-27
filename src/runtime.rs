use std::collections::BTreeSet;

/// Individual Go runtime helpers emitted on demand with transitive dependency resolution.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Helper {
    Val,
    Unsigned,
    Signed,
    Int,
    AddOvfU,
    AddPanicU,
    SubOvfU,
    SubPanicU,
    MulOvfU,
    MulPanicU,
    AddOvfS,
    AddPanicS,
    SubOvfS,
    SubPanicS,
    MulOvfS,
    MulPanicS,
    NegPanicS,
    DivPanicS,
    RemPanicS,
    ShlPanicU,
    ShrPanicU,
    ShlPanicS,
    ShrPanicS,
    FloatToU,
    FloatToUsize,
    FloatToS,
    FloatToIsize,
    U128Type,
    I128Type,
    Shift128U,
    Shift128I,
    I128FromI64,
    U128FromI64,
    U128Not,
    I128Not,
    U128And,
    U128Or,
    U128Xor,
    I128And,
    I128Or,
    I128Xor,
    U128Cmp,
    I128Cmp,
    U128AddOvf,
    U128AddWrap,
    U128AddPanic,
    U128SubOvf,
    U128SubWrap,
    U128SubPanic,
    U128MulOvf,
    U128MulWrap,
    U128MulPanic,
    U128ShlWrap,
    U128ShlPanic,
    U128ShrWrap,
    U128ShrPanic,
    U128DivRem,
    U128Div,
    U128Rem,
    I128NegWrap,
    I128NegPanic,
    I128Abs,
    I128AddOvf,
    I128AddWrap,
    I128AddPanic,
    I128SubOvf,
    I128SubWrap,
    I128SubPanic,
    I128MulOvf,
    I128MulWrap,
    I128MulPanic,
    I128ShlWrap,
    I128ShlPanic,
    I128ShrWrap,
    I128ShrPanic,
    I128DivRem,
    I128DivPanic,
    I128DivWrap,
    I128RemPanic,
    I128RemWrap,
    U128ToF64,
    I128ToF64,
    U128ToF32,
    I128ToF32,
    FloatToU128,
    FloatToI128,
}

struct HelperSpec {
    deps: &'static [Helper],
    import_math: bool,
    import_bits: bool,
    code: &'static str,
}

/// Tracks which Go helpers and stdlib imports are needed by the emitted crate
/// so unused helpers and imports are never emitted.
#[derive(Debug, Default)]
pub struct RuntimeNeeds {
    pub import_math: bool,
    pub import_bits: bool,
    helpers: BTreeSet<Helper>,
}

impl RuntimeNeeds {
    pub fn need(&mut self, h: Helper) {
        if !self.helpers.insert(h) {
            return;
        }
        let spec = helper_spec(h);
        if spec.import_math {
            self.import_math = true;
        }
        if spec.import_bits {
            self.import_bits = true;
        }
        for &dep in spec.deps {
            self.need(dep);
        }
    }

    pub fn emit_imports(&self, out: &mut String) {
        if !self.import_math && !self.import_bits {
            return;
        }
        out.push_str("import (\n");
        if self.import_math {
            out.push_str("\t\"math\"\n");
        }
        if self.import_bits {
            out.push_str("\t\"math/bits\"\n");
        }
        out.push_str(")\n\n");
    }

    pub fn emit_helpers(&self, out: &mut String) {
        for &h in &self.helpers {
            out.push_str(helper_spec(h).code);
            out.push('\n');
        }
    }
}

fn helper_spec(h: Helper) -> HelperSpec {
    use Helper::*;
    match h {
        Val => HelperSpec {
            deps: &[],
            import_math: false,
            import_bits: false,
            code: "func _fgV[T any](x T) T { return x }\n",
        },
        Unsigned => HelperSpec {
            deps: &[],
            import_math: false,
            import_bits: false,
            code: "type _fgUnsigned interface {\n\t~uint | ~uint8 | ~uint16 | ~uint32 | ~uint64\n}\n",
        },
        Signed => HelperSpec {
            deps: &[],
            import_math: false,
            import_bits: false,
            code: "type _fgSigned interface {\n\t~int | ~int8 | ~int16 | ~int32 | ~int64\n}\n",
        },
        Int => HelperSpec {
            deps: &[],
            import_math: false,
            import_bits: false,
            code: "type _fgInt interface {\n\t~int | ~int8 | ~int16 | ~int32 | ~int64 | ~uint | ~uint8 | ~uint16 | ~uint32 | ~uint64\n}\n",
        },
        AddOvfU => HelperSpec {
            deps: &[Unsigned],
            import_math: false,
            import_bits: false,
            code: "func _fgAddOvfU[T _fgUnsigned](a, b T) (T, bool) {\n\tr := a + b\n\treturn r, r < a\n}\n",
        },
        AddPanicU => HelperSpec {
            deps: &[AddOvfU],
            import_math: false,
            import_bits: false,
            code: "func _fgAddPanicU[T _fgUnsigned](a, b T) T {\n\tr, ovf := _fgAddOvfU(a, b)\n\tif ovf {\n\t\tpanic(\"attempt to add with overflow\")\n\t}\n\treturn r\n}\n",
        },
        SubOvfU => HelperSpec {
            deps: &[Unsigned],
            import_math: false,
            import_bits: false,
            code: "func _fgSubOvfU[T _fgUnsigned](a, b T) (T, bool) {\n\treturn a - b, a < b\n}\n",
        },
        SubPanicU => HelperSpec {
            deps: &[SubOvfU],
            import_math: false,
            import_bits: false,
            code: "func _fgSubPanicU[T _fgUnsigned](a, b T) T {\n\tr, ovf := _fgSubOvfU(a, b)\n\tif ovf {\n\t\tpanic(\"attempt to subtract with overflow\")\n\t}\n\treturn r\n}\n",
        },
        MulOvfU => HelperSpec {
            deps: &[Unsigned],
            import_math: false,
            import_bits: false,
            code: "func _fgMulOvfU[T _fgUnsigned](a, b T) (T, bool) {\n\tif a == 0 || b == 0 {\n\t\treturn 0, false\n\t}\n\tr := a * b\n\treturn r, r/a != b\n}\n",
        },
        MulPanicU => HelperSpec {
            deps: &[MulOvfU],
            import_math: false,
            import_bits: false,
            code: "func _fgMulPanicU[T _fgUnsigned](a, b T) T {\n\tr, ovf := _fgMulOvfU(a, b)\n\tif ovf {\n\t\tpanic(\"attempt to multiply with overflow\")\n\t}\n\treturn r\n}\n",
        },
        AddOvfS => HelperSpec {
            deps: &[Signed],
            import_math: false,
            import_bits: false,
            code: "func _fgAddOvfS[T _fgSigned](a, b T) (T, bool) {\n\tr := a + b\n\treturn r, (b > 0 && r < a) || (b < 0 && r > a)\n}\n",
        },
        AddPanicS => HelperSpec {
            deps: &[AddOvfS],
            import_math: false,
            import_bits: false,
            code: "func _fgAddPanicS[T _fgSigned](a, b T) T {\n\tr, ovf := _fgAddOvfS(a, b)\n\tif ovf {\n\t\tpanic(\"attempt to add with overflow\")\n\t}\n\treturn r\n}\n",
        },
        SubOvfS => HelperSpec {
            deps: &[Signed],
            import_math: false,
            import_bits: false,
            code: "func _fgSubOvfS[T _fgSigned](a, b T) (T, bool) {\n\tr := a - b\n\treturn r, (b < 0 && r < a) || (b > 0 && r > a)\n}\n",
        },
        SubPanicS => HelperSpec {
            deps: &[SubOvfS],
            import_math: false,
            import_bits: false,
            code: "func _fgSubPanicS[T _fgSigned](a, b T) T {\n\tr, ovf := _fgSubOvfS(a, b)\n\tif ovf {\n\t\tpanic(\"attempt to subtract with overflow\")\n\t}\n\treturn r\n}\n",
        },
        MulOvfS => HelperSpec {
            deps: &[Signed],
            import_math: false,
            import_bits: false,
            code: "func _fgMulOvfS[T _fgSigned](a, b T) (T, bool) {\n\tif a == 0 || b == 0 {\n\t\treturn 0, false\n\t}\n\tr := a * b\n\tif (a == -1 && b < 0 && -b == b) || (b == -1 && a < 0 && -a == a) {\n\t\treturn r, true\n\t}\n\treturn r, r/a != b\n}\n",
        },
        MulPanicS => HelperSpec {
            deps: &[MulOvfS],
            import_math: false,
            import_bits: false,
            code: "func _fgMulPanicS[T _fgSigned](a, b T) T {\n\tr, ovf := _fgMulOvfS(a, b)\n\tif ovf {\n\t\tpanic(\"attempt to multiply with overflow\")\n\t}\n\treturn r\n}\n",
        },
        NegPanicS => HelperSpec {
            deps: &[Signed],
            import_math: false,
            import_bits: false,
            code: "func _fgNegPanicS[T _fgSigned](a T) T {\n\tif a < 0 && -a == a {\n\t\tpanic(\"attempt to negate with overflow\")\n\t}\n\treturn -a\n}\n",
        },
        DivPanicS => HelperSpec {
            deps: &[Signed],
            import_math: false,
            import_bits: false,
            code: "func _fgDivPanicS[T _fgSigned](a, b T) T {\n\tif b == 0 {\n\t\tpanic(\"attempt to divide by zero\")\n\t}\n\tif a < 0 && -a == a && b == -1 {\n\t\tpanic(\"attempt to divide with overflow\")\n\t}\n\treturn a / b\n}\n",
        },
        RemPanicS => HelperSpec {
            deps: &[Signed],
            import_math: false,
            import_bits: false,
            code: "func _fgRemPanicS[T _fgSigned](a, b T) T {\n\tif b == 0 {\n\t\tpanic(\"attempt to calculate the remainder with a divisor of zero\")\n\t}\n\tif a < 0 && -a == a && b == -1 {\n\t\tpanic(\"attempt to calculate the remainder with overflow\")\n\t}\n\treturn a % b\n}\n",
        },
        ShlPanicU => HelperSpec {
            deps: &[Unsigned, Int],
            import_math: false,
            import_bits: false,
            code: "func _fgShlPanicU[T _fgUnsigned, S _fgInt](a T, s S, width uint64) T {\n\tif s < 0 || uint64(s) >= width {\n\t\tpanic(\"attempt to shift left with overflow\")\n\t}\n\treturn a << uint(s)\n}\n",
        },
        ShrPanicU => HelperSpec {
            deps: &[Unsigned, Int],
            import_math: false,
            import_bits: false,
            code: "func _fgShrPanicU[T _fgUnsigned, S _fgInt](a T, s S, width uint64) T {\n\tif s < 0 || uint64(s) >= width {\n\t\tpanic(\"attempt to shift right with overflow\")\n\t}\n\treturn a >> uint(s)\n}\n",
        },
        ShlPanicS => HelperSpec {
            deps: &[Signed, Int],
            import_math: false,
            import_bits: false,
            code: "func _fgShlPanicS[T _fgSigned, S _fgInt](a T, s S, width uint64) T {\n\tif s < 0 || uint64(s) >= width {\n\t\tpanic(\"attempt to shift left with overflow\")\n\t}\n\treturn a << uint(s)\n}\n",
        },
        ShrPanicS => HelperSpec {
            deps: &[Signed, Int],
            import_math: false,
            import_bits: false,
            code: "func _fgShrPanicS[T _fgSigned, S _fgInt](a T, s S, width uint64) T {\n\tif s < 0 || uint64(s) >= width {\n\t\tpanic(\"attempt to shift right with overflow\")\n\t}\n\treturn a >> uint(s)\n}\n",
        },
        FloatToU => HelperSpec {
            deps: &[Unsigned],
            import_math: true,
            import_bits: false,
            code: "func _fgFloatToU[T _fgUnsigned](x, hi float64, max T) T {\n\tif math.IsNaN(x) || x <= 0 {\n\t\treturn 0\n\t}\n\tif x >= hi {\n\t\treturn max\n\t}\n\treturn T(x)\n}\n",
        },
        FloatToUsize => HelperSpec {
            deps: &[FloatToU],
            import_math: true,
            import_bits: true,
            code: "func _fgFloatToUsize(x float64) uint {\n\tif bits.UintSize == 64 {\n\t\treturn uint(_fgFloatToU[uint64](x, 18446744073709551616.0, math.MaxUint64))\n\t}\n\treturn uint(_fgFloatToU[uint32](x, 4294967295.0, math.MaxUint32))\n}\n",
        },
        FloatToS => HelperSpec {
            deps: &[Signed],
            import_math: true,
            import_bits: false,
            code: "func _fgFloatToS[T _fgSigned](x, lo, hi float64, min, max T) T {\n\tif math.IsNaN(x) {\n\t\treturn 0\n\t}\n\tif x <= lo {\n\t\treturn min\n\t}\n\tif x >= hi {\n\t\treturn max\n\t}\n\treturn T(x)\n}\n",
        },
        FloatToIsize => HelperSpec {
            deps: &[FloatToS],
            import_math: true,
            import_bits: true,
            code: "func _fgFloatToIsize(x float64) int {\n\tif bits.UintSize == 64 {\n\t\treturn int(_fgFloatToS[int64](x, -9223372036854775808.0, 9223372036854775808.0, math.MinInt64, math.MaxInt64))\n\t}\n\treturn int(_fgFloatToS[int32](x, -2147483648.0, 2147483647.0, math.MinInt32, math.MaxInt32))\n}\n",
        },
        U128Type => HelperSpec {
            deps: &[],
            import_math: false,
            import_bits: false,
            code: "type _fgU128 struct {\n\tlo uint64\n\thi uint64\n}\n",
        },
        I128Type => HelperSpec {
            deps: &[],
            import_math: false,
            import_bits: false,
            code: "type _fgI128 struct {\n\tlo uint64\n\thi uint64\n}\n",
        },
        Shift128U => HelperSpec {
            deps: &[U128Type],
            import_math: false,
            import_bits: false,
            code: "func _fgShift128U(s _fgU128) int64 {\n\tif s.hi != 0 || s.lo >= 128 {\n\t\treturn -1\n\t}\n\treturn int64(s.lo)\n}\n",
        },
        Shift128I => HelperSpec {
            deps: &[I128Type],
            import_math: false,
            import_bits: false,
            code: "func _fgShift128I(s _fgI128) int64 {\n\tif s.hi != 0 || s.lo >= 128 {\n\t\treturn -1\n\t}\n\treturn int64(s.lo)\n}\n",
        },
        I128FromI64 => HelperSpec {
            deps: &[I128Type],
            import_math: false,
            import_bits: false,
            code: "func _fgI128FromI64(x int64) _fgI128 {\n\treturn _fgI128{lo: uint64(x), hi: uint64(x >> 63)}\n}\n",
        },
        U128FromI64 => HelperSpec {
            deps: &[U128Type],
            import_math: false,
            import_bits: false,
            code: "func _fgU128FromI64(x int64) _fgU128 {\n\treturn _fgU128{lo: uint64(x), hi: uint64(x >> 63)}\n}\n",
        },
        U128Not => HelperSpec {
            deps: &[U128Type],
            import_math: false,
            import_bits: false,
            code: "func _fgU128Not(a _fgU128) _fgU128 { return _fgU128{lo: ^a.lo, hi: ^a.hi} }\n",
        },
        I128Not => HelperSpec {
            deps: &[I128Type],
            import_math: false,
            import_bits: false,
            code: "func _fgI128Not(a _fgI128) _fgI128 { return _fgI128{lo: ^a.lo, hi: ^a.hi} }\n",
        },
        U128And => HelperSpec {
            deps: &[U128Type],
            import_math: false,
            import_bits: false,
            code: "func _fgU128And(a, b _fgU128) _fgU128 { return _fgU128{lo: a.lo & b.lo, hi: a.hi & b.hi} }\n",
        },
        U128Or => HelperSpec {
            deps: &[U128Type],
            import_math: false,
            import_bits: false,
            code: "func _fgU128Or(a, b _fgU128) _fgU128 { return _fgU128{lo: a.lo | b.lo, hi: a.hi | b.hi} }\n",
        },
        U128Xor => HelperSpec {
            deps: &[U128Type],
            import_math: false,
            import_bits: false,
            code: "func _fgU128Xor(a, b _fgU128) _fgU128 { return _fgU128{lo: a.lo ^ b.lo, hi: a.hi ^ b.hi} }\n",
        },
        I128And => HelperSpec {
            deps: &[I128Type],
            import_math: false,
            import_bits: false,
            code: "func _fgI128And(a, b _fgI128) _fgI128 { return _fgI128{lo: a.lo & b.lo, hi: a.hi & b.hi} }\n",
        },
        I128Or => HelperSpec {
            deps: &[I128Type],
            import_math: false,
            import_bits: false,
            code: "func _fgI128Or(a, b _fgI128) _fgI128 { return _fgI128{lo: a.lo | b.lo, hi: a.hi | b.hi} }\n",
        },
        I128Xor => HelperSpec {
            deps: &[I128Type],
            import_math: false,
            import_bits: false,
            code: "func _fgI128Xor(a, b _fgI128) _fgI128 { return _fgI128{lo: a.lo ^ b.lo, hi: a.hi ^ b.hi} }\n",
        },
        U128Cmp => HelperSpec {
            deps: &[U128Type],
            import_math: false,
            import_bits: false,
            code: "func _fgU128Cmp(a, b _fgU128) int8 {\n\tif a.hi < b.hi {\n\t\treturn -1\n\t}\n\tif a.hi > b.hi {\n\t\treturn 1\n\t}\n\tif a.lo < b.lo {\n\t\treturn -1\n\t}\n\tif a.lo > b.lo {\n\t\treturn 1\n\t}\n\treturn 0\n}\n",
        },
        I128Cmp => HelperSpec {
            deps: &[I128Type],
            import_math: false,
            import_bits: false,
            code: "func _fgI128Cmp(a, b _fgI128) int8 {\n\tah, bh := int64(a.hi), int64(b.hi)\n\tif ah < bh {\n\t\treturn -1\n\t}\n\tif ah > bh {\n\t\treturn 1\n\t}\n\tif a.lo < b.lo {\n\t\treturn -1\n\t}\n\tif a.lo > b.lo {\n\t\treturn 1\n\t}\n\treturn 0\n}\n",
        },
        U128AddOvf => HelperSpec {
            deps: &[U128Type],
            import_math: false,
            import_bits: true,
            code: "func _fgU128AddOvf(a, b _fgU128) (_fgU128, bool) {\n\tlo, c := bits.Add64(a.lo, b.lo, 0)\n\thi, ovf := bits.Add64(a.hi, b.hi, c)\n\treturn _fgU128{lo: lo, hi: hi}, ovf != 0\n}\n",
        },
        U128AddWrap => HelperSpec {
            deps: &[U128AddOvf],
            import_math: false,
            import_bits: false,
            code: "func _fgU128AddWrap(a, b _fgU128) _fgU128 {\n\tr, _ := _fgU128AddOvf(a, b)\n\treturn r\n}\n",
        },
        U128AddPanic => HelperSpec {
            deps: &[U128AddOvf],
            import_math: false,
            import_bits: false,
            code: "func _fgU128AddPanic(a, b _fgU128) _fgU128 {\n\tr, ovf := _fgU128AddOvf(a, b)\n\tif ovf {\n\t\tpanic(\"attempt to add with overflow\")\n\t}\n\treturn r\n}\n",
        },
        U128SubOvf => HelperSpec {
            deps: &[U128Type],
            import_math: false,
            import_bits: true,
            code: "func _fgU128SubOvf(a, b _fgU128) (_fgU128, bool) {\n\tlo, brw := bits.Sub64(a.lo, b.lo, 0)\n\thi, ovf := bits.Sub64(a.hi, b.hi, brw)\n\treturn _fgU128{lo: lo, hi: hi}, ovf != 0\n}\n",
        },
        U128SubWrap => HelperSpec {
            deps: &[U128SubOvf],
            import_math: false,
            import_bits: false,
            code: "func _fgU128SubWrap(a, b _fgU128) _fgU128 {\n\tr, _ := _fgU128SubOvf(a, b)\n\treturn r\n}\n",
        },
        U128SubPanic => HelperSpec {
            deps: &[U128SubOvf],
            import_math: false,
            import_bits: false,
            code: "func _fgU128SubPanic(a, b _fgU128) _fgU128 {\n\tr, ovf := _fgU128SubOvf(a, b)\n\tif ovf {\n\t\tpanic(\"attempt to subtract with overflow\")\n\t}\n\treturn r\n}\n",
        },
        U128MulOvf => HelperSpec {
            deps: &[U128Type],
            import_math: false,
            import_bits: true,
            code: "func _fgU128MulOvf(a, b _fgU128) (_fgU128, bool) {\n\thi0, lo := bits.Mul64(a.lo, b.lo)\n\tp1h, p1l := bits.Mul64(a.lo, b.hi)\n\tp2h, p2l := bits.Mul64(a.hi, b.lo)\n\ts1, c1 := bits.Add64(hi0, p1l, 0)\n\thi, c2 := bits.Add64(s1, p2l, 0)\n\tovf := (a.hi != 0 && b.hi != 0) || p1h != 0 || p2h != 0 || c1 != 0 || c2 != 0\n\treturn _fgU128{lo: lo, hi: hi}, ovf\n}\n",
        },
        U128MulWrap => HelperSpec {
            deps: &[U128MulOvf],
            import_math: false,
            import_bits: false,
            code: "func _fgU128MulWrap(a, b _fgU128) _fgU128 {\n\tr, _ := _fgU128MulOvf(a, b)\n\treturn r\n}\n",
        },
        U128MulPanic => HelperSpec {
            deps: &[U128MulOvf],
            import_math: false,
            import_bits: false,
            code: "func _fgU128MulPanic(a, b _fgU128) _fgU128 {\n\tr, ovf := _fgU128MulOvf(a, b)\n\tif ovf {\n\t\tpanic(\"attempt to multiply with overflow\")\n\t}\n\treturn r\n}\n",
        },
        U128ShlWrap => HelperSpec {
            deps: &[U128Type],
            import_math: false,
            import_bits: false,
            code: "func _fgU128ShlWrap(a _fgU128, n uint) _fgU128 {\n\tn &= 127\n\tif n == 0 {\n\t\treturn a\n\t}\n\tif n < 64 {\n\t\treturn _fgU128{lo: a.lo << n, hi: (a.hi << n) | (a.lo >> (64 - n))}\n\t}\n\treturn _fgU128{lo: 0, hi: a.lo << (n - 64)}\n}\n",
        },
        U128ShlPanic => HelperSpec {
            deps: &[U128ShlWrap, Int],
            import_math: false,
            import_bits: false,
            code: "func _fgU128ShlPanic[S _fgInt](a _fgU128, s S) _fgU128 {\n\tif s < 0 || uint64(s) >= 128 {\n\t\tpanic(\"attempt to shift left with overflow\")\n\t}\n\treturn _fgU128ShlWrap(a, uint(s))\n}\n",
        },
        U128ShrWrap => HelperSpec {
            deps: &[U128Type],
            import_math: false,
            import_bits: false,
            code: "func _fgU128ShrWrap(a _fgU128, n uint) _fgU128 {\n\tn &= 127\n\tif n == 0 {\n\t\treturn a\n\t}\n\tif n < 64 {\n\t\treturn _fgU128{lo: (a.lo >> n) | (a.hi << (64 - n)), hi: a.hi >> n}\n\t}\n\treturn _fgU128{lo: a.hi >> (n - 64), hi: 0}\n}\n",
        },
        U128ShrPanic => HelperSpec {
            deps: &[U128ShrWrap, Int],
            import_math: false,
            import_bits: false,
            code: "func _fgU128ShrPanic[S _fgInt](a _fgU128, s S) _fgU128 {\n\tif s < 0 || uint64(s) >= 128 {\n\t\tpanic(\"attempt to shift right with overflow\")\n\t}\n\treturn _fgU128ShrWrap(a, uint(s))\n}\n",
        },
        U128DivRem => HelperSpec {
            deps: &[U128Type, U128Cmp, U128ShlWrap, U128ShrWrap, U128SubWrap],
            import_math: false,
            import_bits: true,
            code: "func _fgU128DivRem(a, b _fgU128) (_fgU128, _fgU128) {\n\tif b.hi == 0 && b.lo == 0 {\n\t\tpanic(\"attempt to divide by zero\")\n\t}\n\tif b.hi == 0 {\n\t\tqHi, rem := bits.Div64(0, a.hi, b.lo)\n\t\tqLo, rem := bits.Div64(rem, a.lo, b.lo)\n\t\treturn _fgU128{lo: qLo, hi: qHi}, _fgU128{lo: rem, hi: 0}\n\t}\n\tif _fgU128Cmp(a, b) < 0 {\n\t\treturn _fgU128{}, a\n\t}\n\tshift := bits.Len64(a.hi) - bits.Len64(b.hi)\n\td := _fgU128ShlWrap(b, uint(shift))\n\trem := a\n\tvar q uint64\n\tfor i := shift; i >= 0; i-- {\n\t\tif _fgU128Cmp(rem, d) >= 0 {\n\t\t\trem = _fgU128SubWrap(rem, d)\n\t\t\tq |= uint64(1) << uint(i)\n\t\t}\n\t\td = _fgU128ShrWrap(d, 1)\n\t}\n\treturn _fgU128{lo: q, hi: 0}, rem\n}\n",
        },
        U128Div => HelperSpec {
            deps: &[U128DivRem],
            import_math: false,
            import_bits: false,
            code: "func _fgU128Div(a, b _fgU128) _fgU128 {\n\tq, _ := _fgU128DivRem(a, b)\n\treturn q\n}\n",
        },
        U128Rem => HelperSpec {
            deps: &[U128DivRem],
            import_math: false,
            import_bits: false,
            code: "func _fgU128Rem(a, b _fgU128) _fgU128 {\n\t_, r := _fgU128DivRem(a, b)\n\treturn r\n}\n",
        },
        I128NegWrap => HelperSpec {
            deps: &[I128Type],
            import_math: false,
            import_bits: true,
            code: "func _fgI128NegWrap(a _fgI128) _fgI128 {\n\tlo, brw := bits.Sub64(0, a.lo, 0)\n\thi, _ := bits.Sub64(0, a.hi, brw)\n\treturn _fgI128{lo: lo, hi: hi}\n}\n",
        },
        I128NegPanic => HelperSpec {
            deps: &[I128NegWrap],
            import_math: false,
            import_bits: false,
            code: "func _fgI128NegPanic(a _fgI128) _fgI128 {\n\tif a.lo == 0 && a.hi == 1<<63 {\n\t\tpanic(\"attempt to negate with overflow\")\n\t}\n\treturn _fgI128NegWrap(a)\n}\n",
        },
        I128Abs => HelperSpec {
            deps: &[I128NegWrap, U128Type],
            import_math: false,
            import_bits: false,
            code: "func _fgI128Abs(a _fgI128) _fgU128 {\n\tif a.hi>>63 != 0 {\n\t\tn := _fgI128NegWrap(a)\n\t\treturn _fgU128{lo: n.lo, hi: n.hi}\n\t}\n\treturn _fgU128{lo: a.lo, hi: a.hi}\n}\n",
        },
        I128AddOvf => HelperSpec {
            deps: &[I128Type],
            import_math: false,
            import_bits: true,
            code: "func _fgI128AddOvf(a, b _fgI128) (_fgI128, bool) {\n\tlo, c := bits.Add64(a.lo, b.lo, 0)\n\thi, _ := bits.Add64(a.hi, b.hi, c)\n\tovf := ((a.hi ^ hi) & (b.hi ^ hi)) >> 63 != 0\n\treturn _fgI128{lo: lo, hi: hi}, ovf\n}\n",
        },
        I128AddWrap => HelperSpec {
            deps: &[I128AddOvf],
            import_math: false,
            import_bits: false,
            code: "func _fgI128AddWrap(a, b _fgI128) _fgI128 {\n\tr, _ := _fgI128AddOvf(a, b)\n\treturn r\n}\n",
        },
        I128AddPanic => HelperSpec {
            deps: &[I128AddOvf],
            import_math: false,
            import_bits: false,
            code: "func _fgI128AddPanic(a, b _fgI128) _fgI128 {\n\tr, ovf := _fgI128AddOvf(a, b)\n\tif ovf {\n\t\tpanic(\"attempt to add with overflow\")\n\t}\n\treturn r\n}\n",
        },
        I128SubOvf => HelperSpec {
            deps: &[I128Type],
            import_math: false,
            import_bits: true,
            code: "func _fgI128SubOvf(a, b _fgI128) (_fgI128, bool) {\n\tlo, brw := bits.Sub64(a.lo, b.lo, 0)\n\thi, _ := bits.Sub64(a.hi, b.hi, brw)\n\tovf := ((a.hi ^ b.hi) & (a.hi ^ hi)) >> 63 != 0\n\treturn _fgI128{lo: lo, hi: hi}, ovf\n}\n",
        },
        I128SubWrap => HelperSpec {
            deps: &[I128SubOvf],
            import_math: false,
            import_bits: false,
            code: "func _fgI128SubWrap(a, b _fgI128) _fgI128 {\n\tr, _ := _fgI128SubOvf(a, b)\n\treturn r\n}\n",
        },
        I128SubPanic => HelperSpec {
            deps: &[I128SubOvf],
            import_math: false,
            import_bits: false,
            code: "func _fgI128SubPanic(a, b _fgI128) _fgI128 {\n\tr, ovf := _fgI128SubOvf(a, b)\n\tif ovf {\n\t\tpanic(\"attempt to subtract with overflow\")\n\t}\n\treturn r\n}\n",
        },
        I128MulOvf => HelperSpec {
            deps: &[I128Type, I128Abs, U128MulWrap, U128MulOvf],
            import_math: false,
            import_bits: false,
            code: "func _fgI128MulOvf(a, b _fgI128) (_fgI128, bool) {\n\traw := _fgU128MulWrap(_fgU128{lo: a.lo, hi: a.hi}, _fgU128{lo: b.lo, hi: b.hi})\n\tres := _fgI128{lo: raw.lo, hi: raw.hi}\n\tif (a.lo == 0 && a.hi == 0) || (b.lo == 0 && b.hi == 0) {\n\t\treturn _fgI128{}, false\n\t}\n\tnegRes := ((a.hi ^ b.hi) >> 63) != 0\n\tprod, uOvf := _fgU128MulOvf(_fgI128Abs(a), _fgI128Abs(b))\n\tif uOvf {\n\t\treturn res, true\n\t}\n\tif negRes {\n\t\tovf := prod.hi > 1<<63 || (prod.hi == 1<<63 && prod.lo != 0)\n\t\treturn res, ovf\n\t}\n\treturn res, prod.hi >= 1<<63\n}\n",
        },
        I128MulWrap => HelperSpec {
            deps: &[I128Type, U128MulWrap],
            import_math: false,
            import_bits: false,
            code: "func _fgI128MulWrap(a, b _fgI128) _fgI128 {\n\traw := _fgU128MulWrap(_fgU128{lo: a.lo, hi: a.hi}, _fgU128{lo: b.lo, hi: b.hi})\n\treturn _fgI128{lo: raw.lo, hi: raw.hi}\n}\n",
        },
        I128MulPanic => HelperSpec {
            deps: &[I128MulOvf],
            import_math: false,
            import_bits: false,
            code: "func _fgI128MulPanic(a, b _fgI128) _fgI128 {\n\tr, ovf := _fgI128MulOvf(a, b)\n\tif ovf {\n\t\tpanic(\"attempt to multiply with overflow\")\n\t}\n\treturn r\n}\n",
        },
        I128ShlWrap => HelperSpec {
            deps: &[I128Type, U128ShlWrap],
            import_math: false,
            import_bits: false,
            code: "func _fgI128ShlWrap(a _fgI128, n uint) _fgI128 {\n\tr := _fgU128ShlWrap(_fgU128{lo: a.lo, hi: a.hi}, n)\n\treturn _fgI128{lo: r.lo, hi: r.hi}\n}\n",
        },
        I128ShlPanic => HelperSpec {
            deps: &[I128ShlWrap, Int],
            import_math: false,
            import_bits: false,
            code: "func _fgI128ShlPanic[S _fgInt](a _fgI128, s S) _fgI128 {\n\tif s < 0 || uint64(s) >= 128 {\n\t\tpanic(\"attempt to shift left with overflow\")\n\t}\n\treturn _fgI128ShlWrap(a, uint(s))\n}\n",
        },
        I128ShrWrap => HelperSpec {
            deps: &[I128Type],
            import_math: false,
            import_bits: false,
            code: "func _fgI128ShrWrap(a _fgI128, n uint) _fgI128 {\n\tn &= 127\n\tif n == 0 {\n\t\treturn a\n\t}\n\tif n < 64 {\n\t\treturn _fgI128{\n\t\t\tlo: (a.lo >> n) | (a.hi << (64 - n)),\n\t\t\thi: uint64(int64(a.hi) >> n),\n\t\t}\n\t}\n\tsign := uint64(int64(a.hi) >> 63)\n\treturn _fgI128{\n\t\tlo: uint64(int64(a.hi) >> (n - 64)),\n\t\thi: sign,\n\t}\n}\n",
        },
        I128ShrPanic => HelperSpec {
            deps: &[I128ShrWrap, Int],
            import_math: false,
            import_bits: false,
            code: "func _fgI128ShrPanic[S _fgInt](a _fgI128, s S) _fgI128 {\n\tif s < 0 || uint64(s) >= 128 {\n\t\tpanic(\"attempt to shift right with overflow\")\n\t}\n\treturn _fgI128ShrWrap(a, uint(s))\n}\n",
        },
        I128DivRem => HelperSpec {
            deps: &[I128Type, I128Abs, I128NegWrap, U128DivRem],
            import_math: false,
            import_bits: false,
            code: "func _fgI128DivRem(a, b _fgI128, checkOvf bool) (_fgI128, _fgI128) {\n\tif b.lo == 0 && b.hi == 0 {\n\t\tpanic(\"attempt to divide by zero\")\n\t}\n\tif a.lo == 0 && a.hi == 1<<63 && b.lo == ^uint64(0) && b.hi == ^uint64(0) {\n\t\tif checkOvf {\n\t\t\tpanic(\"attempt to divide with overflow\")\n\t\t}\n\t\treturn a, _fgI128{}\n\t}\n\tuq, ur := _fgU128DivRem(_fgI128Abs(a), _fgI128Abs(b))\n\tq := _fgI128{lo: uq.lo, hi: uq.hi}\n\tr := _fgI128{lo: ur.lo, hi: ur.hi}\n\tif ((a.hi ^ b.hi) >> 63) != 0 {\n\t\tq = _fgI128NegWrap(q)\n\t}\n\tif (a.hi >> 63) != 0 {\n\t\tr = _fgI128NegWrap(r)\n\t}\n\treturn q, r\n}\n",
        },
        I128DivPanic => HelperSpec {
            deps: &[I128DivRem],
            import_math: false,
            import_bits: false,
            code: "func _fgI128DivPanic(a, b _fgI128) _fgI128 {\n\tq, _ := _fgI128DivRem(a, b, true)\n\treturn q\n}\n",
        },
        I128DivWrap => HelperSpec {
            deps: &[I128DivRem],
            import_math: false,
            import_bits: false,
            code: "func _fgI128DivWrap(a, b _fgI128) _fgI128 {\n\tq, _ := _fgI128DivRem(a, b, false)\n\treturn q\n}\n",
        },
        I128RemPanic => HelperSpec {
            deps: &[I128DivRem],
            import_math: false,
            import_bits: false,
            code: "func _fgI128RemPanic(a, b _fgI128) _fgI128 {\n\t_, r := _fgI128DivRem(a, b, true)\n\treturn r\n}\n",
        },
        I128RemWrap => HelperSpec {
            deps: &[I128DivRem],
            import_math: false,
            import_bits: false,
            code: "func _fgI128RemWrap(a, b _fgI128) _fgI128 {\n\t_, r := _fgI128DivRem(a, b, false)\n\treturn r\n}\n",
        },
        U128ToF64 => HelperSpec {
            deps: &[U128Type],
            import_math: true,
            import_bits: true,
            code: "func _fgU128ToF64(a _fgU128) float64 {\n\tif a.hi == 0 {\n\t\treturn float64(a.lo)\n\t}\n\ts := uint(bits.Len64(a.hi))\n\tvar top uint64\n\tif s == 64 {\n\t\ttop = a.hi\n\t\tif a.lo != 0 {\n\t\t\ttop |= 1\n\t\t}\n\t} else {\n\t\ttop = (a.hi << (64 - s)) | (a.lo >> s)\n\t\tif (a.lo << (64 - s)) != 0 {\n\t\t\ttop |= 1\n\t\t}\n\t}\n\treturn math.Ldexp(float64(top), int(s))\n}\n",
        },
        I128ToF64 => HelperSpec {
            deps: &[I128Abs, U128ToF64],
            import_math: false,
            import_bits: false,
            code: "func _fgI128ToF64(a _fgI128) float64 {\n\tif a.hi>>63 != 0 {\n\t\treturn -_fgU128ToF64(_fgI128Abs(a))\n\t}\n\treturn _fgU128ToF64(_fgU128{lo: a.lo, hi: a.hi})\n}\n",
        },
        U128ToF32 => HelperSpec {
            deps: &[U128Type, U128ShrWrap, U128ShlWrap],
            import_math: true,
            import_bits: true,
            code: "func _fgU128ToF32(a _fgU128) float32 {\n\tif a.hi == 0 && a.lo <= 0xffffffff {\n\t\treturn float32(uint32(a.lo))\n\t}\n\tvar totalBits int\n\tif a.hi != 0 {\n\t\ttotalBits = 64 + bits.Len64(a.hi)\n\t} else {\n\t\ttotalBits = bits.Len64(a.lo)\n\t}\n\tshift := uint(totalBits - 32)\n\tshifted := _fgU128ShrWrap(a, shift)\n\ttop := uint32(shifted.lo)\n\trem := _fgU128ShlWrap(a, 128-shift)\n\tif rem.lo != 0 || rem.hi != 0 {\n\t\ttop |= 1\n\t}\n\treturn float32(math.Ldexp(float64(float32(top)), int(shift)))\n}\n",
        },
        I128ToF32 => HelperSpec {
            deps: &[I128Abs, U128ToF32],
            import_math: false,
            import_bits: false,
            code: "func _fgI128ToF32(a _fgI128) float32 {\n\tif a.hi>>63 != 0 {\n\t\treturn -_fgU128ToF32(_fgI128Abs(a))\n\t}\n\treturn _fgU128ToF32(_fgU128{lo: a.lo, hi: a.hi})\n}\n",
        },
        FloatToU128 => HelperSpec {
            deps: &[U128Type],
            import_math: true,
            import_bits: false,
            code: "func _fgFloatToU128(x float64) _fgU128 {\n\tif math.IsNaN(x) || x <= 0 {\n\t\treturn _fgU128{}\n\t}\n\tif x >= math.Ldexp(1, 128) {\n\t\treturn _fgU128{lo: ^uint64(0), hi: ^uint64(0)}\n\t}\n\tx = math.Trunc(x)\n\thi := uint64(math.Ldexp(x, -64))\n\tlo := uint64(x - math.Ldexp(float64(hi), 64))\n\treturn _fgU128{lo: lo, hi: hi}\n}\n",
        },
        FloatToI128 => HelperSpec {
            deps: &[I128NegWrap, FloatToU128],
            import_math: true,
            import_bits: false,
            code: "func _fgFloatToI128(x float64) _fgI128 {\n\tif math.IsNaN(x) {\n\t\treturn _fgI128{}\n\t}\n\tif x <= -math.Ldexp(1, 127) {\n\t\treturn _fgI128{lo: 0, hi: 1 << 63}\n\t}\n\tif x >= math.Ldexp(1, 127) {\n\t\treturn _fgI128{lo: ^uint64(0), hi: (1 << 63) - 1}\n\t}\n\tif x < 0 {\n\t\tu := _fgFloatToU128(-x)\n\t\treturn _fgI128NegWrap(_fgI128{lo: u.lo, hi: u.hi})\n\t}\n\tu := _fgFloatToU128(x)\n\treturn _fgI128{lo: u.lo, hi: u.hi}\n}\n",
        },
    }
}
