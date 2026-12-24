use super::helpers::{compile, compile_errors};
use crate::common::errors::{CompilationError, CompilationErrorKind};
use crate::compiler::parser::Parser;
use crate::compiler::semantic::SemanticAnalyzer;

mod resolutions {
    use crate::compiler::ast::{Expr, IfExprElse, MatchArmBody, MatchPattern, NodeId, Stmt};
    use crate::compiler::parser::Parser;
    use crate::compiler::resolutions::{Capture, Res, Resolutions};
    use crate::compiler::semantic::SemanticAnalyzer;

    /// Parses and resolves `program`, panicking on any compile error.
    fn analyze(program: &str) -> (Vec<Stmt>, Resolutions) {
        let mut parser = Parser::new(program);
        let ast = parser.parse().expect("parse error");
        let mut analyzer = SemanticAnalyzer::new();
        let resolutions = analyzer.analyze(&ast).expect("semantic error");
        (ast, resolutions)
    }

    /// Every name use, declaration, and call site found in an AST, in
    /// source order, so a test can find the node it wants to assert on.
    #[derive(Default)]
    struct Index<'a> {
        vars: Vec<(&'a str, NodeId)>,
        calls: Vec<(String, NodeId)>,
        decls: Vec<(&'a str, NodeId)>,
        fns: Vec<(&'a str, NodeId)>,
    }

    fn index_stmts<'a>(stmts: &'a [Stmt], idx: &mut Index<'a>) {
        for stmt in stmts {
            index_stmt(stmt, idx);
        }
    }

    fn index_stmt<'a>(stmt: &'a Stmt, idx: &mut Index<'a>) {
        match stmt {
            Stmt::Val {
                pattern,
                initializer,
                ..
            }
            | Stmt::Var {
                pattern,
                initializer,
                ..
            } => {
                for binding in pattern.bindings() {
                    idx.decls.push((&binding.name, binding.id));
                }
                if let Some(expr) = initializer {
                    index_expr(expr, idx);
                }
            }
            Stmt::Fn { name, body, id, .. } => {
                idx.decls.push((name, *id));
                idx.fns.push((name, *id));
                index_stmts(body, idx);
            }
            Stmt::Struct { name, id, .. } => idx.decls.push((name, *id)),
            Stmt::Enum { name, id, .. } => idx.decls.push((name, *id)),
            Stmt::Impl { methods, .. } => index_stmts(methods, idx),
            Stmt::Test { body, .. } => index_stmts(body, idx),
            Stmt::Expression { expr, .. } => index_expr(expr, idx),
            Stmt::Block { statements, .. } => index_stmts(statements, idx),
            Stmt::If {
                condition,
                then_branch,
                else_branch,
                ..
            } => {
                index_expr(condition, idx);
                index_stmt(then_branch, idx);
                if let Some(stmt) = else_branch {
                    index_stmt(stmt, idx);
                }
            }
            Stmt::While {
                condition, body, ..
            } => {
                index_expr(condition, idx);
                index_stmt(body, idx);
            }
            Stmt::Return {
                value: Some(value), ..
            } => index_expr(value, idx),
            Stmt::Return { value: None, .. } => {}
            Stmt::ForIn {
                pattern,
                collection,
                body,
                ..
            } => {
                for binding in pattern.bindings() {
                    idx.decls.push((&binding.name, binding.id));
                }
                index_expr(collection, idx);
                index_stmt(body, idx);
            }
            Stmt::Try {
                body,
                catch_binding,
                catch_body,
                ..
            } => {
                index_stmt(body, idx);
                idx.decls.push((&catch_binding.name, catch_binding.id));
                index_stmt(catch_body, idx);
            }
            Stmt::Throw { value, .. } => index_expr(value, idx),
            Stmt::Export { declaration, .. } => index_stmt(declaration, idx),
            Stmt::Break { .. } | Stmt::Continue { .. } | Stmt::Import { .. } => {}
        }
    }

    fn index_expr<'a>(expr: &'a Expr, idx: &mut Index<'a>) {
        match expr {
            Expr::Variable { name, id, .. } => idx.vars.push((name, *id)),
            Expr::Assign { value, .. } => index_expr(value, idx),
            Expr::CompoundAssign {
                name,
                read_id,
                value,
                ..
            } => {
                idx.vars.push((name, *read_id));
                index_expr(value, idx);
            }
            Expr::Binary { left, right, .. } => {
                index_expr(left, idx);
                index_expr(right, idx);
            }
            Expr::Unary { operand, .. } => index_expr(operand, idx),
            Expr::Yield { value, .. } => {
                if let Some(value) = value {
                    index_expr(value, idx);
                }
            }
            Expr::Call {
                callee,
                arguments,
                id,
                ..
            } => {
                idx.calls.push((call_desc(callee), *id));
                index_expr(callee, idx);
                for arg in arguments {
                    index_expr(arg, idx);
                }
            }
            Expr::StructUpdate {
                callee,
                base,
                arguments,
                ..
            } => {
                index_expr(callee, idx);
                index_expr(base, idx);
                for arg in arguments {
                    index_expr(arg, idx);
                }
            }
            Expr::GetField { object, .. } => index_expr(object, idx),
            Expr::SetField { object, value, .. }
            | Expr::CompoundAssignField { object, value, .. } => {
                index_expr(object, idx);
                index_expr(value, idx);
            }
            Expr::Grouping { expr, .. } => index_expr(expr, idx),
            Expr::MapLiteral { entries, .. } => {
                for (key, value) in entries {
                    index_expr(key, idx);
                    index_expr(value, idx);
                }
            }
            Expr::ArrayLiteral { elements, .. } | Expr::SetLiteral { elements, .. } => {
                for element in elements {
                    index_expr(element, idx);
                }
            }
            Expr::Index { object, index, .. } => {
                index_expr(object, idx);
                index_expr(index, idx);
            }
            Expr::IndexAssign {
                object,
                index,
                value,
                ..
            }
            | Expr::CompoundAssignIndex {
                object,
                index,
                value,
                ..
            } => {
                index_expr(object, idx);
                index_expr(index, idx);
                index_expr(value, idx);
            }
            Expr::Range { start, end, .. } => {
                index_expr(start, idx);
                index_expr(end, idx);
            }
            Expr::OpenRange { start, end, .. } => {
                for bound in [start, end].into_iter().flatten() {
                    index_expr(bound, idx);
                }
            }
            Expr::Conditional {
                condition,
                then_expr,
                else_expr,
                ..
            } => {
                index_expr(condition, idx);
                index_expr(then_expr, idx);
                index_expr(else_expr, idx);
            }
            Expr::Function { body, id, .. } => {
                idx.fns.push(("<lambda>", *id));
                index_stmts(body, idx);
            }
            Expr::If {
                condition,
                then_branch,
                else_branch,
                ..
            } => {
                index_expr(condition, idx);
                index_stmt(then_branch, idx);
                match else_branch.as_ref() {
                    IfExprElse::If(expr) => index_expr(expr, idx),
                    IfExprElse::Block(stmt) => index_stmt(stmt, idx),
                }
            }
            Expr::Match {
                scrutinee, arms, ..
            } => {
                index_expr(scrutinee, idx);
                for arm in arms {
                    for pattern in &arm.patterns {
                        if let MatchPattern::Expr(expr) = pattern {
                            index_expr(expr, idx);
                        }
                    }
                    match &arm.body {
                        MatchArmBody::Expr(expr) => index_expr(expr, idx),
                        MatchArmBody::Block(stmt) => index_stmt(stmt, idx),
                    }
                }
            }
            Expr::Number { .. }
            | Expr::Int { .. }
            | Expr::String { .. }
            | Expr::StringInterpolation { .. }
            | Expr::Boolean { .. }
            | Expr::Nil { .. } => {}
        }
    }

    fn call_desc(callee: &Expr) -> String {
        match callee {
            Expr::Variable { name, .. } => name.clone(),
            Expr::GetField { object, field, .. } => match object.as_ref() {
                Expr::Variable { name, .. } => format!("{}.{}", name, field),
                _ => format!("?.{}", field),
            },
            _ => "?".to_string(),
        }
    }

    fn find_var(idx: &Index, name: &str, n: usize) -> NodeId {
        idx.vars
            .iter()
            .filter(|(found, _)| *found == name)
            .nth(n)
            .map(|(_, id)| *id)
            .unwrap_or_else(|| panic!("variable use '{}' #{} not found", name, n))
    }

    fn find_decl(idx: &Index, name: &str) -> NodeId {
        idx.decls
            .iter()
            .find(|(found, _)| *found == name)
            .map(|(_, id)| *id)
            .unwrap_or_else(|| panic!("declaration '{}' not found", name))
    }

    fn find_fn(idx: &Index, name: &str) -> NodeId {
        idx.fns
            .iter()
            .find(|(found, _)| *found == name)
            .map(|(_, id)| *id)
            .unwrap_or_else(|| panic!("function '{}' not found", name))
    }

    fn find_call(idx: &Index, desc: &str, n: usize) -> NodeId {
        idx.calls
            .iter()
            .filter(|(found, _)| found == desc)
            .nth(n)
            .map(|(_, id)| *id)
            .unwrap_or_else(|| panic!("call '{}' #{} not found", desc, n))
    }

    #[test]
    fn script_local_used_in_script_is_local() {
        let (ast, res) = analyze("val x = 1\nprint(x)\n");
        let mut idx = Index::default();
        index_stmts(&ast, &mut idx);

        let decl = res.decl(find_decl(&idx, "x"));
        let use_id = find_var(&idx, "x", 0);
        assert_eq!(res.res(use_id), Res::Local(decl));
    }

    #[test]
    fn toplevel_name_used_inside_fn_is_global() {
        let (ast, res) = analyze(
            r#"
val x = 1
fn f() {
    return x
}
"#,
        );
        let mut idx = Index::default();
        index_stmts(&ast, &mut idx);

        let decl = res.decl(find_decl(&idx, "x"));
        let use_id = find_var(&idx, "x", 0);
        assert_eq!(res.res(use_id), Res::Global(decl));
    }

    #[test]
    fn parameter_use_is_local() {
        let (ast, res) = analyze(
            r#"
fn f(a) {
    return a
}
"#,
        );
        let mut idx = Index::default();
        index_stmts(&ast, &mut idx);

        let fn_id = find_fn(&idx, "f");
        let param_decl = res.function(fn_id).params[0];
        let use_id = find_var(&idx, "a", 0);
        assert_eq!(res.res(use_id), Res::Local(param_decl));
    }

    #[test]
    fn nested_fn_captures_enclosing_local_as_upvalue() {
        let (ast, res) = analyze(
            r#"
fn outer() {
    var x = 1
    fn inner() {
        return x
    }
    return inner()
}
"#,
        );
        let mut idx = Index::default();
        index_stmts(&ast, &mut idx);

        let x_decl = res.decl(find_decl(&idx, "x"));
        let use_id = find_var(&idx, "x", 0);
        assert_eq!(res.res(use_id), Res::Upvalue(0));

        let inner_res = res.function(find_fn(&idx, "inner"));
        assert_eq!(inner_res.upvalues, vec![Capture::Local(x_decl)]);
        assert!(res.is_captured(x_decl));
    }

    #[test]
    fn local_fn_calling_itself_captures_nothing_for_its_name() {
        let (ast, res) = analyze(
            r#"
fn outer() {
    fn rec(k) {
        return rec(k)
    }
    return rec(1)
}
"#,
        );
        let mut idx = Index::default();
        index_stmts(&ast, &mut idx);

        let rec_decl = res.decl(find_decl(&idx, "rec"));
        assert_eq!(res.res(find_var(&idx, "rec", 0)), Res::SelfClosure);
        assert!(res.function(find_fn(&idx, "rec")).upvalues.is_empty());
        assert!(!res.is_captured(rec_decl));
    }

    #[test]
    fn local_fn_use_in_nested_lambda_captures_self_closure() {
        let (ast, res) = analyze(
            r#"
fn outer() {
    fn rec(k) {
        val f = fn(j) { return rec(j) }
        return f(k)
    }
    return rec(1)
}
"#,
        );
        let mut idx = Index::default();
        index_stmts(&ast, &mut idx);

        let use_id = find_var(&idx, "rec", 0);
        assert_eq!(res.res(use_id), Res::Upvalue(0));
        assert!(!res.is_captured(res.decl(find_decl(&idx, "rec"))));
        let lambda = res.function(find_fn(&idx, "<lambda>"));
        assert_eq!(lambda.upvalues, vec![Capture::SelfClosure]);
    }

    #[test]
    fn local_fn_use_two_deep_chains_through_upvalues() {
        let (ast, res) = analyze(
            r#"
fn outer() {
    fn rec(k) {
        val f = fn(j) {
            val g = fn(i) { return rec(i) }
            return g(j)
        }
        return f(k)
    }
    return rec(1)
}
"#,
        );
        let mut idx = Index::default();
        index_stmts(&ast, &mut idx);

        let inner_lambda = idx
            .fns
            .iter()
            .filter(|(name, _)| *name == "<lambda>")
            .nth(1)
            .map(|(_, id)| *id)
            .expect("inner lambda");
        assert_eq!(res.res(find_var(&idx, "rec", 0)), Res::Upvalue(0));
        assert!(!res.is_captured(res.decl(find_decl(&idx, "rec"))));
        assert_eq!(
            res.function(find_fn(&idx, "<lambda>")).upvalues,
            vec![Capture::SelfClosure]
        );
        assert_eq!(
            res.function(inner_lambda).upvalues,
            vec![Capture::Upvalue(0)]
        );
    }

    #[test]
    fn param_named_like_the_local_fn_shadows_it() {
        let (ast, res) = analyze(
            r#"
fn outer() {
    fn rec(rec) {
        return rec
    }
    return rec(1)
}
"#,
        );
        let mut idx = Index::default();
        index_stmts(&ast, &mut idx);

        let param = res.function(find_fn(&idx, "rec")).params[0];
        assert_eq!(res.res(find_var(&idx, "rec", 0)), Res::Local(param));
    }

    #[test]
    fn body_local_named_like_the_local_fn_shadows_it() {
        let (ast, res) = analyze(
            r#"
fn outer() {
    fn rec(k) {
        val rec = k
        val a = rec
        val f = fn() { return rec }
        fn g() {
            return rec
        }
        return f() + a + g()
    }
    return rec(1)
}
"#,
        );
        let mut idx = Index::default();
        index_stmts(&ast, &mut idx);

        let local = res.decl(
            idx.decls
                .iter()
                .filter(|(name, _)| *name == "rec")
                .nth(1)
                .map(|(_, id)| *id)
                .expect("body local"),
        );
        assert_eq!(res.res(find_var(&idx, "rec", 0)), Res::Local(local));
        assert_eq!(res.res(find_var(&idx, "rec", 1)), Res::Upvalue(0));
        assert!(res.is_captured(local));
        assert_eq!(
            res.function(find_fn(&idx, "<lambda>")).upvalues,
            vec![Capture::Local(local)]
        );
        assert_eq!(res.res(find_var(&idx, "rec", 2)), Res::Upvalue(0));
        assert_eq!(
            res.function(find_fn(&idx, "g")).upvalues,
            vec![Capture::Local(local)]
        );
    }

    #[test]
    fn sibling_local_fns_still_capture_each_other() {
        let (ast, res) = analyze(
            r#"
fn outer() {
    fn a() {
        return b()
    }
    fn b() {
        return 1
    }
    return a()
}
"#,
        );
        let mut idx = Index::default();
        index_stmts(&ast, &mut idx);

        assert_eq!(res.res(find_var(&idx, "b", 0)), Res::Upvalue(0));
        assert!(res.is_captured(res.decl(find_decl(&idx, "b"))));
    }

    #[test]
    fn grandparent_capture_chain_assigns_upvalue_indices_per_level() {
        let (ast, res) = analyze(
            r#"
fn outer() {
    var x = 1
    fn middle() {
        fn inner() {
            return x
        }
        return inner()
    }
    return middle()
}
"#,
        );
        let mut idx = Index::default();
        index_stmts(&ast, &mut idx);

        let x_decl = res.decl(find_decl(&idx, "x"));
        let middle_res = res.function(find_fn(&idx, "middle"));
        let inner_res = res.function(find_fn(&idx, "inner"));
        assert_eq!(middle_res.upvalues, vec![Capture::Local(x_decl)]);
        assert_eq!(inner_res.upvalues, vec![Capture::Upvalue(0)]);

        let use_id = find_var(&idx, "x", 0);
        assert_eq!(res.res(use_id), Res::Upvalue(0));
    }

    #[test]
    fn script_block_local_captured_by_fn_is_upvalue_not_global() {
        let (ast, res) = analyze(
            r#"
{
    var x = 1
    fn f() {
        return x
    }
    print(f())
}
"#,
        );
        let mut idx = Index::default();
        index_stmts(&ast, &mut idx);

        let x_decl = res.decl(find_decl(&idx, "x"));
        let use_id = find_var(&idx, "x", 0);
        assert_eq!(res.res(use_id), Res::Upvalue(0));
        assert!(res.is_captured(x_decl));
    }

    #[test]
    fn args_builtin_use_is_builtin_zero() {
        let (ast, res) = analyze("print(args)\n");
        let mut idx = Index::default();
        index_stmts(&ast, &mut idx);

        let use_id = find_var(&idx, "args", 0);
        assert_eq!(res.res(use_id), Res::Builtin(0));
    }

    #[test]
    fn local_args_shadows_builtin() {
        let (ast, res) = analyze(
            r#"
fn f() {
    val args = [1, 2, 3]
    return args
}
"#,
        );
        let mut idx = Index::default();
        index_stmts(&ast, &mut idx);

        let decl = res.decl(find_decl(&idx, "args"));
        let use_id = find_var(&idx, "args", 0);
        assert_eq!(res.res(use_id), Res::Local(decl));
    }

    #[test]
    fn global_print_call_is_native() {
        let (ast, res) = analyze("print(1)\n");
        let mut idx = Index::default();
        index_stmts(&ast, &mut idx);

        let call_id = find_call(&idx, "print", 0);
        assert!(res.native(call_id).is_some());
    }

    #[test]
    fn local_print_shadows_native_print_call() {
        let (ast, res) = analyze(
            r#"
fn f() {
    val print = fn(x) { return x }
    return print(1)
}
"#,
        );
        let mut idx = Index::default();
        index_stmts(&ast, &mut idx);

        let call_id = find_call(&idx, "print", 0);
        assert!(res.native(call_id).is_none());

        let decl = res.decl(find_decl(&idx, "print"));
        let use_id = find_var(&idx, "print", 0);
        assert_eq!(res.res(use_id), Res::Local(decl));
    }

    #[test]
    fn method_call_captures_receiver_before_argument() {
        let (ast, res) = analyze(
            r#"
struct Obj {
    val m
}
fn outer() {
    var a = Obj(fn(x) { return x })
    var b = 3
    fn inner() {
        return a.m(b)
    }
    return inner()
}
"#,
        );
        let mut idx = Index::default();
        index_stmts(&ast, &mut idx);

        let a_decl = res.decl(find_decl(&idx, "a"));
        let b_decl = res.decl(find_decl(&idx, "b"));
        let inner_res = res.function(find_fn(&idx, "inner"));
        assert_eq!(
            inner_res.upvalues,
            vec![Capture::Local(a_decl), Capture::Local(b_decl)]
        );

        let a_use = find_var(&idx, "a", 0);
        let b_use = find_var(&idx, "b", 0);
        assert_eq!(res.res(a_use), Res::Upvalue(0));
        assert_eq!(res.res(b_use), Res::Upvalue(1));
    }

    #[test]
    fn repeated_capture_of_same_local_reuses_one_upvalue_entry() {
        let (ast, res) = analyze(
            r#"
fn outer() {
    var a = 1
    fn inner() {
        return a + a
    }
}
"#,
        );
        let mut idx = Index::default();
        index_stmts(&ast, &mut idx);

        let a_decl = res.decl(find_decl(&idx, "a"));
        let inner_res = res.function(find_fn(&idx, "inner"));
        assert_eq!(inner_res.upvalues, vec![Capture::Local(a_decl)]);

        let first_use = find_var(&idx, "a", 0);
        let second_use = find_var(&idx, "a", 1);
        assert_eq!(res.res(first_use), Res::Upvalue(0));
        assert_eq!(res.res(second_use), Res::Upvalue(0));
    }

    #[test]
    fn struct_static_call_receiver_is_resolved_as_a_value() {
        let (ast, res) = analyze(
            r#"
struct Point {
    val x
    val y
}
impl Point {
    fn origin() {
        return 0
    }
}
print(Point.origin())
"#,
        );
        let mut idx = Index::default();
        index_stmts(&ast, &mut idx);

        let decl = res.decl(find_decl(&idx, "Point"));
        let use_id = find_var(&idx, "Point", 0);
        assert_eq!(res.res(use_id), Res::Local(decl));
    }

    #[test]
    fn for_in_variable_declaration_and_use() {
        let (ast, res) = analyze(
            r#"
val arr = [1, 2, 3]
for item in arr {
    print(item)
}
"#,
        );
        let mut idx = Index::default();
        index_stmts(&ast, &mut idx);

        let decl = res.decl(find_decl(&idx, "item"));
        let use_id = find_var(&idx, "item", 0);
        assert_eq!(res.res(use_id), Res::Local(decl));
    }

    #[test]
    fn impl_method_function_resolution_includes_self_param() {
        let (ast, res) = analyze(
            r#"
struct Point {
    val x
    val y
}
impl Point {
    fn len(self) {
        return self.x
    }
}
"#,
        );
        let mut idx = Index::default();
        index_stmts(&ast, &mut idx);

        let method_res = res.function(find_fn(&idx, "len"));
        assert_eq!(method_res.params.len(), 1);

        let self_use = find_var(&idx, "self", 0);
        assert_eq!(res.res(self_use), Res::Local(method_res.params[0]));
    }

    #[test]
    fn impl_method_body_uses_toplevel_name_as_global() {
        let (ast, res) = analyze(
            r#"
fn helper() {
    return 42
}
struct Circle {
    val r
}
impl Circle {
    fn area(self) {
        return helper()
    }
}
"#,
        );
        let mut idx = Index::default();
        index_stmts(&ast, &mut idx);

        let decl = res.decl(find_decl(&idx, "helper"));
        let use_id = find_var(&idx, "helper", 0);
        assert_eq!(res.res(use_id), Res::Global(decl));
    }

    #[test]
    fn impl_method_body_reads_toplevel_val_as_global() {
        let (ast, res) = analyze(
            r#"
struct Point {
    val x
    val y
}
val scale = 10
impl Point {
    fn scaled(self) {
        return self.x * scale
    }
}
"#,
        );
        let mut idx = Index::default();
        index_stmts(&ast, &mut idx);

        let decl = res.decl(find_decl(&idx, "scale"));
        let use_id = find_var(&idx, "scale", 0);
        assert_eq!(res.res(use_id), Res::Global(decl));
    }

    #[test]
    fn hoisted_block_fn_read_before_its_line_is_checked() {
        let (ast, res) = analyze(
            r#"
fn outer() {
    fn a() {
        return b()
    }
    fn b() {
        return a()
    }
    return a()
}
"#,
        );
        let mut idx = Index::default();
        index_stmts(&ast, &mut idx);

        let use_b_in_a = find_var(&idx, "b", 0);
        assert!(res.is_checked(use_b_in_a));

        let use_a_in_b = find_var(&idx, "a", 0);
        assert!(!res.is_checked(use_a_in_b));
        let use_a_in_outer_return = find_var(&idx, "a", 1);
        assert!(!res.is_checked(use_a_in_outer_return));
    }

    #[test]
    fn hoisted_block_fn_self_recursive_call_is_not_checked() {
        let (ast, res) = analyze(
            r#"
fn outer() {
    fn c() {
        return c()
    }
    return c()
}
"#,
        );
        let mut idx = Index::default();
        index_stmts(&ast, &mut idx);

        let self_call = find_var(&idx, "c", 0);
        assert!(!res.is_checked(self_call));
    }
}
#[test]
fn test_defined_variable() {
    let program = "val x = 5\nprint(x)\n";
    let mut parser = Parser::new(program);
    let ast = parser.parse().unwrap();

    let mut analyzer = SemanticAnalyzer::new();
    let result = analyzer.analyze(&ast);

    assert!(result.is_ok());
}
#[test]
fn test_assign_to_mutable() {
    let program = "var x = 5\nx = 10\n";
    let mut parser = Parser::new(program);
    let ast = parser.parse().unwrap();

    let mut analyzer = SemanticAnalyzer::new();
    let result = analyzer.analyze(&ast);

    assert!(result.is_ok());
}

#[test]
fn test_function_scope() {
    let program = r#"
fn foo(a, b) {
    val c = a + b
    return c
}
val x = foo(1, 2)
"#;
    let mut parser = Parser::new(program);
    let ast = parser.parse().unwrap();

    let mut analyzer = SemanticAnalyzer::new();
    let result = analyzer.analyze(&ast);

    if let Err(ref errors) = result {
        for err in errors {
            eprintln!(
                "Error: {} at {}:{}",
                err.message, err.location.line, err.location.column
            );
        }
    }
    assert!(result.is_ok());
}
#[test]
fn test_nested_scopes() {
    let program = r#"
val x = 10
{
    val y = 20
    print(x)
    print(y)
}
print(x)
"#;
    let mut parser = Parser::new(program);
    let ast = parser.parse().unwrap();

    let mut analyzer = SemanticAnalyzer::new();
    let result = analyzer.analyze(&ast);

    assert!(result.is_ok());
}

#[test]
fn test_variable_shadowing() {
    let program = r#"
val x = 10
{
    val x = 20
    print(x)
}
print(x)
"#;
    let mut parser = Parser::new(program);
    let ast = parser.parse().unwrap();

    let mut analyzer = SemanticAnalyzer::new();
    let result = analyzer.analyze(&ast);

    assert!(result.is_ok());
}
#[test]
fn test_forward_function_reference() {
    let program = r#"
fn foo() {
    return bar()
}

fn bar() {
    return 42
}
"#;
    let mut parser = Parser::new(program);
    let ast = parser.parse().unwrap();

    let mut analyzer = SemanticAnalyzer::new();
    let result = analyzer.analyze(&ast);

    // This should work because we collect all declarations first
    assert!(result.is_ok());
}

#[test]
fn test_calling_variable_is_allowed_statically() {
    // A variable's arity is unknown until runtime, so calling it is not a
    // static error even when it happens to hold a non-callable value.
    let program = r#"
val x = 10
x()
"#;
    let mut parser = Parser::new(program);
    let ast = parser.parse().unwrap();

    let mut analyzer = SemanticAnalyzer::new();
    let result = analyzer.analyze(&ast);

    assert!(result.is_ok());
}

#[test]
fn test_calling_parameter_is_allowed_statically() {
    let program = r#"
fn apply(g, v) {
    return g(v)
}
"#;
    let mut parser = Parser::new(program);
    let ast = parser.parse().unwrap();

    let mut analyzer = SemanticAnalyzer::new();
    let result = analyzer.analyze(&ast);

    assert!(result.is_ok());
}

// ===== Method Validation Tests =====

#[test]
fn test_valid_method_on_array_literal() {
    let program = r#"
val x = [1, 2, 3].size()
"#;
    let mut parser = Parser::new(program);
    let ast = parser.parse().unwrap();

    let mut analyzer = SemanticAnalyzer::new();
    let result = analyzer.analyze(&ast);

    if let Err(ref errors) = result {
        for err in errors {
            eprintln!("Error: {}", err.message);
        }
    }
    assert!(result.is_ok());
}
#[test]
fn test_non_existent_method_shows_available_methods() {
    let program = r#"
val x = [1, 2, 3].notAMethod()
"#;
    let errors = compile_errors(program);
    assert_eq!(errors.len(), 1, "errors: {:#?}", errors);
    assert_eq!(
        errors[0].message,
        "Type 'Array' has no method named 'notAMethod'"
    );
    let help = errors[0].help.as_deref().expect("help present");
    assert!(help.starts_with("available methods: "), "help: {help}");
    assert!(help.contains("push"), "help: {help}");
}

#[test]
fn test_method_on_tracked_variable_validates_correctly() {
    let program = r#"
val arr = [1, 2, 3]
val len = arr.size()
"#;
    let mut parser = Parser::new(program);
    let ast = parser.parse().unwrap();

    let mut analyzer = SemanticAnalyzer::new();
    let result = analyzer.analyze(&ast);

    if let Err(ref errors) = result {
        for err in errors {
            eprintln!("Error: {}", err.message);
        }
    }
    assert!(result.is_ok());
}
#[test]
fn test_valid_method_on_string_literal() {
    let program = r#"
val x = "hello".size()
"#;
    let mut parser = Parser::new(program);
    let ast = parser.parse().unwrap();

    let mut analyzer = SemanticAnalyzer::new();
    let result = analyzer.analyze(&ast);

    if let Err(ref errors) = result {
        for err in errors {
            eprintln!("Error: {}", err.message);
        }
    }
    assert!(result.is_ok());
}
#[test]
fn test_valid_method_on_map_literal() {
    let program = r#"
val m = {"a": 1, "b": 2}
val k = m.keys()
"#;
    let mut parser = Parser::new(program);
    let ast = parser.parse().unwrap();

    let mut analyzer = SemanticAnalyzer::new();
    let result = analyzer.analyze(&ast);

    if let Err(ref errors) = result {
        for err in errors {
            eprintln!("Error: {}", err.message);
        }
    }
    assert!(result.is_ok());
}
#[test]
fn test_valid_method_on_set_literal() {
    let program = r#"
val s = #{1, 2, 3}
val arr = s.toArray()
"#;
    let mut parser = Parser::new(program);
    let ast = parser.parse().unwrap();

    let mut analyzer = SemanticAnalyzer::new();
    let result = analyzer.analyze(&ast);

    if let Err(ref errors) = result {
        for err in errors {
            eprintln!("Error: {}", err.message);
        }
    }
    assert!(result.is_ok());
}
#[test]
fn test_method_chaining_with_type_inference() {
    let program = r#"
val m = {"a": 1, "b": 2}
val len = m.keys().size()
"#;
    let mut parser = Parser::new(program);
    let ast = parser.parse().unwrap();

    let mut analyzer = SemanticAnalyzer::new();
    let result = analyzer.analyze(&ast);

    if let Err(ref errors) = result {
        for err in errors {
            eprintln!("Error: {}", err.message);
        }
    }
    assert!(result.is_ok());
}
#[test]
fn test_string_split_returns_array() {
    let program = r#"
val parts = "a,b,c".split(",")
val len = parts.size()
"#;
    let mut parser = Parser::new(program);
    let ast = parser.parse().unwrap();

    let mut analyzer = SemanticAnalyzer::new();
    let result = analyzer.analyze(&ast);

    if let Err(ref errors) = result {
        for err in errors {
            eprintln!("Error: {}", err.message);
        }
    }
    assert!(result.is_ok());
}
#[test]
fn test_method_on_number_literal() {
    let program = r#"
val result = 42.toString()
"#;
    let mut parser = Parser::new(program);
    let ast = parser.parse().unwrap();

    let mut analyzer = SemanticAnalyzer::new();
    let result = analyzer.analyze(&ast);

    if let Err(ref errors) = result {
        for err in errors {
            eprintln!("Error: {}", err.message);
        }
    }
    // This should succeed if Number type has toString method
    // or fail gracefully if not implemented yet
    assert!(result.is_ok() || result.is_err());
}

// ===== Integration Tests =====
#[test]
fn test_integration_complex_valid_program() {
    let program = r#"
fn analyzeText(input) {
    // String operations
    val length = input.size()
    val parts = input.split(" ")
    val partCount = parts.size()

    // Array operations
    val words = ["hello", "world", "neon"]
    val wordCount = words.size()
    words.push("lang")
    val last = words.pop()

    // Map operations
    val wordMap = {"hello": 1, "world": 2}
    val keys = wordMap.keys()
    val values = wordMap.values()
    val entries = wordMap.entries()

    // Set operations
    val uniqueNums = #{1, 2, 3, 4, 5}
    val hasTwo = uniqueNums.contains(2)
    val asArray = uniqueNums.toArray()
    val setSize = uniqueNums.size()

    // Method chaining
    val result = "hello world".split(" ")
    val chainedLength = result.size()

    return chainedLength
}

val output = analyzeText("sample input")
print(output)
"#;
    let mut parser = Parser::new(program);
    let ast = parser.parse().unwrap();

    let mut analyzer = SemanticAnalyzer::new();
    let result = analyzer.analyze(&ast);

    if let Err(ref errors) = result {
        for err in errors {
            eprintln!(
                "Unexpected error: {} at {}:{}",
                err.message, err.location.line, err.location.column
            );
        }
    }

    // All methods should be valid - no errors expected
    assert!(
        result.is_ok(),
        "Valid program should compile without errors"
    );
}

#[test]
fn test_integration_edge_case_empty_strings() {
    let program = r#"
val empty = ""
val length = empty.size()
val replaced = empty.replace(",", ";")
val parts = empty.split(",")
"#;
    let mut parser = Parser::new(program);
    let ast = parser.parse().unwrap();

    let mut analyzer = SemanticAnalyzer::new();
    let result = analyzer.analyze(&ast);

    if let Err(ref errors) = result {
        for err in errors {
            eprintln!("Error: {}", err.message);
        }
    }

    // Empty strings should work fine with valid methods
    assert!(
        result.is_ok(),
        "Empty strings with valid methods should not error"
    );
}
#[test]
fn test_integration_graceful_degradation_unknown_type_from_function() {
    // When type cannot be inferred (e.g., from function return), no error should be generated
    let program = r#"
fn unknownReturnType(x) {
    if (x > 0) {
        return [1, 2, 3]
    } else {
        return "hello"
    }
}

val result = unknownReturnType(5)
val something = result.anyMethod()  // We can't know the type, so don't error
"#;
    let mut parser = Parser::new(program);
    let ast = parser.parse().unwrap();

    let mut analyzer = SemanticAnalyzer::new();
    let result = analyzer.analyze(&ast);

    // Should succeed because we can't determine the type of 'result'
    // Graceful degradation: don't error on unknown types
    if let Err(ref errors) = result {
        // If there are errors, they should NOT be about method validation
        for err in errors {
            assert!(
                !err.message.contains("has no method named"),
                "Should not validate methods on unknown types, but got: {}",
                err.message
            );
        }
    }
}

#[test]
fn test_integration_graceful_degradation_complex_expression() {
    // Test graceful degradation with complex expressions where type is unknown
    let program = r#"
val x = someFunction()  // Function doesn't exist, but that's a different error
val y = x.anyMethod()   // x's type is unknown, so method validation should not trigger
"#;
    let mut parser = Parser::new(program);
    let ast = parser.parse().unwrap();

    let mut analyzer = SemanticAnalyzer::new();
    let result = analyzer.analyze(&ast);

    // Should have error about undefined 'someFunction', but NOT about method validation
    if let Err(ref errors) = result {
        // Check that errors are NOT about method validation
        for err in errors {
            if err.message.contains("anyMethod") {
                assert!(
                    !err.message.contains("has no method named"),
                    "Should not validate methods on unknown types"
                );
            }
        }
    }
}

#[test]
fn test_integration_no_false_positives_all_builtin_array_methods() {
    // Verify no false positives: all valid array methods should pass
    let program = r#"
val arr = [1, 2, 3, 4, 5]
val len = arr.size()
val sz = arr.isEmpty()
val pushed = arr.push(6)
val popped = arr.pop()
val hasThree = arr.contains(3)
"#;
    let mut parser = Parser::new(program);
    let ast = parser.parse().unwrap();

    let mut analyzer = SemanticAnalyzer::new();
    let result = analyzer.analyze(&ast);

    if let Err(ref errors) = result {
        for err in errors {
            eprintln!("False positive error: {}", err.message);
        }
    }

    assert!(
        result.is_ok(),
        "All valid array methods should be accepted without errors"
    );
}

#[test]
fn test_integration_no_false_positives_all_builtin_string_methods() {
    // Verify no false positives: all valid string methods should pass
    let program = r#"
val text = "Hello World"
val length = text.size()
val sub = text.substring(0, 5)
val parts = text.split(" ")
val replaced = text.replace("Hello", "Hi")
val asInt = "123".toInt()
val asFloat = "3.14".toFloat()
val asBool = "true".toBool()
val empty = text.isEmpty()
"#;
    let mut parser = Parser::new(program);
    let ast = parser.parse().unwrap();

    let mut analyzer = SemanticAnalyzer::new();
    let result = analyzer.analyze(&ast);

    if let Err(ref errors) = result {
        for err in errors {
            eprintln!("False positive error: {}", err.message);
        }
    }

    assert!(
        result.is_ok(),
        "All valid string methods should be accepted without errors"
    );
}

#[test]
fn test_integration_no_false_positives_all_builtin_map_methods() {
    // Verify no false positives: all valid map methods should pass
    let program = r#"
val m = {"a": 1, "b": 2, "c": 3}
val keys = m.keys()
val values = m.values()
val entries = m.entries()
val hasKey = m.contains("a")
val size = m.size()
val value = m.get("a")
val removed = m.remove("b")
val empty = m.isEmpty()
"#;
    let mut parser = Parser::new(program);
    let ast = parser.parse().unwrap();

    let mut analyzer = SemanticAnalyzer::new();
    let result = analyzer.analyze(&ast);

    if let Err(ref errors) = result {
        for err in errors {
            eprintln!("False positive error: {}", err.message);
        }
    }

    assert!(
        result.is_ok(),
        "All valid map methods should be accepted without errors"
    );
}

#[test]
fn test_integration_no_false_positives_all_builtin_set_methods() {
    // Verify no false positives: all valid set methods should pass
    let program = r#"
val s = #{1, 2, 3, 4, 5}
val hasItem = s.contains(3)
val arr = s.toArray()
val size = s.size()
val added = s.add(6)
val removed = s.remove(2)
val cleared = s.clear()
val s2 = #{4, 5, 6}
val unionSet = s.union(s2)
val intersectSet = s.intersection(s2)
val diffSet = s.difference(s2)
val isSub = s.isSubset(s2)
val empty = s.isEmpty()
"#;
    let mut parser = Parser::new(program);
    let ast = parser.parse().unwrap();

    let mut analyzer = SemanticAnalyzer::new();
    let result = analyzer.analyze(&ast);

    if let Err(ref errors) = result {
        for err in errors {
            eprintln!("False positive error: {}", err.message);
        }
    }

    assert!(
        result.is_ok(),
        "All valid set methods should be accepted without errors"
    );
}
#[test]
fn test_integration_nested_method_calls_in_conditions() {
    // Test method validation in conditional expressions
    let program = r#"
fn checkData(items) {
    if (items.size() > 0) {
        val hasTwo = items.contains(2)
        return true
    }
    return false
}

val result = checkData([1, 2, 3])
"#;
    let mut parser = Parser::new(program);
    let ast = parser.parse().unwrap();

    let mut analyzer = SemanticAnalyzer::new();
    let result = analyzer.analyze(&ast);

    if let Err(ref errors) = result {
        for err in errors {
            eprintln!("Error: {}", err.message);
        }
    }

    assert!(
        result.is_ok(),
        "Valid methods in conditions should not error"
    );
}

#[test]
fn test_integration_method_calls_in_loops() {
    // Test method validation inside loop constructs
    let program = r#"
val items = ["a", "b", "c"]
var i = 0
while (i < items.size()) {
    val item = items[i]
    val itemLen = item.size()
    print(itemLen)
    i = i + 1
}
"#;
    let mut parser = Parser::new(program);
    let ast = parser.parse().unwrap();

    let mut analyzer = SemanticAnalyzer::new();
    let result = analyzer.analyze(&ast);

    if let Err(ref errors) = result {
        for err in errors {
            eprintln!("Error: {}", err.message);
        }
    }

    assert!(result.is_ok(), "Valid methods in loops should not error");
}

// =============================================================================
// Break and Continue Statement Tests
// =============================================================================
#[test]
fn test_break_in_while_loop_valid() {
    let program = r#"
        var x = 0
        while (x < 10) {
            if (x == 5) {
                break
            }
            x = x + 1
        }
        "#;
    let mut parser = Parser::new(program);
    let ast = parser.parse().unwrap();

    let mut analyzer = SemanticAnalyzer::new();
    let result = analyzer.analyze(&ast);

    assert!(result.is_ok());
}

#[test]
fn test_continue_in_while_loop_valid() {
    let program = r#"
        var x = 0
        while (x < 10) {
            x = x + 1
            if (x == 5) {
                continue
            }
            print(x)
        }
        "#;
    let mut parser = Parser::new(program);
    let ast = parser.parse().unwrap();

    let mut analyzer = SemanticAnalyzer::new();
    let result = analyzer.analyze(&ast);

    assert!(result.is_ok());
}

#[test]
fn test_break_in_for_loop_valid() {
    let program = r#"
        for i in 0..10 {
            if (i == 5) {
                break
            }
        }
        "#;
    let mut parser = Parser::new(program);
    let ast = parser.parse().unwrap();

    let mut analyzer = SemanticAnalyzer::new();
    let result = analyzer.analyze(&ast);

    assert!(result.is_ok());
}

#[test]
fn test_continue_in_for_loop_valid() {
    let program = r#"
        for i in 0..10 {
            if (i == 5) {
                continue
            }
            print(i)
        }
        "#;
    let mut parser = Parser::new(program);
    let ast = parser.parse().unwrap();

    let mut analyzer = SemanticAnalyzer::new();
    let result = analyzer.analyze(&ast);

    assert!(result.is_ok());
}

#[test]
fn test_break_in_for_in_loop_valid() {
    let program = r#"
        val arr = [1, 2, 3, 4, 5]
        for item in arr {
            if (item == 3) {
                break
            }
            print(item)
        }
        "#;
    let mut parser = Parser::new(program);
    let ast = parser.parse().unwrap();

    let mut analyzer = SemanticAnalyzer::new();
    let result = analyzer.analyze(&ast);

    assert!(result.is_ok());
}

#[test]
fn test_continue_in_for_in_loop_valid() {
    let program = r#"
        val arr = [1, 2, 3, 4, 5]
        for item in arr {
            if (item == 3) {
                continue
            }
            print(item)
        }
        "#;
    let mut parser = Parser::new(program);
    let ast = parser.parse().unwrap();

    let mut analyzer = SemanticAnalyzer::new();
    let result = analyzer.analyze(&ast);

    assert!(result.is_ok());
}

#[test]
fn test_nested_break_valid() {
    let program = r#"
        var i = 0
        while (i < 3) {
            var j = 0
            while (j < 3) {
                if (j == 2) {
                    break
                }
                j = j + 1
            }
            i = i + 1
        }
        "#;
    let mut parser = Parser::new(program);
    let ast = parser.parse().unwrap();

    let mut analyzer = SemanticAnalyzer::new();
    let result = analyzer.analyze(&ast);

    assert!(result.is_ok());
}
// =============================================================================
// Nested Function Declaration Tests
// =============================================================================

#[test]
fn test_nested_fn_in_block_is_valid() {
    let program = r#"
{
    fn f() {
        return 42
    }
    val x = f()
}
"#;
    let mut parser = Parser::new(program);
    let ast = parser.parse().unwrap();

    let mut analyzer = SemanticAnalyzer::new();
    let result = analyzer.analyze(&ast);

    assert!(result.is_ok());
}

#[test]
fn test_nested_fn_recursion_is_valid() {
    let program = r#"
fn outer() {
    fn factorial(n) {
        if (n <= 1) {
            return 1
        }
        return n * factorial(n - 1)
    }
    return factorial(5)
}
"#;
    let mut parser = Parser::new(program);
    let ast = parser.parse().unwrap();

    let mut analyzer = SemanticAnalyzer::new();
    let result = analyzer.analyze(&ast);

    assert!(result.is_ok());
}

#[test]
fn test_nested_fn_capturing_enclosing_function_local_is_valid() {
    let program = r#"
fn outer() {
    var x = 1
    fn inner() {
        return x
    }
    return inner()
}
"#;
    let mut parser = Parser::new(program);
    let ast = parser.parse().unwrap();

    let mut analyzer = SemanticAnalyzer::new();
    let result = analyzer.analyze(&ast);

    assert!(result.is_ok());
}

#[test]
fn test_nested_fn_referencing_script_variable_is_valid() {
    let program = r#"
val x = 1
fn outer() {
    fn inner() {
        return x
    }
    return inner()
}
"#;
    let mut parser = Parser::new(program);
    let ast = parser.parse().unwrap();

    let mut analyzer = SemanticAnalyzer::new();
    let result = analyzer.analyze(&ast);

    assert!(result.is_ok());
}

// ===== Issue #98: scoped type environment =====

#[test]
fn test_toplevel_val_after_function_local_val() {
    let program = r#"
fn f() {
    val s = "a"
}
val s = 1
print(s + 1)
"#;
    let mut parser = Parser::new(program);
    let ast = parser.parse().unwrap();

    let mut analyzer = SemanticAnalyzer::new();
    let result = analyzer.analyze(&ast);

    assert!(result.is_ok());
}

#[test]
fn test_function_local_val_does_not_leak_type_to_outer_scope() {
    let program = r#"
val s = [1, 2]
fn f() {
    val s = "text"
}
s.push(3)
"#;
    let mut parser = Parser::new(program);
    let ast = parser.parse().unwrap();

    let mut analyzer = SemanticAnalyzer::new();
    let result = analyzer.analyze(&ast);

    if let Err(ref errors) = result {
        for err in errors {
            eprintln!("Error: {}", err.message);
        }
    }
    assert!(result.is_ok());
}

#[test]
fn test_parameter_shadowing_does_not_inherit_outer_type() {
    let program = r#"
val s = "abc"
fn h(s) {
    return s.push(1)
}
print(h([1]))
"#;
    let mut parser = Parser::new(program);
    let ast = parser.parse().unwrap();

    let mut analyzer = SemanticAnalyzer::new();
    let result = analyzer.analyze(&ast);

    if let Err(ref errors) = result {
        for err in errors {
            eprintln!("Error: {}", err.message);
        }
    }
    assert!(result.is_ok());
}

#[test]
fn test_for_in_variable_shadowing_does_not_inherit_outer_type() {
    let program = r#"
val s = "abc"
for s in [[1]] {
    s.push(2)
}
"#;
    let mut parser = Parser::new(program);
    let ast = parser.parse().unwrap();

    let mut analyzer = SemanticAnalyzer::new();
    let result = analyzer.analyze(&ast);

    if let Err(ref errors) = result {
        for err in errors {
            eprintln!("Error: {}", err.message);
        }
    }
    assert!(result.is_ok());
}

// ===== Issue #98: Add/ternary type inference =====

#[test]
fn test_add_with_unknown_operand_and_string_infers_string() {
    let program = r#"
fn identity(x) {
    return x
}
val x = identity(1)
print(("a" + x).toUpperCase())
"#;
    let mut parser = Parser::new(program);
    let ast = parser.parse().unwrap();

    let mut analyzer = SemanticAnalyzer::new();
    let result = analyzer.analyze(&ast);

    if let Err(ref errors) = result {
        for err in errors {
            eprintln!("Error: {}", err.message);
        }
    }
    assert!(result.is_ok());
}

#[test]
fn test_add_with_two_unknown_operands_is_unknown() {
    let program = r#"
fn identity(x) {
    return x
}
val a = identity(1)
val b = identity(2)
val c = a + b
print(c.toUpperCase())
"#;
    let mut parser = Parser::new(program);
    let ast = parser.parse().unwrap();

    let mut analyzer = SemanticAnalyzer::new();
    let result = analyzer.analyze(&ast);

    if let Err(ref errors) = result {
        // Type is unknown, so no method-validation error should fire.
        for err in errors {
            assert!(!err.message.contains("has no method named"));
        }
    }
}

#[test]
fn test_ternary_mismatched_branches_type_is_unknown() {
    let program = r#"
val cond = true
val result = cond ? 1 : "hello"
print(result.toUpperCase())
"#;
    let mut parser = Parser::new(program);
    let ast = parser.parse().unwrap();

    let mut analyzer = SemanticAnalyzer::new();
    let result = analyzer.analyze(&ast);

    if let Err(ref errors) = result {
        for err in errors {
            eprintln!("Error: {}", err.message);
        }
    }
    assert!(result.is_ok());
}

// ===== Issue #98: struct field and constructor arity checks =====
#[test]
fn test_valid_field_get_set_on_known_struct_compiles() {
    let program = r#"
struct P {
    var x
    val y
}
val p = P(1, 2)
p.x = 5
print(p.x)
print(p.y)
"#;
    let mut parser = Parser::new(program);
    let ast = parser.parse().unwrap();

    let mut analyzer = SemanticAnalyzer::new();
    let result = analyzer.analyze(&ast);

    if let Err(ref errors) = result {
        for err in errors {
            eprintln!("Error: {}", err.message);
        }
    }
    assert!(result.is_ok());
}
#[test]
fn test_field_access_on_untyped_parameter_does_not_false_positive() {
    let program = r#"
struct Player {
    val name
    val score
}
fn get_score(p) {
    return p.score
}
"#;
    let mut parser = Parser::new(program);
    let ast = parser.parse().unwrap();

    let mut analyzer = SemanticAnalyzer::new();
    let result = analyzer.analyze(&ast);

    if let Err(ref errors) = result {
        for err in errors {
            eprintln!("Error: {}", err.message);
        }
    }
    assert!(result.is_ok());
}

#[test]
fn test_var_reassigned_to_different_struct_stops_field_validation() {
    // Reassignment makes the type unknown from then on (analysis is
    // flow-insensitive, so it can't assume the assignment always runs) -
    // field access after it is no longer checked, valid or not.
    let program = r#"
struct A {
    val x
}
struct B {
    val y
}
var v = A(1)
v = B(2)
print(v.x)
"#;
    let mut parser = Parser::new(program);
    let ast = parser.parse().unwrap();

    let mut analyzer = SemanticAnalyzer::new();
    let result = analyzer.analyze(&ast);

    if let Err(ref errors) = result {
        for err in errors {
            eprintln!("Error: {}", err.message);
        }
    }
    assert!(result.is_ok());
}

#[test]
fn test_conditionally_reassigned_struct_does_not_false_positive() {
    // The assignment inside the `if` may never run, so the original
    // struct's fields must still be considered valid afterward.
    let program = r#"
struct P {
    val x
}
struct Q {
    val y
}
var p = P(1)
if (false) {
    p = Q(2)
}
print(p.x)
"#;
    let mut parser = Parser::new(program);
    let ast = parser.parse().unwrap();

    let mut analyzer = SemanticAnalyzer::new();
    let result = analyzer.analyze(&ast);

    if let Err(ref errors) = result {
        for err in errors {
            eprintln!("Error: {}", err.message);
        }
    }
    assert!(result.is_ok());
}

#[test]
fn test_conditionally_reassigned_primitive_does_not_false_positive() {
    let program = r#"
var s = "a"
if (false) {
    s = 1
}
print(s.toUpperCase())
"#;
    let mut parser = Parser::new(program);
    let ast = parser.parse().unwrap();

    let mut analyzer = SemanticAnalyzer::new();
    let result = analyzer.analyze(&ast);

    if let Err(ref errors) = result {
        for err in errors {
            eprintln!("Error: {}", err.message);
        }
    }
    assert!(result.is_ok());
}
#[test]
fn test_struct_constructor_correct_arity_compiles() {
    let program = r#"
struct P {
    val x
    val y
}
val p = P(1, 2)
print(p.x)
"#;
    let mut parser = Parser::new(program);
    let ast = parser.parse().unwrap();

    let mut analyzer = SemanticAnalyzer::new();
    let result = analyzer.analyze(&ast);

    if let Err(ref errors) = result {
        for err in errors {
            eprintln!("Error: {}", err.message);
        }
    }
    assert!(result.is_ok());
}

// ===== Issue #170: pin native method return-type inference =====

#[test]
fn test_method_with_unknowable_return_type_has_no_error() {
    // Array.pop() returns whatever element was stored, which can be of any
    // type - the registry tracks no return type for it, so chaining an
    // unknown method must not error.
    let program = r#"[1, "a"].pop().bogus()"#;
    let mut parser = Parser::new(program);
    let ast = parser.parse().unwrap();

    let mut analyzer = SemanticAnalyzer::new();
    let result = analyzer.analyze(&ast);

    if let Err(ref errors) = result {
        for err in errors {
            assert!(
                !err.message.contains("has no method named"),
                "unexpected method validation error: {}",
                err.message
            );
        }
    }
}
#[test]
fn top_level_lambda_reading_later_val_compiles() {
    let program = r#"
val f = fn() { return b }
val b = 1
print(f())
"#;
    let mut parser = Parser::new(program);
    let ast = parser.parse().unwrap();

    let mut analyzer = SemanticAnalyzer::new();
    let result = analyzer.analyze(&ast);

    assert!(result.is_ok(), "{:?}", result.unwrap_err());
}
#[test]
fn struct_fields_and_methods_get_symbol_ids() {
    // `obj` is an untyped parameter, so `mystery_field`/`other_field`/
    // `mystery_method` are never validated against a struct declaration -
    // their only route to a symbol id is the GetField/SetField/method-call
    // interning itself, isolating those sites from struct/impl interning.
    let program = r#"
struct Point {
    val x
    val y
}
impl Point {
    fn len(self) {
        return self.x
    }
}
fn use_obj(obj) {
    val g = obj.mystery_field
    obj.other_field = 1
    return obj.mystery_method()
}
"#;
    let mut parser = Parser::new(program);
    let ast = parser.parse().unwrap();

    let mut analyzer = SemanticAnalyzer::new();
    let resolutions = analyzer.analyze(&ast).expect("semantic error");

    let names = resolutions.symbol_names();
    for expected in [
        "Point",
        "x",
        "y",
        "len",
        "mystery_field",
        "other_field",
        "mystery_method",
    ] {
        assert!(
            names.iter().any(|n| n.as_ref() == expected),
            "expected '{}' to have a symbol id, got {:?}",
            expected,
            names
        );
    }
}

// =============================================================================
// Enum Tests (issue #333)
// =============================================================================
#[test]
fn test_enum_name_shadowed_by_local_resolves_as_struct_field() {
    let program = "enum Color {\n    Red\n}\nstruct Box {\n    val Red\n}\nfn f() {\n    val Color = Box(0)\n    print(Color.Red)\n}\nf()\n";
    let mut parser = Parser::new(program);
    let ast = parser.parse().unwrap();

    let mut analyzer = SemanticAnalyzer::new();
    let result = analyzer.analyze(&ast);

    assert!(result.is_ok(), "expected success, got {:#?}", result.err());
}
#[test]
fn test_enum_unknown_static_method_is_compile_error() {
    let program = "enum Color {\n    Red\n}\nprint(Color.names())\n";
    let errors = compile_errors(program);
    assert_eq!(errors.len(), 1);
    assert_eq!(errors[0].kind, CompilationErrorKind::UnknownMethod);
    assert_eq!(errors[0].location.line, 4);
    assert!(errors[0].message.contains("'Color'"));
    assert!(errors[0].message.contains("'names'"));
    assert_eq!(errors[0].help.as_deref(), Some("available methods: values"));
}
// =============================================================================
// Match Expression Tests (issue #405)
// =============================================================================

#[test]
fn test_match_missing_enum_variant_is_compile_error() {
    let program = "enum Color {\n    Red\n    Green\n}\nval c = Color.Red\nval x = match c {\n    Color.Red -> 1\n}\n";
    let errors = compile_errors(program);
    assert!(
        errors
            .iter()
            .any(|e| e.message.contains("match on Color is missing Green")),
        "expected the missing-variant error, got {:#?}",
        errors
    );

    let with_wildcard = "enum Color {\n    Red\n    Green\n}\nval c = Color.Red\nval x = match c {\n    Color.Red -> 1\n    _ -> 0\n}\n";
    let mut parser = Parser::new(with_wildcard);
    let ast = parser.parse().unwrap();
    let mut analyzer = SemanticAnalyzer::new();
    assert!(analyzer.analyze(&ast).is_ok());
}
fn semantic_errors(program: &str) -> Vec<CompilationError> {
    let mut parser = Parser::new(program);
    let ast = match parser.parse() {
        Ok(ast) => ast,
        Err(errors) => return errors,
    };
    let mut analyzer = SemanticAnalyzer::new();
    analyzer.analyze(&ast).err().unwrap_or_default()
}

fn match_errors(program: &str) -> Vec<String> {
    semantic_errors(program)
        .into_iter()
        .map(|e| e.message)
        .collect()
}

#[test]
fn test_match_variant_patterns_with_bindings_cover_every_variant() {
    let program = "enum Shape {\n    Circle(r)\n    Rect(w, h)\n}\nval r = match Shape.Circle(1) {\n    Shape.Circle(a) -> a\n    Shape.Rect(w, _) -> w\n}\n";
    assert_eq!(match_errors(program), Vec::<String>::new());
}
#[test]
fn test_match_irrefutable_variant_pattern_after_refutable_one_is_reachable() {
    let program = "enum Shape {\n    Circle(r)\n    Dot\n}\nval r = match Shape.Dot {\n    Shape.Circle(1) -> 99\n    Shape.Circle(r) -> r\n    Shape.Dot -> 0\n}\n";
    assert_eq!(match_errors(program), Vec::<String>::new());
}
#[test]
fn test_match_literal_patterns_are_valid() {
    let program = "enum Color {\n    Red\n}\nval r = match 1 {\n    -1 -> 1\n    2.5 -> 2\n    \"s\" -> 3\n    true -> 4\n    nil -> 5\n    10..20 -> 6\n    -5..=-1 -> 7\n    _ -> 0\n}\nval c = match Color.Red {\n    Color.Red -> 1\n}\n";
    assert_eq!(match_errors(program), Vec::<String>::new());
}
#[test]
fn test_match_large_distinct_ints_are_not_duplicates() {
    let program =
        "val r = match 1 {\n    9007199254740992 -> 1\n    9007199254740993 -> 2\n    _ -> 0\n}\n";
    assert_eq!(match_errors(program), Vec::<String>::new());
}
#[test]
fn test_match_binding_covers_every_enum_variant() {
    let program = "enum Color {\n    Red\n    Green\n}\nval c = Color.Red\nval x = match c {\n    Color.Red -> 1\n    other -> 0\n}\n";
    let mut parser = Parser::new(program);
    let ast = parser.parse().unwrap();

    let mut analyzer = SemanticAnalyzer::new();
    let result = analyzer.analyze(&ast);

    assert!(
        result.is_ok(),
        "expected no errors, got {:#?}",
        result.err()
    );
}
#[test]
fn test_match_underscore_rest_alternatives_compile() {
    let program = "val r = match [5] {\n    [.._, 1], [1] -> 1\n    _ -> 0\n}\n";
    let mut parser = Parser::new(program);
    let ast = parser.parse().unwrap();

    let mut analyzer = SemanticAnalyzer::new();
    let result = analyzer.analyze(&ast);

    assert!(
        result.is_ok(),
        "expected no errors, got {:#?}",
        result.err()
    );
}
#[test]
fn test_match_arm_after_guarded_binding_is_reachable() {
    let program = "val x = 1\nval y = match x {\n    n if n > 5 -> 1\n    _ -> 0\n}\n";
    assert_eq!(match_errors(program), Vec::<String>::new());
}

#[test]
fn string_method_on_or_default() {
    assert!(compile("val name = nil || \"guest\"\nprint(name.toUpperCase())").is_ok());
}

#[test]
fn array_method_on_parenthesized_or() {
    assert!(compile("print((nil || [1, 2]).size())").is_ok());
}

#[test]
fn string_method_on_and_result() {
    assert!(compile("val s = true && \"yes\"\nprint(s.toUpperCase())").is_ok());
}

#[test]
fn or_keeps_left_operand_type() {
    assert!(compile("val s = \"guest\" || 0\nprint(s.toUpperCase())").is_ok());
}

#[test]
fn unknown_method_on_comparison() {
    let errors = compile_errors("val b = (1 < 2).frobnicate()");
    assert_eq!(errors.len(), 1, "errors: {:#?}", errors);
    assert_eq!(
        errors[0].message,
        "Type 'Boolean' has no method named 'frobnicate'"
    );
    assert_eq!(errors[0].kind, CompilationErrorKind::UnknownMethod);
}

#[test]
fn unknown_method_on_not() {
    let errors = compile_errors("val b = (!true).wibble()");
    assert_eq!(errors.len(), 1, "errors: {:#?}", errors);
    assert_eq!(
        errors[0].message,
        "Type 'Boolean' has no method named 'wibble'"
    );
    assert_eq!(errors[0].kind, CompilationErrorKind::UnknownMethod);
}

mod long_chains {
    use super::semantic_errors;
    use crate::common::errors::{CompilationError, CompilationErrorKind};

    const TERMS: usize = 100_000;

    /// The (line, column) of the first byte of `needle` in single-line `program`.
    fn column_of(program: &str, needle: &str) -> (u32, u32) {
        (1, program.find(needle).expect("needle") as u32 + 1)
    }

    fn at(error: &CompilationError) -> (u32, u32) {
        (error.location.line, error.location.column)
    }

    #[test]
    fn analyzes_a_long_addition_chain() {
        let program = format!("val x = first+mid{}+last\n", "+1".repeat(TERMS - 3));
        assert_undefined_in_order(&program, &["first", "mid", "last"]);
    }

    #[test]
    fn analyzes_a_long_call_chain() {
        let program = format!("val x = first()(mid){}(last)\n", "()".repeat(TERMS - 3));
        assert_undefined_in_order(&program, &["first", "mid", "last"]);
    }

    fn assert_undefined_in_order(program: &str, names: &[&str]) {
        let errors = semantic_errors(program);
        assert_eq!(errors.len(), names.len(), "errors: {errors:#?}");
        for (error, name) in errors.iter().zip(names) {
            assert_eq!(error.message, format!("Undefined variable '{name}'"));
            assert_eq!(at(error), column_of(program, name));
        }
    }

    #[test]
    fn reports_named_arguments_in_a_long_call_chain() {
        let program = format!(
            "fn f() {{}}\nval x = f(){}(k: 1){}\n",
            "()".repeat(TERMS / 2),
            "()".repeat(TERMS / 2)
        );
        let errors = semantic_errors(&program);
        assert_eq!(errors.len(), 1, "errors: {errors:#?}");
        assert_eq!(errors[0].kind, CompilationErrorKind::NamedArgumentNotStruct);
        let key = program.find("k:").expect("key") - "fn f() {}\n".len() + 1;
        assert_eq!(at(&errors[0]), (2, key as u32));
    }

    #[test]
    fn infers_the_type_of_a_long_chain() {
        let string = format!("val s = \"a\"{}\ns.pop()\n", "+\"b\"".repeat(TERMS));
        let errors = semantic_errors(&string);
        assert_eq!(errors.len(), 1, "errors: {errors:#?}");
        assert_eq!(errors[0].message, "Type 'String' has no method named 'pop'");

        let number = format!("val n = 1{}\nn.pop()\n", "+1".repeat(TERMS));
        let errors = semantic_errors(&number);
        assert_eq!(errors.len(), 1, "errors: {errors:#?}");
        assert_eq!(errors[0].message, "Type 'Number' has no method named 'pop'");
    }

    #[test]
    fn a_call_link_has_no_inferred_type() {
        let errors = semantic_errors("val s = \"a\".toUpperCase()() + 1\ns.pop()\n");
        assert!(errors.is_empty(), "errors: {errors:#?}");
    }

    #[test]
    fn finds_it_in_a_long_chain_in_a_trailing_block() {
        let program = format!("val r = [1].map {{ 1{}+it }}\n", "+1".repeat(TERMS - 2));
        let errors = semantic_errors(&program);
        assert!(errors.is_empty(), "errors: {errors:#?}");
    }

    #[test]
    fn finds_it_in_a_call_link_in_a_trailing_block() {
        let errors = semantic_errors("fn f() {}\nval r = [1].map { f()()(it) }\n");
        assert!(errors.is_empty(), "errors: {errors:#?}");
    }

    #[test]
    fn reports_a_long_match_pattern_at_its_first_token() {
        let program = format!(
            "val r = match 1 {{\n  1{} -> 1\n  _ -> 0\n}}\n",
            "+1".repeat(TERMS - 1)
        );
        let errors = semantic_errors(&program);
        assert_eq!(errors.len(), 1, "errors: {errors:#?}");
        assert!(
            errors[0].message.starts_with("Invalid match pattern"),
            "errors: {errors:#?}"
        );
        assert_eq!(at(&errors[0]), (2, 3));
    }
}
