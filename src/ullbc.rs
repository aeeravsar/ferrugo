#![allow(dead_code)]

use serde::de::{self, Deserializer, IgnoredAny};
use serde::Deserialize;

#[derive(Debug, Deserialize)]
pub struct CrateData {
    pub translated: TranslatedCrate,
    #[serde(default)]
    pub has_errors: bool,
}

#[derive(Debug, Deserialize)]
pub struct TranslatedCrate {
    pub crate_name: String,
    #[serde(default)]
    pub type_decls: Vec<Option<TypeDecl>>,
    #[serde(default)]
    pub fun_decls: Vec<Option<FunDecl>>,
    #[serde(default)]
    pub global_decls: Vec<Option<GlobalDecl>>,
}

/// Wrapper for Charon's deduplicated AST nodes (`Untagged` vs `Value`/`Deduplicated`).
#[derive(Debug, Clone)]
pub struct Untagged<T>(pub T);

impl<'de, T: Deserialize<'de>> Deserialize<'de> for Untagged<T> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        enum Raw<T> {
            Untagged(T),
            Value(IgnoredAny, IgnoredAny),
            Deduplicated(IgnoredAny),
        }
        match Raw::<T>::deserialize(deserializer)? {
            Raw::Untagged(v) => Ok(Untagged(v)),
            Raw::Value(_, _) | Raw::Deduplicated(_) => Err(de::Error::custom(
                "input uses deduplicated AST; re-run charon with --no-dedup-serialized-ast",
            )),
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct ItemMeta {
    pub name: Vec<PathElem>,
    #[serde(default)]
    pub is_local: bool,
    #[serde(default)]
    pub attr_info: AttrInfo,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct AttrInfo {
    #[serde(default)]
    pub exported: bool,
}

#[derive(Debug, Clone, Deserialize)]
pub enum PathElem {
    Ident(String, u32),
    Impl(ImplElem),
    Monomorphized(serde_json::Value),
    Instantiated(RegionBinder<GenericParams>),
    Builtin(BuiltinPathElem, u32),
}

#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
pub enum ImplElem {
    Ty {
        #[serde(rename = "Ty")]
        ty: RegionBinder<Ty>,
    },
    Other(serde_json::Value),
}

#[derive(Debug, Clone, Deserialize)]
pub enum BuiltinPathElem {
    Tuple(usize),
    Str,
    PromotedConst,
    DropGlue,
    #[serde(other)]
    Other,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct GenericParams {
    #[serde(default)]
    pub types: Vec<serde_json::Value>,
    #[serde(default)]
    pub const_generics: Vec<serde_json::Value>,
}

impl GenericParams {
    pub fn has_monomorphizable_params(&self) -> bool {
        !self.types.is_empty() || !self.const_generics.is_empty()
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct TypeDecl {
    pub item_meta: ItemMeta,
    #[serde(default)]
    pub generics: GenericParams,
    pub kind: TypeDeclKind,
}

#[derive(Debug, Clone, Deserialize)]
pub enum TypeDeclKind {
    Struct(Vec<Field>),
    Enum(Vec<Variant>),
    Union(Vec<Field>),
    Opaque,
    Alias(Ty),
    Error(serde_json::Value),
}

#[derive(Debug, Clone, Deserialize)]
pub struct Field {
    pub ty: Ty,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Variant {
    pub fields: Vec<Field>,
    pub discriminant: IntegerValue,
}

#[derive(Debug, Clone, Deserialize)]
pub struct GlobalDecl {
    pub item_meta: ItemMeta,
    pub ty: Ty,
    pub value: Option<ConstantExpr>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct FunDecl {
    pub item_meta: ItemMeta,
    #[serde(default)]
    pub generics: GenericParams,
    pub signature: FunSig,
    pub body: Body,
}

#[derive(Debug, Clone, Deserialize)]
pub struct FunSig {
    pub inputs: Vec<Ty>,
    pub output: Ty,
}

#[derive(Debug, Clone, Deserialize)]
pub enum Body {
    Unstructured(ExprBody),
    Structured(serde_json::Value),
    TargetDispatch(serde_json::Value),
    Extern { symbol: String },
    Intrinsic { name: String },
    Opaque,
    Missing,
    Error(serde_json::Value),
}

#[derive(Debug, Clone, Deserialize)]
pub struct ExprBody {
    pub locals: Locals,
    pub body: Vec<BlockData>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Locals {
    pub arg_count: usize,
    pub locals: Vec<Local>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Local {
    pub index: usize,
    pub ty: Ty,
}

#[derive(Debug, Clone, Deserialize)]
pub struct BlockData {
    pub statements: Vec<Statement>,
    pub terminator: Terminator,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Statement {
    pub kind: StatementKind,
}

#[derive(Debug, Clone, Deserialize)]
pub enum StatementKind {
    Assign(Place, Box<Rvalue>),
    SetDiscriminant(Place, usize),
    StorageLive(usize),
    StorageDead(usize),
    PlaceMention(Place),
    Borrowck(serde_json::Value),
    Assert { assert: Box<AssertData> },
    Nop,
}

#[derive(Debug, Clone, Deserialize)]
pub struct AssertData {
    pub cond: Operand,
    pub expected: bool,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Terminator {
    pub kind: TerminatorKind,
}

#[derive(Debug, Clone, Deserialize)]
pub enum TerminatorKind {
    Goto {
        target: usize,
    },
    Switch {
        data: SwitchData,
        branches: Vec<usize>,
    },
    Call {
        call: Call,
        dest: Place,
        target: usize,
    },
    Drop {
        place: Place,
        fn_ptr: FnPtr,
        target: usize,
    },
    DropEmptyBox {},
    InlineAsm(serde_json::Value),
    Assert {
        assert: AssertData,
        target: usize,
    },
    Panic {},
    UnwindTerminate(serde_json::Value, serde_json::Value),
    UnwindResume,
    Return,
    UndefinedBehavior,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SwitchData {
    pub scrutinee: SwitchScrutinee,
    pub branches: Vec<(ConstantExpr, usize)>,
    pub fallback: Option<usize>,
}

#[derive(Debug, Clone, Deserialize)]
pub enum SwitchScrutinee {
    Value(Operand),
    Discriminant(Place),
}

#[derive(Debug, Clone, Deserialize)]
pub struct Call {
    pub func: FnOperand,
    pub args: Vec<Operand>,
}

#[derive(Debug, Clone, Deserialize)]
pub enum FnOperand {
    Regular(FnPtr),
    Dynamic(Box<Operand>, serde_json::Value),
}

#[derive(Debug, Clone, Deserialize)]
pub struct FnPtr {
    pub kind: FnPtrKind,
}

#[derive(Debug, Clone, Deserialize)]
pub enum FnPtrKind {
    Fun(usize),
    Trait(serde_json::Value, String, usize),
}

#[derive(Debug, Clone, Deserialize)]
pub struct Place {
    pub kind: PlaceKind,
    pub ty: Ty,
}

#[derive(Debug, Clone, Deserialize)]
pub enum PlaceKind {
    Local(usize),
    Global(GlobalDeclRef),
    Projection(Box<Place>, ProjectionElem),
}

#[derive(Debug, Clone, Deserialize)]
pub struct GlobalDeclRef {
    pub id: usize,
}

#[derive(Debug, Clone, Deserialize)]
pub enum ProjectionElem {
    Deref,
    Field(Option<usize>, usize),
    PtrMetadata,
    Index {
        offset: Box<Operand>,
        from_end: bool,
    },
    Subslice {
        from: Box<Operand>,
        to: Box<Operand>,
        from_end: bool,
    },
    Offset {},
}

#[derive(Debug, Clone, Deserialize)]
pub enum Operand {
    Copy(Place, serde_json::Value),
    Read(Place),
    Move(Place),
    Const(ConstantExpr),
}

#[derive(Debug, Clone, Deserialize)]
pub enum Rvalue {
    Use(Operand, serde_json::Value),
    Ref {
        place: Place,
    },
    RawPtr {
        place: Place,
    },
    BinaryOp(BinOp, Operand, Operand),
    UnaryOp(UnOp, Operand),
    NullaryOp(serde_json::Value),
    Discriminant(Place),
    Aggregate(AggregateKind, Vec<Operand>),
    Repeat {
        operand: Operand,
        count: ConstantExpr,
    },
    Len(Place, Ty, Option<ConstantExpr>),
}

#[derive(Debug, Clone, Deserialize)]
pub enum AggregateKind {
    Adt(TypeDeclRef, Option<usize>, Option<usize>),
    Array(Ty, Box<ConstantExpr>, serde_json::Value),
    RawPtr(Ty, serde_json::Value),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub enum OverflowMode {
    Panic,
    UB,
    Wrap,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub enum BinOp {
    BitXor,
    BitAnd,
    BitOr,
    Eq,
    Lt,
    Le,
    Ne,
    Ge,
    Gt,
    Add(OverflowMode),
    Sub(OverflowMode),
    Mul(OverflowMode),
    Div(OverflowMode),
    Rem(OverflowMode),
    Shl(OverflowMode),
    Shr(OverflowMode),
    Cmp,
}

#[derive(Debug, Clone, Deserialize)]
pub enum UnOp {
    Not,
    Neg(OverflowMode),
    Cast(CastKind),
    VTableLookup(serde_json::Value, serde_json::Value),
}

#[derive(Debug, Clone, Deserialize)]
pub enum CastKind {
    Scalar(ScalarTy),
    RawPtr(Ty),
    PtrExposeProvenance(IntegerTy),
    PtrWithExposedProvenance(Ty),
    FnDefToFnPtr,
    FnPtrToUnsafe,
    Subtype(Ty),
    Unsize(Ty, serde_json::Value, serde_json::Value),
    Transmute(Ty),
    BoxDerefTransmute(Ty),
    Concretize(Ty, serde_json::Value),
}

pub type Ty = Untagged<TyKind>;

#[derive(Debug, Clone, Deserialize)]
pub enum TyKind {
    Scalar(ScalarTy),
    Array(Box<Ty>, Box<ConstantExpr>, serde_json::Value),
    Slice(Box<Ty>, serde_json::Value),
    Adt(TypeDeclRef),
    Ref(serde_json::Value, Box<Ty>, serde_json::Value),
    RawPtr(Box<Ty>, serde_json::Value),
    FnDef(RegionBinder<FnPtr>),
    FnPtr(RegionBinder<Box<FunSig>>),
    DynTrait(serde_json::Value),
    Pattern(Box<Ty>, serde_json::Value),
    Never,
    TypeVar(serde_json::Value),
    TraitType(serde_json::Value, serde_json::Value, serde_json::Value),
    PtrMetadata(Box<Ty>),
    Error(serde_json::Value),
}

#[derive(Debug, Clone, Deserialize)]
pub struct RegionBinder<T> {
    pub skip_binder: T,
}

#[derive(Debug, Clone, Deserialize)]
pub struct TypeDeclRef {
    pub id: usize,
    #[serde(default)]
    pub builtin: Option<BuiltinTy>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub enum BuiltinTy {
    Str,
    #[serde(other)]
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub enum ScalarTy {
    Integer(IntegerTy),
    Float(FloatTy),
    Bool,
    Char,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub enum IntegerTy {
    Signed(IntTy),
    Unsigned(UIntTy),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub enum IntTy {
    Isize,
    I8,
    I16,
    I32,
    I64,
    I128,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub enum UIntTy {
    Usize,
    U8,
    U16,
    U32,
    U64,
    U128,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub enum FloatTy {
    F16,
    F32,
    F64,
    F128,
}

pub type ConstantExpr = Untagged<ConstantExprInner>;

#[derive(Debug, Clone, Deserialize)]
pub struct ConstantExprInner {
    pub kind: ConstantExprKind,
    pub ty: Ty,
}

#[derive(Debug, Clone, Deserialize)]
pub enum ConstantExprKind {
    Bool(bool),
    Integer(IntegerValue),
    Char(char),
    Float(FloatValue),
    Adt(Option<usize>, Vec<ConstantExpr>),
    Array(Vec<ConstantExpr>),
    Ref(GlobalPlace, serde_json::Value),
    Ptr(serde_json::Value, GlobalPlace, serde_json::Value),
    Str(String),
    ByteStr(Vec<u8>),
    FnDef(FnPtr),
    FnPtr(FnPtr),
    Cast(Box<ConstantExpr>, CastKind),
    PtrNoProvenance(serde_json::Value),
    ExternSymbol(String),
    TypeId(Ty),
    RawMemory(serde_json::Value),
    Var(serde_json::Value),
    Global(GlobalDeclRef),
    Call(FnPtr, Vec<ConstantExpr>),
    TraitConst(serde_json::Value, serde_json::Value),
    VTableRef(serde_json::Value),
    Discriminant(TypeDeclRef, usize),
    Repeat {
        value: Box<ConstantExpr>,
        count: Box<ConstantExpr>,
    },
    SizeOf(Ty),
    AlignOf(Ty),
    OffsetOf(TypeDeclRef, Option<usize>, usize),
    Opaque(String),
}

#[derive(Debug, Clone, Deserialize)]
pub struct GlobalPlace {
    pub kind: GlobalPlaceKind,
    pub ty: Ty,
}

#[derive(Debug, Clone, Deserialize)]
pub enum GlobalPlaceKind {
    Global(GlobalProvenance),
    Value(Box<ConstantExpr>),
    Projection(Box<GlobalPlace>, GlobalProjectionElem),
}

#[derive(Debug, Clone, Deserialize)]
pub enum GlobalProvenance {
    Global(GlobalDeclRef),
    Function(FnPtr, Box<Ty>),
    TypeId(Box<Ty>),
}

#[derive(Debug, Clone, Deserialize)]
pub enum GlobalProjectionElem {
    Field(Option<usize>, usize),
    Index(IntegerValue),
    Subslice {
        from: IntegerValue,
        to: IntegerValue,
    },
    Offset {},
}

#[derive(Debug, Clone, Deserialize)]
pub enum IntegerValue {
    Signed(IntTy, String),
    Unsigned(UIntTy, String),
}

#[derive(Debug, Clone, Deserialize)]
pub struct FloatValue {
    pub bits: String,
    pub ty: FloatTy,
}

impl IntegerTy {
    pub fn is_signed(self) -> bool {
        matches!(self, IntegerTy::Signed(_))
    }

    pub fn is_128(self) -> bool {
        matches!(
            self,
            IntegerTy::Signed(IntTy::I128) | IntegerTy::Unsigned(UIntTy::U128)
        )
    }

    pub fn go_type(self) -> &'static str {
        match self {
            IntegerTy::Signed(IntTy::Isize) => "int",
            IntegerTy::Signed(IntTy::I8) => "int8",
            IntegerTy::Signed(IntTy::I16) => "int16",
            IntegerTy::Signed(IntTy::I32) => "int32",
            IntegerTy::Signed(IntTy::I64) => "int64",
            IntegerTy::Signed(IntTy::I128) => "_fgI128",
            IntegerTy::Unsigned(UIntTy::Usize) => "uint",
            IntegerTy::Unsigned(UIntTy::U8) => "uint8",
            IntegerTy::Unsigned(UIntTy::U16) => "uint16",
            IntegerTy::Unsigned(UIntTy::U32) => "uint32",
            IntegerTy::Unsigned(UIntTy::U64) => "uint64",
            IntegerTy::Unsigned(UIntTy::U128) => "_fgU128",
        }
    }
}

impl IntegerValue {
    pub fn ty(&self) -> IntegerTy {
        match self {
            IntegerValue::Signed(t, _) => IntegerTy::Signed(*t),
            IntegerValue::Unsigned(t, _) => IntegerTy::Unsigned(*t),
        }
    }

    pub fn as_usize(&self) -> Result<usize, String> {
        match self {
            IntegerValue::Unsigned(_, s) => s
                .parse::<usize>()
                .map_err(|e| format!("invalid unsigned constant `{s}`: {e}")),
            IntegerValue::Signed(_, s) => s
                .parse::<usize>()
                .map_err(|e| format!("invalid non-negative constant `{s}`: {e}")),
        }
    }
}

pub fn format_item_name(name: &[PathElem]) -> String {
    let mut parts = Vec::new();
    for elem in name {
        match elem {
            PathElem::Ident(s, _) => parts.push(s.clone()),
            PathElem::Builtin(BuiltinPathElem::Tuple(n), _) => parts.push(format!("tuple{n}")),
            PathElem::Builtin(BuiltinPathElem::Str, _) => parts.push("str".to_string()),
            PathElem::Builtin(BuiltinPathElem::PromotedConst, idx) => {
                parts.push(format!("promoted#{idx}"))
            }
            PathElem::Builtin(BuiltinPathElem::DropGlue, _) => parts.push("drop_glue".to_string()),
            PathElem::Builtin(BuiltinPathElem::Other, _) => parts.push("<builtin>".to_string()),
            PathElem::Impl(_) => parts.push("<impl>".to_string()),
            PathElem::Monomorphized(_) | PathElem::Instantiated(_) => {
                parts.push("<mono>".to_string())
            }
        }
    }
    parts.join("::")
}
