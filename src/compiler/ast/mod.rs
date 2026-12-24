use crate::common::SourceLocation;

/// The field name of a `name: value` call argument and where it is written.
pub type NamedArgument = (String, SourceLocation);

/// A function parameter and the location of its name.
#[derive(Debug, Clone, PartialEq)]
pub struct Param {
    pub name: String,
    pub location: SourceLocation,
}

/// Stable identity for a name-use or name-declaration AST node, assigned by the parser.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct NodeId(pub u32);

/// A struct field and the location of its name.
#[derive(Debug, Clone, PartialEq)]
pub struct StructField {
    pub name: String,
    pub mutable: bool,
    pub location: SourceLocation,
    /// The `= expr` after the field name, as a `Stmt::Expression`. It runs as
    /// the body of a zero-parameter function recorded under `default_id`.
    pub default: Option<Stmt>,
    pub default_id: NodeId,
}

impl StructField {
    /// The default as the body of its synthetic function.
    pub fn default_body(&self) -> Option<&[Stmt]> {
        self.default.as_ref().map(std::slice::from_ref)
    }

    pub fn default_expr(&self) -> Option<&Expr> {
        match &self.default {
            Some(Stmt::Expression { expr, .. }) => Some(expr),
            Some(_) => unreachable!("the parser builds a field default as a Stmt::Expression"),
            None => None,
        }
    }
}

pub fn default_field_names(fields: &[StructField]) -> Vec<String> {
    fields
        .iter()
        .filter(|f| f.default.is_some())
        .map(|f| f.name.clone())
        .collect()
}

/// The fewest positional arguments a struct call accepts: one past the last
/// field without a default.
pub fn positional_minimum(fields: &[String], default_fields: &[String]) -> usize {
    fields
        .iter()
        .rposition(|f| !default_fields.contains(f))
        .map_or(0, |i| i + 1)
}

pub fn val_field_names(fields: &[StructField]) -> Vec<String> {
    fields
        .iter()
        .filter(|f| !f.mutable)
        .map(|f| f.name.clone())
        .collect()
}

/// An enum variant, its payload field names (empty for a unit variant), and
/// the location of its name.
#[derive(Debug, Clone, PartialEq)]
pub struct EnumVariant {
    pub name: String,
    pub fields: Vec<String>,
    pub location: SourceLocation,
}

/// Binary operators
#[derive(Debug, Clone, PartialEq)]
pub enum BinaryOp {
    // Arithmetic
    Add,
    Subtract,
    Multiply,
    Divide,
    Modulo,
    Exponent,
    // Comparison
    Equal,
    NotEqual,
    Greater,
    GreaterEqual,
    Less,
    LessEqual,
    // Logical
    And,
    Or,
    NilCoalesce,
    // Bitwise
    BitwiseAnd,
    BitwiseOr,
    BitwiseXor,
    LeftShift,
    RightShift,
}

/// Unary operators
#[derive(Debug, Clone, PartialEq)]
pub enum UnaryOp {
    Negate,
    Not,
    BitwiseNot,
}

/// Parts of an interpolated string
#[derive(Debug, Clone, PartialEq)]
pub enum InterpolationPart {
    /// `value` is decoded text; `raw` is the exact source text of this
    /// segment, escapes undecoded.
    Literal {
        value: String,
        raw: String,
    },
    Expression(Box<Expr>),
}

/// Expression nodes
#[derive(Debug, Clone, PartialEq)]
pub enum Expr {
    Number {
        value: f64,
        /// Exact source spelling (e.g. `0xFF`, `1_000`, `1e3`).
        raw: String,
        location: SourceLocation,
    },
    /// A literal with no `.` and no exponent: decimal, hex, binary, or octal.
    Int {
        value: i64,
        /// Exact source spelling (e.g. `0xFF`, `1_000`).
        raw: String,
        location: SourceLocation,
    },
    String {
        value: String,
        /// Exact source text between the quotes, escapes undecoded.
        raw: String,
        location: SourceLocation,
    },
    StringInterpolation {
        parts: Vec<InterpolationPart>,
        location: SourceLocation,
    },
    Boolean {
        value: bool,
        location: SourceLocation,
    },
    Nil {
        location: SourceLocation,
    },
    Variable {
        name: String,
        id: NodeId,
        location: SourceLocation,
    },
    Assign {
        name: String,
        value: Box<Expr>,
        id: NodeId,
        location: SourceLocation,
    },
    /// `read_id` is the resolution of the implicit read of `x`; `write_id`
    /// is the resolution of the assignment target, matching `Assign::id`.
    CompoundAssign {
        name: String,
        operator: BinaryOp,
        value: Box<Expr>,
        read_id: NodeId,
        write_id: NodeId,
        location: SourceLocation,
    },
    Binary {
        left: Box<Expr>,
        operator: BinaryOp,
        right: Box<Expr>,
        location: SourceLocation,
    },
    Unary {
        operator: UnaryOp,
        operand: Box<Expr>,
        location: SourceLocation,
    },
    Call {
        callee: Box<Expr>,
        arguments: Vec<Expr>,
        /// Field names, with the location of each name, of the last `named.len()` arguments,
        /// written `name: value`.
        named: Vec<NamedArgument>,
        id: NodeId,
        location: SourceLocation,
    },
    /// `Point(..base, y: 5)`: a copy of `base` with the `named` fields
    /// replaced. `arguments` are the named values, in source order.
    StructUpdate {
        callee: Box<Expr>,
        base: Box<Expr>,
        arguments: Vec<Expr>,
        named: Vec<NamedArgument>,
        id: NodeId,
        location: SourceLocation,
        base_location: Box<SourceLocation>,
    },
    GetField {
        object: Box<Expr>,
        field: String,
        /// `true` for `a?.b`: yields nil without erroring if `object` is nil.
        optional: bool,
        location: SourceLocation,
        field_location: SourceLocation,
    },
    SetField {
        object: Box<Expr>,
        field: String,
        value: Box<Expr>,
        location: SourceLocation,
        field_location: SourceLocation,
    },
    /// `object.field op= value`; the VM's `Dup` opcode evaluates `object`
    /// once for both the read and the write. `operator_location` is the
    /// `op=` token, used to report arithmetic errors at the operator like
    /// the desugared long form does.
    CompoundAssignField {
        object: Box<Expr>,
        field: String,
        operator: BinaryOp,
        value: Box<Expr>,
        location: SourceLocation,
        field_location: SourceLocation,
        operator_location: SourceLocation,
    },
    Grouping {
        expr: Box<Expr>,
        location: SourceLocation,
    },
    MapLiteral {
        entries: Vec<(Expr, Expr)>,
        location: SourceLocation,
    },
    ArrayLiteral {
        elements: Vec<Expr>,
        location: SourceLocation,
    },
    SetLiteral {
        elements: Vec<Expr>,
        location: SourceLocation,
    },
    Index {
        object: Box<Expr>,
        index: Box<Expr>,
        location: SourceLocation,
    },
    IndexAssign {
        object: Box<Expr>,
        index: Box<Expr>,
        value: Box<Expr>,
        location: SourceLocation,
    },
    CompoundAssignIndex {
        object: Box<Expr>,
        index: Box<Expr>,
        operator: BinaryOp,
        value: Box<Expr>,
        location: SourceLocation,
        operator_location: SourceLocation,
    },
    Range {
        start: Box<Expr>,
        end: Box<Expr>,
        inclusive: bool,
        location: SourceLocation,
    },
    /// A range index with a bound left out, like `a[1..]` or `a[..2]`; the
    /// missing start is 0 and the missing end is the collection's size.
    OpenRange {
        start: Option<Box<Expr>>,
        end: Option<Box<Expr>>,
        inclusive: bool,
        location: SourceLocation,
    },
    Conditional {
        condition: Box<Expr>,
        then_expr: Box<Expr>,
        else_expr: Box<Expr>,
        location: SourceLocation,
    },
    Function {
        params: Vec<Param>,
        body: Vec<Stmt>,
        id: NodeId,
        location: SourceLocation,
        /// True for a trailing block parsed without a `name, name ->`
        /// header: the semantic pass gives it a synthesized `it` parameter
        /// when its body references `it` as a free variable.
        implicit_it: bool,
    },
    /// `if cond { ... } else ...` in expression position. `then_branch` and
    /// a terminal `else_branch` are always `Stmt::Block`; an `else if`
    /// chains through `IfExprElse::If`.
    If {
        condition: Box<Expr>,
        then_branch: Box<Stmt>,
        else_branch: Box<IfExprElse>,
        location: SourceLocation,
    },
    /// `yield` or `yield value`; only valid inside a function body.
    Yield {
        value: Option<Box<Expr>>,
        location: SourceLocation,
    },
    /// `match scrutinee { pattern, pattern -> body ... }`.
    Match {
        scrutinee: Box<Expr>,
        arms: Vec<MatchArm>,
        location: SourceLocation,
    },
}

/// One link of a left-deep chain, see `Expr::split_chain`.
pub enum ChainLink<'a> {
    Binary {
        operator: &'a BinaryOp,
        right: &'a Expr,
        location: SourceLocation,
    },
    Call {
        arguments: &'a [Expr],
        named: &'a [NamedArgument],
        location: SourceLocation,
    },
}

impl Expr {
    /// True for a link of a left-deep chain: a `Binary`, or a `Call` whose
    /// callee is a `Call`.
    pub fn is_chain(&self) -> bool {
        match self {
            Expr::Binary { .. } => true,
            Expr::Call { callee, .. } => matches!(**callee, Expr::Call { .. }),
            _ => false,
        }
    }

    /// Splits a left-deep chain of `Binary`s, and of `Call`s whose callee is a
    /// `Call`, into the expression it starts from and its links, innermost
    /// first. A `Call` on any other callee is where a chain starts, not a link.
    pub fn split_chain(&self) -> (&Expr, Vec<ChainLink<'_>>) {
        let mut links = Vec::new();
        let mut expr = self;
        loop {
            match expr {
                Expr::Binary {
                    left,
                    operator,
                    right,
                    location,
                } => {
                    links.push(ChainLink::Binary {
                        operator,
                        right,
                        location: *location,
                    });
                    expr = left;
                }
                Expr::Call {
                    callee,
                    arguments,
                    named,
                    location,
                    ..
                } if expr.is_chain() => {
                    links.push(ChainLink::Call {
                        arguments,
                        named,
                        location: *location,
                    });
                    expr = callee;
                }
                _ => break,
            }
        }
        links.reverse();
        (expr, links)
    }

    /// Takes out the child a left-deep chain continues through.
    fn take_chain_child(&mut self) -> Option<Expr> {
        let (Expr::Binary { left: child, .. } | Expr::Call { callee: child, .. }) = self else {
            return None;
        };
        let leaf = Expr::Nil {
            location: SourceLocation::default(),
        };
        Some(std::mem::replace(&mut **child, leaf))
    }
}

/// Frees a long `a + b + c ...` or `f()()...` chain in a loop, so the
/// drop does not recurse once per link.
impl Drop for Expr {
    fn drop(&mut self) {
        let mut next = self.take_chain_child();
        while let Some(mut expr) = next {
            next = expr.take_chain_child();
        }
    }
}

/// One `pattern, pattern -> body` arm of a `match`.
#[derive(Debug, Clone, PartialEq)]
pub struct MatchArm {
    pub patterns: Vec<MatchPattern>,
    /// `if cond` after the patterns; the arm is skipped when it is false.
    pub guard: Option<Expr>,
    pub body: MatchArmBody,
    pub location: SourceLocation,
}

/// A single pattern in a match arm.
#[derive(Debug, Clone, PartialEq)]
pub enum MatchPattern {
    /// A literal, `Enum.Variant` or range expression; matched with `==`,
    /// except an `Expr::Range`, which is matched by containment.
    Expr(Expr),
    Wildcard(SourceLocation),
    /// A bare name: matches anything and binds it, immutably, for the arm.
    Binding(Binding),
    /// `[p1, p2]`: an array of exactly that length whose elements match
    /// the sub-patterns. Any other value does not match. With a `Rest`
    /// element, any array at least that long (without the rest) matches.
    Array {
        elements: Vec<MatchPattern>,
        location: SourceLocation,
    },
    /// `Enum.Variant(p1, p2)`: that variant, whose fields match the
    /// sub-patterns by position. Any other value does not match. `target`
    /// is the `Enum.Variant` access, never a call.
    Variant {
        target: Expr,
        fields: Vec<MatchPattern>,
    },
    /// `..` or `..name` inside an array pattern: the elements between the
    /// ones before and after it. A name binds them as a new array.
    Rest {
        binding: Option<Binding>,
        location: SourceLocation,
    },
}

/// One step from a value to a part of it, as followed by an array or
/// variant pattern's bindings.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PathStep {
    /// The element at this index; negative counts from the end.
    Index(i64),
    /// The elements after the first `before` and before the last `after`.
    Rest { before: usize, after: usize },
    /// The field at this position of a variant pattern's variant; `variant`
    /// is the node id the semantic pass resolved `Enum.Variant` under.
    Field { variant: NodeId, index: usize },
}

impl PathStep {
    /// The step to each of an array pattern's `elements`.
    pub fn for_elements(elements: &[MatchPattern]) -> Vec<PathStep> {
        let rest_position = elements
            .iter()
            .position(|element| matches!(element, MatchPattern::Rest { .. }));
        (0..elements.len())
            .map(|index| match rest_position {
                Some(rest) if index == rest => PathStep::Rest {
                    before: rest,
                    after: elements.len() - rest - 1,
                },
                Some(rest) if index > rest => PathStep::Index(index as i64 - elements.len() as i64),
                _ => PathStep::Index(index as i64),
            })
            .collect()
    }
}

impl MatchPattern {
    /// The node an enum variant pattern's access is recorded on: the
    /// variable naming the enum, or for `module.Enum.Variant` the one
    /// naming the module.
    pub fn variant_access_node(target: &Expr) -> Option<NodeId> {
        let Expr::GetField { object, .. } = target else {
            return None;
        };
        match object.as_ref() {
            Expr::Variable { id, .. } => Some(*id),
            Expr::GetField { object: module, .. } => match module.as_ref() {
                Expr::Variable { id, .. } => Some(*id),
                _ => None,
            },
            _ => None,
        }
    }

    /// Whether the pattern matches any value: `_`, a name, or a rest.
    pub fn is_irrefutable(&self) -> bool {
        matches!(
            self,
            MatchPattern::Wildcard(_) | MatchPattern::Binding(_) | MatchPattern::Rest { .. }
        )
    }

    /// Every name this pattern binds, in source order, each with the
    /// steps that lead from the matched value to what it binds.
    pub fn bindings(&self) -> Vec<(&Binding, Vec<PathStep>)> {
        let mut found = Vec::new();
        self.collect_bindings(&mut Vec::new(), &mut found);
        found
    }

    fn collect_bindings<'a>(
        &'a self,
        path: &mut Vec<PathStep>,
        found: &mut Vec<(&'a Binding, Vec<PathStep>)>,
    ) {
        match self {
            MatchPattern::Binding(binding) => found.push((binding, path.clone())),
            MatchPattern::Array { elements, .. } => {
                for (step, element) in PathStep::for_elements(elements).into_iter().zip(elements) {
                    path.push(step);
                    element.collect_bindings(path, found);
                    path.pop();
                }
            }
            MatchPattern::Variant { target, fields } => {
                let Some(id) = Self::variant_access_node(target) else {
                    return;
                };
                for (index, field) in fields.iter().enumerate() {
                    path.push(PathStep::Field { variant: id, index });
                    field.collect_bindings(path, found);
                    path.pop();
                }
            }
            MatchPattern::Rest { binding, .. } => {
                if let Some(binding) = binding {
                    found.push((binding, path.clone()));
                }
            }
            MatchPattern::Expr(_) | MatchPattern::Wildcard(_) => {}
        }
    }
}

/// The body of a match arm: `-> expr` or `-> { ... }`.
#[derive(Debug, Clone, PartialEq)]
pub enum MatchArmBody {
    Expr(Expr),
    /// Always wraps `Stmt::Block`.
    Block(Stmt),
}

/// The `else` clause of an if-expression.
#[derive(Debug, Clone, PartialEq)]
pub enum IfExprElse {
    /// `else if ...`; always wraps `Expr::If`.
    If(Expr),
    /// A terminal `else { ... }`; always wraps `Stmt::Block`.
    Block(Stmt),
}

/// Name prefix of the hidden parameter a trailing block's tuple parameter
/// `(a, b)` desugars to; the block body starts with a `val (a, b) = $tupleN`
/// per such parameter. `$` cannot appear in a source identifier.
pub const TUPLE_PARAM_PREFIX: &str = "$tuple";

/// A single declared name: `val x = ...`'s `x`, or one non-`_` slot of a
/// tuple pattern.
#[derive(Debug, Clone, PartialEq)]
pub struct Binding {
    pub name: String,
    pub id: NodeId,
    pub location: SourceLocation,
}

/// What a `val`/`var`/`for` declares: a single name, or a tuple pattern
/// (`(a, _, c)`) destructuring an Array - `_` skips a position without
/// declaring anything, so that slot is `None`.
#[derive(Debug, Clone, PartialEq)]
pub enum Pattern {
    Name(Binding),
    Tuple(Vec<Option<Binding>>),
}

impl Pattern {
    /// The names this pattern actually declares, in order - skipping `_`
    /// slots for a tuple pattern.
    pub fn bindings(&self) -> Vec<&Binding> {
        match self {
            Pattern::Name(binding) => vec![binding],
            Pattern::Tuple(slots) => slots.iter().filter_map(Option::as_ref).collect(),
        }
    }
}

/// Statement nodes
#[derive(Debug, Clone, PartialEq)]
pub enum Stmt {
    Val {
        pattern: Pattern,
        initializer: Option<Expr>,
        location: SourceLocation,
    },
    Var {
        pattern: Pattern,
        initializer: Option<Expr>,
        location: SourceLocation,
    },
    Fn {
        name: String,
        params: Vec<Param>,
        body: Vec<Stmt>,
        id: NodeId,
        location: SourceLocation,
    },
    Struct {
        name: String,
        fields: Vec<StructField>,
        id: NodeId,
        location: SourceLocation,
    },
    Enum {
        name: String,
        variants: Vec<EnumVariant>,
        id: NodeId,
        location: SourceLocation,
    },
    Impl {
        module_name: Option<String>,
        type_name: String,
        type_id: NodeId,
        methods: Vec<Stmt>,
        location: SourceLocation,
    },
    /// `test "name" { body }`: a top-level function body with no parameters
    /// that binds no name. `raw` is the name as written.
    Test {
        name: String,
        raw: String,
        body: Vec<Stmt>,
        id: NodeId,
        location: SourceLocation,
    },
    Expression {
        expr: Expr,
        location: SourceLocation,
    },
    Block {
        statements: Vec<Stmt>,
        location: SourceLocation,
    },
    If {
        condition: Expr,
        then_branch: Box<Stmt>,
        else_branch: Option<Box<Stmt>>,
        location: SourceLocation,
    },
    While {
        condition: Expr,
        body: Box<Stmt>,
        location: SourceLocation,
    },
    Return {
        value: Option<Expr>,
        location: SourceLocation,
    },
    ForIn {
        pattern: Pattern,
        collection: Expr,
        body: Box<Stmt>,
        location: SourceLocation,
    },
    Try {
        body: Box<Stmt>,
        catch_binding: Binding,
        catch_body: Box<Stmt>,
        location: SourceLocation,
    },
    Throw {
        value: Expr,
        location: SourceLocation,
    },
    Break {
        location: SourceLocation,
    },
    Continue {
        location: SourceLocation,
    },
    Export {
        declaration: Box<Stmt>,
        location: SourceLocation,
    },
    Import {
        path: String,
        raw_path: String,
        alias: Option<String>,
        alias_location: Option<SourceLocation>,
        id: NodeId,
        location: SourceLocation,
    },
}

impl Stmt {
    pub fn unexported(&self) -> &Stmt {
        match self {
            Stmt::Export { declaration, .. } => declaration,
            _ => self,
        }
    }
}
