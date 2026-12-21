//! Source-preserving lifts for C2Rust output.

use proc_macro2::LineColumn;
use syn::spanned::Spanned;
use syn::{
    Expr, FnArg, Item, ItemFn, Lit, Pat, PointerMutability, ReturnType, Safety, Stmt, Type, UnOp,
};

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
        "\n    // SAFETY: The original C ABI requires a valid scalar for a non-null read.\n    unsafe {{ {name}.as_ref() }}.copied().unwrap_or({fallback})\n"
    );
    Some((start, end, body))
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
            "\n    // SAFETY: The translated body retains the unsafe function's caller obligations.\n    unsafe {",
        ));
        insertions.push((close, "\n    }\n"));
    }
    if insertions.is_empty() {
        return Ok(None);
    }
    insertions.sort_unstable_by_key(|(index, _)| std::cmp::Reverse(*index));
    let mut rewritten = source.to_owned();
    for (index, text) in insertions {
        rewritten.insert_str(index, text);
    }
    Ok(Some(rewritten))
}

fn position(source: &str, point: LineColumn) -> Option<usize> {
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
}
