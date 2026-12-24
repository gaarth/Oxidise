//! Source-preserving lifts for C2Rust output.

use proc_macro2::{LineColumn, Span};
use syn::spanned::Spanned;
use syn::{
    Expr, FnArg, Item, ItemFn, Lit, Pat, PointerMutability, ReturnType, Safety, Stmt, Type, UnOp,
};

/// A bounded source rewrite that can be verified independently.
#[derive(Clone, Copy, Debug)]
pub enum SourceRule {
    /// Convert a guarded scalar read to an Option.
    Nullable,
    /// Make a function-local constant lookup table immutable.
    ImmutableTable,
    /// Let the Rust compiler check that the original body is safe.
    SafeSignature,
    /// Narrow a guarded FFI read to a justified unsafe block.
    IsolateRead,
    /// Wrap a remaining implicit unsafe body in one justified block.
    IsolateBody,
}

fn body_safety(name: &syn::Ident) -> String {
    format!(
        "// SAFETY: UNSUPPORTED_CONSTRUCT: Callers must uphold the C contract of {name}; no L1 rule proved this body safe."
    )
}

/// Propose one rewrite of the mapped function at the given signature line.
pub fn rewrite_at(
    source: &str,
    line: usize,
    rule: SourceRule,
) -> Result<Option<String>, syn::Error> {
    let file = syn::parse_file(source)?;
    let edit = file.items.iter().find_map(|item| {
        let Item::Fn(function) = item else {
            return None;
        };
        if function.sig.fn_token.span.start().line != line
            || !matches!(function.sig.safety, Safety::Unsafe(_))
        {
            return None;
        }
        match rule {
            SourceRule::Nullable => {
                local_nullable_read(function, source).or_else(|| nullable_read(function, source))
            }
            SourceRule::ImmutableTable => immutable_table(function, source),
            SourceRule::SafeSignature => safe_signature(function, source),
            SourceRule::IsolateRead => isolate_read(function, source),
            SourceRule::IsolateBody => isolate_body(function, source),
        }
    });
    Ok(edit.map(|(start, end, replacement)| {
        let mut rewritten = source.to_owned();
        rewritten.replace_range(start..end, &replacement);
        rewritten
    }))
}

fn text_at(source: &str, span: Span) -> Option<&str> {
    source.get(position(source, span.start())?..position(source, span.end())?)
}

fn edit_at(source: &str, span: Span, replacement: String) -> Option<(usize, usize, String)> {
    Some((
        position(source, span.start())?,
        position(source, span.end())?,
        replacement,
    ))
}

fn body_edit(function: &ItemFn, source: &str, body: String) -> Option<(usize, usize, String)> {
    let braces = function.block.brace_token.span;
    Some((
        position(source, braces.open().start())? + 1,
        position(source, braces.close().start())?,
        body,
    ))
}

fn value_of(expr: &Expr) -> Option<&Expr> {
    match expr {
        Expr::Return(value) => value.expr.as_deref(),
        expr => Some(expr),
    }
}

fn named(expr: &Expr, name: &syn::Ident) -> bool {
    matches!(expr, Expr::Path(path) if path.qself.is_none() && path.path.is_ident(name))
}

fn null_test(expr: &Expr, name: &syn::Ident) -> bool {
    matches!(expr, Expr::MethodCall(call) if call.method == "is_null"
        && call.turbofish.is_none() && call.args.is_empty() && named(&call.receiver, name))
}

fn integer_literal(expr: &Expr) -> bool {
    match expr {
        Expr::Cast(cast) => integer_literal(&cast.expr),
        Expr::Lit(literal) => matches!(literal.lit, Lit::Int(_)),
        _ => false,
    }
}

fn local_nullable_read(function: &ItemFn, source: &str) -> Option<(usize, usize, String)> {
    let mut params = function.sig.inputs.iter();
    let (Some(FnArg::Typed(param)), None) = (params.next(), params.next()) else {
        return None;
    };
    let Pat::Ident(value) = param.pat.as_ref() else {
        return None;
    };
    let [Stmt::Local(local), Stmt::Expr(result, _)] = function.block.stmts.as_slice() else {
        return None;
    };
    let Pat::Type(binding) = &local.pat else {
        return None;
    };
    let (Pat::Ident(pointer), Type::Ptr(ty)) = (binding.pat.as_ref(), binding.ty.as_ref()) else {
        return None;
    };
    let ReturnType::Type(_, output) = &function.sig.output else {
        return None;
    };
    let scalar = text_at(source, ty.elem.span())?;
    if !matches!(param.ty.as_ref(), Type::Path(_))
        || value.by_ref.is_some()
        || value.subpat.is_some()
        || pointer.by_ref.is_some()
        || pointer.subpat.is_some()
        || text_at(source, param.ty.span())? != scalar
        || text_at(source, output.span())? != scalar
    {
        return None;
    }
    let init = local.init.as_ref()?;
    let Expr::If(choice) = init.expr.as_ref() else {
        return None;
    };
    let [Stmt::Expr(Expr::RawAddr(address), None)] = choice.then_branch.stmts.as_slice() else {
        return None;
    };
    let Expr::Block(empty) = choice.else_branch.as_ref()?.1.as_ref() else {
        return None;
    };
    let [Stmt::Expr(Expr::Call(null), None)] = empty.block.stmts.as_slice() else {
        return None;
    };
    let Expr::Path(null_fn) = null.func.as_ref() else {
        return None;
    };
    let mut path = null_fn.path.segments.iter();
    if null_fn.path.leading_colon.is_none()
        || null_fn.qself.is_some()
        || path.next()?.ident != "core"
        || path.next()?.ident != "ptr"
        || !matches!(path.next()?.ident.to_string().as_str(), "null" | "null_mut")
        || path.next().is_some()
        || !null.args.is_empty()
        || !named(&address.expr, &value.ident)
    {
        return None;
    }
    let Expr::If(branch) = value_of(result)? else {
        return None;
    };
    let Expr::Unary(test) = branch.cond.as_ref() else {
        return None;
    };
    let [Stmt::Expr(Expr::Unary(read), None)] = branch.then_branch.stmts.as_slice() else {
        return None;
    };
    let Expr::Block(other) = branch.else_branch.as_ref()?.1.as_ref() else {
        return None;
    };
    let [Stmt::Expr(fallback, None)] = other.block.stmts.as_slice() else {
        return None;
    };
    if !matches!(test.op, UnOp::Not(_))
        || !null_test(&test.expr, &pointer.ident)
        || !matches!(read.op, UnOp::Deref(_))
        || !named(&read.expr, &pointer.ident)
        || !integer_literal(fallback)
    {
        return None;
    }
    let predicate = text_at(source, choice.cond.span())?;
    let fallback = text_at(source, fallback.span())?;
    body_edit(
        function,
        source,
        format!(
            "\n    let {} = if {predicate} {{ ::core::option::Option::Some({}) }} else {{ ::core::option::Option::None }};\n    {}.unwrap_or({fallback})\n",
            pointer.ident, value.ident, pointer.ident,
        ),
    )
}

fn immutable_table(function: &ItemFn, source: &str) -> Option<(usize, usize, String)> {
    let [Stmt::Item(Item::Static(table)), Stmt::Expr(result, _)] = function.block.stmts.as_slice()
    else {
        return None;
    };
    let syn::StaticMutability::Mut(mutable) = &table.mutability else {
        return None;
    };
    let (Type::Array(_), Expr::Array(values), Expr::Index(read)) =
        (table.ty.as_ref(), table.expr.as_ref(), value_of(result)?)
    else {
        return None;
    };
    if !table.attrs.is_empty()
        || !values.elems.iter().all(integer_literal)
        || !named(&read.expr, &table.ident)
    {
        return None;
    }
    // Exclude index expressions that could observe or mutate the table.
    fn index_only(expr: &Expr) -> bool {
        match expr {
            Expr::Cast(cast) => index_only(&cast.expr),
            Expr::Path(path) => path.qself.is_none() && path.path.get_ident().is_some(),
            Expr::Lit(_) => integer_literal(expr),
            Expr::MethodCall(call) => {
                call.method == "wrapping_rem"
                    && call.args.len() == 1
                    && index_only(&call.receiver)
                    && call.args.iter().all(integer_literal)
            }
            _ => false,
        }
    }
    if !index_only(&read.index) {
        return None;
    }
    edit_at(source, mutable.span, String::new())
}

/// True when the body has an explicit unsafe block, a macro, or a nested function.
fn opaque_body(function: &ItemFn) -> bool {
    use syn::visit::Visit;

    #[derive(Default)]
    struct ExplicitUnsafe(bool);
    impl<'ast> Visit<'ast> for ExplicitUnsafe {
        fn visit_expr_unsafe(&mut self, _: &'ast syn::ExprUnsafe) {
            self.0 = true;
        }
        fn visit_macro(&mut self, _: &'ast syn::Macro) {
            self.0 = true;
        }
        fn visit_item_fn(&mut self, _: &'ast ItemFn) {
            self.0 = true;
        }
    }
    let mut visit = ExplicitUnsafe::default();
    visit.visit_block(&function.block);
    visit.0
}

fn isolate_body(function: &ItemFn, source: &str) -> Option<(usize, usize, String)> {
    if function.block.stmts.is_empty()
        || opaque_body(function)
        || function
            .attrs
            .iter()
            .any(|attribute| attribute.path().is_ident("naked"))
    {
        return None;
    }
    let braces = function.block.brace_token.span;
    let inner = source.get(
        position(source, braces.open().start())? + 1..position(source, braces.close().start())?,
    )?;
    body_edit(
        function,
        source,
        format!(
            "\n    {}\n    unsafe {{{inner}}}\n",
            body_safety(&function.sig.ident)
        ),
    )
}

fn safe_signature(function: &ItemFn, source: &str) -> Option<(usize, usize, String)> {
    let Safety::Unsafe(keyword) = function.sig.safety else {
        return None;
    };
    if function.sig.abi.as_ref()?.name.as_ref()?.value() != "C"
        || function.sig.variadic.is_some()
        || function.attrs.iter().any(|attr| {
            !["no_mangle", "inline", "export_name"]
                .iter()
                .any(|name| attr.path().is_ident(name))
        })
    {
        return None;
    }
    if opaque_body(function) {
        return None;
    }
    // Any implicit unsafe operation now causes a compiler error. The caller must gate the edit.
    edit_at(source, keyword.span, String::new())
}

fn isolate_read(function: &ItemFn, source: &str) -> Option<(usize, usize, String)> {
    let mut params = function.sig.inputs.iter();
    let (Some(FnArg::Typed(arg)), None) = (params.next(), params.next()) else {
        return None;
    };
    let (Pat::Ident(pointer), Type::Ptr(ty)) = (arg.pat.as_ref(), arg.ty.as_ref()) else {
        return None;
    };
    let [
        Stmt::Expr(Expr::If(guard), _),
        Stmt::Expr(Expr::Return(tail), _),
    ] = function.block.stmts.as_slice()
    else {
        return None;
    };
    if !matches!(ty.mutability, PointerMutability::Const(_))
        || guard.else_branch.is_some()
        || !null_test(&guard.cond, &pointer.ident)
        || !matches!(guard.then_branch.stmts.as_slice(),
            [Stmt::Expr(Expr::Return(ret), _)] if ret.expr.as_deref().is_some_and(integer_literal))
    {
        return None;
    }
    fn reads(expr: &Expr, pointer: &syn::Ident) -> Option<usize> {
        let raw = |expr: &Expr| {
            matches!(expr, Expr::Unary(unary) if matches!(unary.op, UnOp::Deref(_))
                && named(&unary.expr, pointer))
        };
        match expr {
            expr if raw(expr) => Some(1),
            Expr::Field(field) if matches!(&*field.base, Expr::Paren(paren) if raw(&paren.expr)) => {
                Some(1)
            }
            Expr::Cast(cast) => reads(&cast.expr, pointer),
            Expr::MethodCall(call) if call.method == "wrapping_add" && call.args.len() == 1 => {
                Some(reads(&call.receiver, pointer)? + reads(call.args.first()?, pointer)?)
            }
            expr if integer_literal(expr) => Some(0),
            _ => None,
        }
    }
    let value = tail.expr.as_deref()?;
    if reads(value, &pointer.ident)? == 0 {
        return None;
    }
    let read = text_at(source, value.span())?;
    let pointer = &pointer.ident;
    edit_at(
        source,
        tail.span(),
        format!(
            "// SAFETY: FFI_BOUNDARY: Non-null {pointer} must be aligned and readable for the values loaded by this call.\n    return unsafe {{ {read} }}"
        ),
    )
}

/// Rewrites an immediate nullable scalar read to an internal Option.
///
/// The C ABI and raw pointer parameter stay in place. This recognizes only a null-return
/// guard followed by an immediate read of a primitive integer through the same pointer.
pub fn lift_nullable_reads(source: &str) -> Result<Option<String>, syn::Error> {
    let parsed = syn::parse_file(source)?;
    let mut edits: Vec<_> = parsed
        .items
        .iter()
        .filter_map(|item| match item {
            Item::Fn(function) => nullable_read(function, source),
            _ => None,
        })
        .collect();
    if edits.is_empty() {
        return Ok(None);
    }
    edits.sort_unstable_by_key(|(start, _, _)| std::cmp::Reverse(*start));
    let mut rewritten = source.to_owned();
    for (start, end, body) in edits {
        rewritten.replace_range(start..end, &body);
    }
    Ok(Some(rewritten))
}

fn nullable_read(function: &ItemFn, source: &str) -> Option<(usize, usize, String)> {
    if !matches!(function.sig.safety, Safety::Unsafe(_))
        || function.sig.constness.is_some()
        || function.sig.asyncness.is_some()
    {
        return None;
    }
    let ReturnType::Type(_, return_type) = &function.sig.output else {
        return None;
    };
    let [Stmt::Expr(Expr::If(guard), _), Stmt::Expr(read, _)] = function.block.stmts.as_slice()
    else {
        return None;
    };
    if guard.else_branch.is_some() {
        return None;
    }
    let Expr::MethodCall(check) = guard.cond.as_ref() else {
        return None;
    };
    if check.method != "is_null" || !check.args.is_empty() {
        return None;
    }
    let Expr::Path(receiver) = check.receiver.as_ref() else {
        return None;
    };
    let name = receiver.path.get_ident()?;
    let [Stmt::Expr(Expr::Return(on_null), _)] = guard.then_branch.stmts.as_slice() else {
        return None;
    };
    let fallback = on_null.expr.as_deref()?;
    let literal = match fallback {
        Expr::Cast(expr) => expr.expr.as_ref(),
        expr => expr,
    };
    if !matches!(literal, Expr::Lit(value) if matches!(value.lit, Lit::Int(_))) {
        return None;
    }
    let read = match read {
        Expr::Return(value) => value.expr.as_deref()?,
        expr => expr,
    };
    let Expr::Unary(read) = read else {
        return None;
    };
    if !matches!(read.op, UnOp::Deref(_))
        || !matches!(read.expr.as_ref(), Expr::Path(path) if path.path.is_ident(name))
    {
        return None;
    }
    let scalar = function.sig.inputs.iter().find_map(|arg| match arg {
        FnArg::Typed(arg) if matches!(arg.pat.as_ref(), Pat::Ident(pat) if pat.ident == *name && pat.by_ref.is_none() && pat.subpat.is_none()) => {
            match arg.ty.as_ref() {
                Type::Ptr(pointer) if matches!(pointer.mutability, PointerMutability::Const(_)) => Some(pointer.elem.as_ref()),
                _ => None,
            }
        }
        _ => None,
    })?;
    let Type::Path(scalar) = scalar else {
        return None;
    };
    let Type::Path(return_type) = return_type.as_ref() else {
        return None;
    };
    let allowed = [
        "i8", "u8", "i16", "u16", "i32", "u32", "i64", "u64", "c_int", "c_uint",
    ];
    let scalar_name = scalar.path.segments.last()?.ident.to_string();
    if !allowed.contains(&scalar_name.as_str())
        || scalar.path.segments.len() != return_type.path.segments.len()
        || !scalar
            .path
            .segments
            .iter()
            .zip(&return_type.path.segments)
            .all(|(left, right)| {
                left.ident == right.ident && left.arguments.is_empty() && right.arguments.is_empty()
            })
    {
        return None;
    }
    let inner = fallback.span();
    let fallback = source.get(position(source, inner.start())?..position(source, inner.end())?)?;
    let braces = function.block.brace_token.span;
    let start = position(source, braces.open().start())? + 1;
    let end = position(source, braces.close().start())?;
    let body = format!(
        "\n    // SAFETY: FFI_BOUNDARY: A non-null {name} must point to an aligned, initialized scalar readable for this call.\n    unsafe {{ {name}.as_ref() }}.copied().unwrap_or({fallback})\n"
    );
    Some((start, end, body))
}

/// Justifies the unsafe block in C2Rust's safe `main` wrapper around the translated `main_0`.
///
/// Only a block whose expression is `::std::process::exit(main_0(...) ...)` qualifies.
pub fn justify_entry_point(source: &str) -> Result<Option<String>, syn::Error> {
    use syn::visit::Visit;

    struct Entry(Vec<LineColumn>);
    impl<'ast> Visit<'ast> for Entry {
        fn visit_expr_unsafe(&mut self, block: &'ast syn::ExprUnsafe) {
            let calls_entry = |expr: &Expr| {
                let Expr::Call(exit) = expr else { return false };
                let Expr::Path(path) = exit.func.as_ref() else {
                    return false;
                };
                path.path
                    .segments
                    .last()
                    .is_some_and(|segment| segment.ident == "exit")
                    && exit.args.first().is_some_and(|arg| {
                        let mut arg = arg;
                        while let Expr::Cast(cast) = arg {
                            arg = &cast.expr;
                        }
                        matches!(arg, Expr::Call(call) if matches!(call.func.as_ref(),
                            Expr::Path(path) if path.path.is_ident("main_0")))
                    })
            };
            if let [Stmt::Expr(expr, _)] = block.block.stmts.as_slice()
                && calls_entry(expr)
            {
                self.0.push(block.span().start());
            }
        }
    }
    let file = syn::parse_file(source)?;
    let mut entry = Entry(Vec::new());
    for item in &file.items {
        if let Item::Fn(function) = item
            && function.sig.ident == "main"
            && !matches!(function.sig.safety, Safety::Unsafe(_))
        {
            entry.visit_block(&function.block);
        }
    }
    let lines: Vec<&str> = source.lines().collect();
    let mut edits = Vec::new();
    for start in entry.0 {
        let justified = start
            .line
            .checked_sub(2)
            .and_then(|line| lines.get(line))
            .is_some_and(|line| line.trim().starts_with("// SAFETY: "));
        let Some(offset) = position(
            source,
            LineColumn {
                line: start.line,
                column: 0,
            },
        ) else {
            continue;
        };
        if !justified {
            let line = lines.get(start.line - 1).copied().unwrap_or_default();
            let indent = &line[..line.len() - line.trim_start().len()];
            edits.push((offset, format!("{indent}// SAFETY: FFI_BOUNDARY: main_0 is the translated C entry point; it runs once with the argument vector built from the process arguments.\n")));
        }
    }
    if edits.is_empty() {
        return Ok(None);
    }
    edits.sort_unstable_by_key(|(offset, _)| std::cmp::Reverse(*offset));
    let mut rewritten = source.to_owned();
    for (offset, text) in edits {
        rewritten.insert_str(offset, &text);
    }
    Ok(Some(rewritten))
}

/// Gives implicit unsafe function bodies an explicit unsafe block.
///
/// Signatures, statements, and caller obligations remain intact. A caller should verify and
/// roll back any proposed rewrite before publishing it.
pub fn isolate_implicit_unsafe(source: &str) -> Result<Option<String>, syn::Error> {
    let file = syn::parse_file(source)?;
    let mut insertions = Vec::new();
    for item in file.items {
        let Item::Fn(function) = item else {
            continue;
        };
        if !matches!(function.sig.safety, Safety::Unsafe(_))
            || function.block.stmts.is_empty()
            || matches!(
                function.block.stmts.as_slice(),
                [Stmt::Expr(Expr::Unsafe(_), None)]
            )
            || function
                .attrs
                .iter()
                .any(|attribute| attribute.path().is_ident("naked"))
            || function.block.stmts.len() > 4
        {
            continue;
        }
        let brace = function.block.brace_token.span;
        let Some(open) = position(source, brace.open().start()) else {
            continue;
        };
        let Some(close) = position(source, brace.close().start()) else {
            continue;
        };
        if source.as_bytes().get(open) != Some(&b'{') || source.as_bytes().get(close) != Some(&b'}')
        {
            continue;
        }
        insertions.push((
            open + 1,
            format!("\n    {}\n    unsafe {{", body_safety(&function.sig.ident)),
        ));
        insertions.push((close, "\n    }\n".to_owned()));
    }
    if insertions.is_empty() {
        return Ok(None);
    }
    insertions.sort_unstable_by_key(|(index, _)| std::cmp::Reverse(*index));
    let mut rewritten = source.to_owned();
    for (index, text) in insertions {
        rewritten.insert_str(index, &text);
    }
    Ok(Some(rewritten))
}

pub(crate) fn position(source: &str, point: LineColumn) -> Option<usize> {
    let mut offset = 0;
    for (index, line) in source.split_inclusive('\n').enumerate() {
        if index + 1 == point.line {
            return if point.column == line.chars().count() {
                Some(offset + line.len())
            } else {
                Some(offset + line.char_indices().nth(point.column)?.0)
            };
        }
        offset += line.len();
    }
    None
}

/// Source measurements from the generated Rust files.
#[derive(Debug, Default)]
pub struct SourceMetrics {
    /// Nonblank lines covered by an unsafe block or function.
    pub unsafe_lines: usize,
    /// All nonblank lines in the selected source tree.
    pub rust_lines: usize,
    /// Explicit dereferences whose operands are known raw pointer parameters or casts.
    pub raw_dereferences: usize,
    /// Explicit dereferences whose operand type is unresolved.
    pub unresolved_dereferences: usize,
    /// Explicit unsafe blocks that were audited.
    pub unsafe_blocks: usize,
    /// Blocks with an Appendix D taxonomy and a one-line invariant.
    pub justified_blocks: usize,
    /// Unsafe functions without any explicit unsafe block.
    pub functions_without_isolation: usize,
}

/// Scans generated Rust syntax. Unresolved types are reported separately from raw dereferences.
pub fn measure(root: &std::path::Path) -> std::io::Result<SourceMetrics> {
    use std::collections::{BTreeMap, BTreeSet};
    use syn::visit::{self, Visit};

    #[derive(Default)]
    struct Survey<'a> {
        source_lines: Vec<&'a str>,
        unsafe_lines: BTreeSet<usize>,
        scopes: Vec<BTreeMap<String, Option<bool>>>,
        raw: usize,
        unresolved: usize,
        unsafe_blocks: usize,
        justified_blocks: usize,
        functions_without_isolation: usize,
    }

    fn pointer(ty: &Type) -> Option<bool> {
        match ty {
            Type::Ptr(_) => Some(true),
            Type::Reference(_) => Some(false),
            _ => None,
        }
    }

    impl Survey<'_> {
        fn operand(&self, expr: &Expr) -> Option<bool> {
            match expr {
                Expr::Path(path) => {
                    let name = path.path.get_ident()?.to_string();
                    self.scopes
                        .iter()
                        .rev()
                        .find_map(|scope| scope.get(&name))
                        .copied()
                        .flatten()
                }
                Expr::Cast(cast) => pointer(&cast.ty),
                Expr::Reference(_) => Some(false),
                Expr::Paren(paren) => self.operand(&paren.expr),
                Expr::Group(group) => self.operand(&group.expr),
                _ => None,
            }
        }
    }

    impl<'ast> Visit<'ast> for Survey<'_> {
        fn visit_item_fn(&mut self, function: &'ast ItemFn) {
            if matches!(function.sig.safety, Safety::Unsafe(_)) {
                let span = function.span();
                self.unsafe_lines
                    .extend(span.start().line..=span.end().line);
            }
            let parameters = function
                .sig
                .inputs
                .iter()
                .filter_map(|arg| {
                    let FnArg::Typed(arg) = arg else {
                        return None;
                    };
                    let Pat::Ident(name) = arg.pat.as_ref() else {
                        return None;
                    };
                    Some((name.ident.to_string(), pointer(&arg.ty)))
                })
                .collect();
            let containing = std::mem::replace(&mut self.scopes, vec![parameters]);
            let before = self.unsafe_blocks;
            visit::visit_item_fn(self, function);
            if matches!(function.sig.safety, Safety::Unsafe(_)) && self.unsafe_blocks == before {
                self.functions_without_isolation += 1;
            }
            self.scopes = containing;
        }

        fn visit_block(&mut self, block: &'ast syn::Block) {
            self.scopes.push(BTreeMap::new());
            visit::visit_block(self, block);
            self.scopes.pop();
        }

        fn visit_local(&mut self, local: &'ast syn::Local) {
            visit::visit_local(self, local);
            let (pattern, kind) = match &local.pat {
                Pat::Type(typed) => (typed.pat.as_ref(), pointer(&typed.ty)),
                pattern => (
                    pattern,
                    local
                        .init
                        .as_ref()
                        .and_then(|init| self.operand(&init.expr)),
                ),
            };
            if let (Pat::Ident(name), Some(scope)) = (pattern, self.scopes.last_mut()) {
                scope.insert(name.ident.to_string(), kind);
            }
        }

        fn visit_expr_unary(&mut self, expression: &'ast syn::ExprUnary) {
            if matches!(expression.op, UnOp::Deref(_)) {
                match self.operand(&expression.expr) {
                    Some(true) => self.raw += 1,
                    Some(false) => {}
                    None => self.unresolved += 1,
                }
            }
            visit::visit_expr_unary(self, expression);
        }

        fn visit_expr_unsafe(&mut self, block: &'ast syn::ExprUnsafe) {
            let span = block.span();
            self.unsafe_lines
                .extend(span.start().line..=span.end().line);
            self.unsafe_blocks += 1;
            let comment = span
                .start()
                .line
                .checked_sub(2)
                .and_then(|line| self.source_lines.get(line))
                .and_then(|line| line.trim().strip_prefix("// SAFETY: "));
            if let Some((reason, invariant)) = comment.and_then(|text| text.split_once(':')) {
                let reasons = [
                    "FFI_BOUNDARY",
                    "POINTER_ARITHMETIC",
                    "UNION_PUNNING",
                    "ALIASING_UNPROVEN",
                    "SELF_REFERENTIAL",
                    "MMIO_VOLATILE",
                    "INLINE_ASM",
                    "VARARGS",
                    "SETJMP_LONGJMP",
                    "UNINIT_MEMORY",
                    "PERFORMANCE_CRITICAL",
                    "UNSUPPORTED_CONSTRUCT",
                    "OTHER",
                ];
                self.justified_blocks +=
                    usize::from(reasons.contains(&reason) && !invariant.trim().is_empty());
            }
            visit::visit_expr_unsafe(self, block);
        }
    }

    let mut pending = vec![root.to_path_buf()];
    let mut counts = SourceMetrics::default();
    while let Some(directory) = pending.pop() {
        for entry in std::fs::read_dir(directory)? {
            let entry = entry?;
            let kind = entry.file_type()?;
            let path = entry.path();
            if kind.is_dir() {
                pending.push(path);
            } else if kind.is_file() && path.extension().is_some_and(|ext| ext == "rs") {
                let text = std::fs::read_to_string(path)?;
                let parsed = syn::parse_file(&text).map_err(std::io::Error::other)?;
                let mut survey = Survey {
                    source_lines: text.lines().collect(),
                    ..Survey::default()
                };
                survey.visit_file(&parsed);
                counts.raw_dereferences += survey.raw;
                counts.unresolved_dereferences += survey.unresolved;
                counts.unsafe_blocks += survey.unsafe_blocks;
                counts.justified_blocks += survey.justified_blocks;
                counts.functions_without_isolation += survey.functions_without_isolation;
                for (index, line) in text.lines().enumerate() {
                    if !line.trim().is_empty() {
                        counts.rust_lines += 1;
                        counts.unsafe_lines +=
                            usize::from(survey.unsafe_lines.contains(&(index + 1)));
                    }
                }
            }
        }
    }
    Ok(counts)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adds_an_explicit_block_and_preserves_the_signature_and_body() {
        let source = "unsafe extern \"C\" fn read(p: *const i32) -> i32 { *p }";
        let rewritten = isolate_implicit_unsafe(source).unwrap().unwrap();
        let file = syn::parse_file(&rewritten).unwrap();
        let [Item::Fn(function)] = file.items.as_slice() else {
            panic!("expected the same function");
        };
        assert!(matches!(function.sig.safety, Safety::Unsafe(_)));
        assert!(matches!(
            function.block.stmts.as_slice(),
            [Stmt::Expr(Expr::Unsafe(_), None)]
        ));
        assert!(rewritten.contains("*p"));
        assert!(isolate_implicit_unsafe(&rewritten).unwrap().is_none());
        assert!(
            isolate_implicit_unsafe("fn safe() -> i32 { 42 }")
                .unwrap()
                .is_none()
        );
    }

    #[test]
    fn justifies_only_the_c2rust_entry_wrapper() {
        let source = "pub fn main() {\n    let mut args = Vec::new();\n    unsafe {\n        ::std::process::exit(main_0((args.len() - 1) as ::core::ffi::c_int, args.as_mut_ptr()) as i32)\n    }\n}\nfn other() {\n    unsafe {\n        ::std::process::exit(run() as i32)\n    }\n}\n";
        let rewritten = justify_entry_point(source).unwrap().unwrap();
        assert_eq!(
            rewritten.matches("// SAFETY: FFI_BOUNDARY: main_0").count(),
            1
        );
        assert!(rewritten.contains("    // SAFETY: FFI_BOUNDARY: main_0 is the translated C entry point; it runs once with the argument vector built from the process arguments.\n    unsafe {"));
        assert!(justify_entry_point(&rewritten).unwrap().is_none());
    }

    #[test]
    fn isolated_body_is_counted_as_a_justified_block() {
        let source = "pub unsafe extern \"C\" fn twice(p: *const i32) -> i32 {\n    let x = *p;\n    x + x\n}\n";
        let rewritten = rewrite_at(source, 1, SourceRule::IsolateBody)
            .unwrap()
            .unwrap();
        assert!(
            rewritten
                .contains("UNSUPPORTED_CONSTRUCT: Callers must uphold the C contract of twice")
        );
        assert!(
            rewrite_at(&rewritten, 1, SourceRule::IsolateBody)
                .unwrap()
                .is_none()
        );
        let directory =
            std::env::temp_dir().join(format!("oxidise-isolate-body-{}", std::process::id()));
        std::fs::create_dir_all(&directory).unwrap();
        std::fs::write(directory.join("lib.rs"), &rewritten).unwrap();
        let metrics = measure(&directory).unwrap();
        std::fs::remove_dir_all(&directory).unwrap();
        assert_eq!(metrics.unsafe_blocks, 1);
        assert_eq!(metrics.justified_blocks, 1);
        assert_eq!(metrics.functions_without_isolation, 0);
    }

    #[test]
    fn nullable_read_retains_abi_and_refuses_a_write() {
        let read = "unsafe extern \"C\" fn read(p: *const i32) -> i32 { if p.is_null() { return 0; } return *p; }";
        let lifted = lift_nullable_reads(read).unwrap().unwrap();
        assert!(lifted.contains("unsafe extern \"C\" fn read(p: *const i32)"));
        assert!(lifted.contains("p.as_ref() }.copied().unwrap_or(0)"));
        assert!(syn::parse_file(&lifted).is_ok());
        let write =
            "unsafe fn write(p: *mut i32) -> i32 { if p.is_null() { return 0; } return *p; }";
        assert!(lift_nullable_reads(write).unwrap().is_none());
    }

    #[test]
    fn local_nullable_read_needs_a_guard_and_the_same_local_scalar() {
        let input = "pub unsafe extern \"C\" fn sample(mut x: u32) -> u32 {\n    \
            let p: *const u32 = if x != 0 { &raw mut x } else { ::core::ptr::null_mut::<u32>() };\n    \
            return if !p.is_null() { *p } else { 5 as u32 };\n}";
        let rewrite = rewrite_at(input, 1, SourceRule::Nullable).unwrap().unwrap();
        assert!(rewrite.contains("Option::Some(x)"));
        assert!(rewrite.contains("unwrap_or(5 as u32)"));
        assert!(!rewrite.contains("*p"));
        assert!(
            rewrite_at(
                &input.replace("!p.is_null()", "p.is_null()"),
                1,
                SourceRule::Nullable
            )
            .unwrap()
            .is_none()
        );
    }

    #[test]
    fn immutable_table_refuses_writes_and_isolates_only_guarded_reads() {
        let table = "pub unsafe extern \"C\" fn lookup(x: usize) -> u32 {\n    \
            static mut VALUES: [u32; 2] = [3, 5];\n    return VALUES[x.wrapping_rem(2)];\n}";
        let rewrite = rewrite_at(table, 1, SourceRule::ImmutableTable)
            .unwrap()
            .unwrap();
        assert!(!rewrite.contains("static mut"));
        let write = table.replace("return VALUES", "VALUES[0] = 0; return VALUES");
        assert!(
            rewrite_at(&write, 1, SourceRule::ImmutableTable)
                .unwrap()
                .is_none()
        );

        let read = "pub unsafe extern \"C\" fn read(p: *const i32) -> i32 {\n    \
            if p.is_null() { return 0; }\n    return *p;\n}";
        let rewrite = rewrite_at(read, 1, SourceRule::IsolateRead)
            .unwrap()
            .unwrap();
        assert!(rewrite.contains("// SAFETY: FFI_BOUNDARY:"));
        assert!(rewrite.contains("return unsafe { *p };"));
        assert!(
            rewrite_at(
                &read.replace("if p.is_null() { return 0; }", ""),
                1,
                SourceRule::IsolateRead
            )
            .unwrap()
            .is_none()
        );
    }
}
