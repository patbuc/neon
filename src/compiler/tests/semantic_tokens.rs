use super::module_graph::TempDir;
use crate::compiler::module_graph::EntryLocation;
use crate::compiler::semantic_tokens::SemanticToken;
use crate::compiler::{Compiler, semantic_tokens_to_json};
use std::fs;

/// One line per token: `line:column length type [modifiers]`.
fn tokens(source: &str) -> Vec<String> {
    let found = Compiler::new()
        .semantic_tokens(source, EntryLocation::None)
        .expect("source should analyze");
    found.iter().map(show).collect()
}

fn show(token: &SemanticToken) -> String {
    let json = crate::compiler::semantic_tokens::tokens_to_json(std::slice::from_ref(token));
    let modifiers = json
        .split("\"modifiers\":[")
        .nth(1)
        .expect("modifiers key")
        .trim_end_matches("}]")
        .trim_end_matches(']')
        .replace('"', "")
        .replace(',', ", ");
    format!(
        "{}:{} {} {} [{}]",
        token.line,
        token.column,
        token.length,
        json.split("\"type\":\"")
            .nth(1)
            .and_then(|rest| rest.split('"').next())
            .expect("type key"),
        modifiers
    )
}

fn module_tokens(dir_name: &str, files: &[(&str, &str)], entry: &str) -> Vec<String> {
    let dir = TempDir::new(dir_name);
    for (name, source) in files {
        fs::write(dir.0.join(name), source).expect("Failed to write module");
    }
    let main_path = dir.0.join("main.n");
    fs::write(&main_path, entry).expect("Failed to write main.n");
    Compiler::new()
        .semantic_tokens(entry, EntryLocation::File(main_path))
        .expect("source should analyze")
        .iter()
        .map(show)
        .collect()
}

#[test]
fn types_function_declaration_and_call() {
    let found = tokens("fn add(a, b) = a + b\nadd(1, 2)\n");

    assert!(found.contains(&"1:4 3 function [declaration]".to_string()));
    assert!(found.contains(&"2:1 3 function []".to_string()));
}

#[test]
fn marks_declared_name_with_declaration() {
    let found = tokens("var x = 1\nx = 2\n");

    assert_eq!(found, ["1:5 1 variable [declaration]", "2:1 1 variable []"]);
}

#[test]
fn types_parameter_declaration_and_use() {
    let found = tokens("fn id(a) = a\n");

    assert_eq!(
        found,
        [
            "1:4 2 function [declaration]",
            "1:7 1 parameter [declaration]",
            "1:12 1 parameter []"
        ]
    );
}

#[test]
fn types_implicit_it_as_parameter() {
    let found = tokens("print([1].map { it })\n");

    assert_eq!(
        found,
        ["1:1 5 function [defaultLibrary]", "1:17 2 parameter []"]
    );
}

#[test]
fn marks_val_as_readonly() {
    let found = tokens("val n = 1\nprint(n)\n");

    assert_eq!(
        found,
        [
            "1:5 1 variable [declaration, readonly]",
            "2:1 5 function [defaultLibrary]",
            "2:7 1 variable [readonly]"
        ]
    );
}

#[test]
fn leaves_readonly_off_var() {
    let found = tokens("var n = 1\nfor i in [1] { n = i }\n");

    assert_eq!(
        found,
        [
            "1:5 1 variable [declaration]",
            "2:5 1 variable [declaration]",
            "2:16 1 variable []",
            "2:20 1 variable []"
        ]
    );
}

#[test]
fn types_struct_enum_and_variant_names() {
    let source =
        "struct P {\n    val x\n}\nenum Color {\n    Red\n}\nval p = P(1)\nval c = Color.Red\n";

    let found = tokens(source);

    assert!(found.contains(&"1:8 1 struct [declaration]".to_string()));
    assert!(found.contains(&"4:6 5 enum [declaration]".to_string()));
    assert!(found.contains(&"5:5 3 enumMember [declaration]".to_string()));
    assert!(found.contains(&"7:9 1 struct []".to_string()));
    assert!(found.contains(&"8:9 5 enum []".to_string()));
    assert!(found.contains(&"8:15 3 enumMember []".to_string()));
}

#[test]
fn types_module_alias_and_uses() {
    let found = module_tokens(
        "semantic_tokens_alias",
        &[("utils.n", "pub val a = 1\n")],
        "use \"utils\" as u\nprint(u.a)\n",
    );

    assert!(found.contains(&"1:16 1 namespace [declaration]".to_string()));
    assert!(found.contains(&"2:7 1 namespace []".to_string()));
}

#[test]
fn types_import_export_by_kind() {
    let utils = "pub fn f() = 1\npub val v = 2\npub var w = 3\npub struct S {\n    val a\n}\npub enum E {\n    X\n}\n";
    let entry = "use \"utils\"\nutils.f()\nprint(utils.v)\nprint(utils.S(1))\nprint(utils.E.X)\nprint(utils.w)\n";

    let found = module_tokens("semantic_tokens_exports", &[("utils.n", utils)], entry);

    for expected in [
        "2:7 1 function []",
        "3:13 1 variable [readonly]",
        "4:13 1 struct []",
        "5:7 5 namespace []",
        "5:13 1 enum []",
        "5:15 1 enumMember []",
        "6:13 1 variable []",
    ] {
        assert!(
            found.contains(&expected.to_string()),
            "{expected} not in {found:?}"
        );
    }
}

#[test]
fn types_struct_update_through_module() {
    let utils = "pub struct S {\n    val a\n}\n";
    let entry = "use \"utils\"\nval base = utils.S(0)\nprint(utils.S(..base, a: 1))\n";

    let found = module_tokens("semantic_tokens_update", &[("utils.n", utils)], entry);

    for expected in ["3:7 5 namespace []", "3:13 1 struct []"] {
        assert!(
            found.contains(&expected.to_string()),
            "{expected} not in {found:?}"
        );
    }
}

#[test]
fn marks_print_sleep_and_args_with_default_library() {
    let found = tokens("print(1)\nsleep(1)\nprint(args)\n");

    assert_eq!(
        found,
        [
            "1:1 5 function [defaultLibrary]",
            "2:1 5 function [defaultLibrary]",
            "3:1 5 function [defaultLibrary]",
            "3:7 4 variable [defaultLibrary]"
        ]
    );
}

#[test]
fn types_local_named_print_as_variable() {
    let found = tokens("var print = 1\nprint = 2\n");

    assert_eq!(found, ["1:5 5 variable [declaration]", "2:1 5 variable []"]);
}

#[test]
fn types_captured_variable_like_its_declaration() {
    let found = tokens("fn f() {\n    var n = 1\n    return fn() {\n        return n\n    }\n}\n");

    assert!(found.contains(&"2:9 1 variable [declaration]".to_string()));
    assert!(found.contains(&"4:16 1 variable []".to_string()));
}

#[test]
fn leaves_fields_and_methods_after_dot_out() {
    let source = "struct P {\n    var x\n}\nimpl P {\n    fn get(self) = self.x\n}\nval p = P(1)\np.x = 2\nprint(p.get())\n";

    let found = tokens(source);

    assert!(
        found
            .iter()
            .all(|t| !t.starts_with("5:25") && !t.starts_with("8:3") && !t.starts_with("9:9")),
        "{found:?}"
    );
    assert!(found.contains(&"9:7 1 variable [readonly]".to_string()));
}

#[test]
fn counts_columns_and_length_in_characters() {
    let found = tokens("val n = 1\nval s = \"é\" + n\n");

    assert_eq!(
        found,
        [
            "1:5 1 variable [declaration, readonly]",
            "2:5 1 variable [declaration, readonly]",
            "2:15 1 variable [readonly]"
        ]
    );
}

#[test]
fn sorts_tokens_by_line_then_column() {
    let found = tokens("fn b() = a()\nfn a() = 1\n");

    assert_eq!(
        found,
        [
            "1:4 1 function [declaration]",
            "1:10 1 function []",
            "2:4 1 function [declaration]"
        ]
    );
}

#[test]
fn returns_tokens_for_resolved_names_with_undefined_variable() {
    let found = tokens("val a = 1\nprint(missing + a)\n");

    assert_eq!(
        found,
        [
            "1:5 1 variable [declaration, readonly]",
            "2:1 5 function [defaultLibrary]",
            "2:17 1 variable [readonly]"
        ]
    );
}

#[test]
fn returns_none_when_file_does_not_parse() {
    assert_eq!(
        semantic_tokens_to_json("val = ;\n", EntryLocation::None),
        None
    );
}

#[test]
fn renders_ticket_example_as_json() {
    let json = semantic_tokens_to_json(
        "fn add(a, b) = a + b\nval n = add(1, 2)\nvar print = 1\n",
        EntryLocation::None,
    )
    .expect("source should analyze");

    for expected in [
        r#"{"line":1,"column":4,"length":3,"type":"function","modifiers":["declaration"]}"#,
        r#"{"line":1,"column":8,"length":1,"type":"parameter","modifiers":["declaration"]}"#,
        r#"{"line":2,"column":5,"length":1,"type":"variable","modifiers":["declaration","readonly"]}"#,
        r#"{"line":2,"column":9,"length":3,"type":"function","modifiers":[]}"#,
        r#"{"line":3,"column":5,"length":5,"type":"variable","modifiers":["declaration"]}"#,
    ] {
        assert!(json.contains(expected), "{expected} not in {json}");
    }
}

#[test]
fn marks_local_val_readonly() {
    let found = tokens("fn f() {\n    val a = 1\n    var b = 2\n    return a + b\n}\n");

    assert!(found.contains(&"2:9 1 variable [declaration, readonly]".to_string()));
    assert!(found.contains(&"3:9 1 variable [declaration]".to_string()));
    assert!(found.contains(&"4:12 1 variable [readonly]".to_string()));
    assert!(found.contains(&"4:16 1 variable []".to_string()));
}

#[test]
fn marks_destructured_val_readonly() {
    let found = tokens("fn f() {\n    val (a, b) = [1, 2]\n    return a + b\n}\n");

    assert!(found.contains(&"2:10 1 variable [declaration, readonly]".to_string()));
    assert!(found.contains(&"2:13 1 variable [declaration, readonly]".to_string()));
    assert!(found.contains(&"3:12 1 variable [readonly]".to_string()));
    assert!(found.contains(&"3:16 1 variable [readonly]".to_string()));
}

#[test]
fn types_builtin_module_native_as_function_only() {
    let found = module_tokens(
        "semantic_tokens_native",
        &[],
        "use \"std/math\"\nprint(math.sqrt(4))\n",
    );

    assert!(
        found.contains(&"2:12 4 function []".to_string()),
        "{found:?}"
    );
}

#[test]
fn leaves_enum_method_after_dot_out() {
    let found = tokens("enum Color {\n    Red\n}\nprint(Color.values())\n");

    assert!(found.contains(&"4:7 5 enum []".to_string()));
    assert!(found.iter().all(|t| !t.starts_with("4:13")), "{found:?}");
}

#[test]
fn returns_none_when_import_does_not_compile() {
    let dir = TempDir::new("semantic_tokens_bad_import");
    fs::write(dir.0.join("utils.n"), "pub val x = missing\n").expect("Failed to write module");
    let main_path = dir.0.join("main.n");
    let entry = "use \"utils\"\nprint(utils.x)\n";
    fs::write(&main_path, entry).expect("Failed to write main.n");

    assert_eq!(
        semantic_tokens_to_json(entry, EntryLocation::File(main_path)),
        None
    );
}

#[test]
fn types_names_in_export_writes() {
    let utils = "pub var v = 1\n";
    let entry = "use \"utils\" as u\nu.v = 2\nu.v += 1\n";

    let found = module_tokens("semantic_tokens_writes", &[("utils.n", utils)], entry);

    for expected in [
        "2:1 1 namespace []",
        "2:3 1 variable []",
        "3:1 1 namespace []",
        "3:3 1 variable []",
    ] {
        assert!(
            found.contains(&expected.to_string()),
            "{expected} not in {found:?}"
        );
    }
}

#[test]
fn types_static_calls_on_exported_enum() {
    let utils = "pub enum E {\n    X(n)\n}\n";
    let entry = "use \"utils\" as u\nprint(u.E.X(1))\nprint(u.E.values())\n";

    let found = module_tokens("semantic_tokens_enum_calls", &[("utils.n", utils)], entry);

    for expected in [
        "2:7 1 namespace []",
        "2:9 1 enum []",
        "2:11 1 enumMember []",
        "3:7 1 namespace []",
        "3:9 1 enum []",
    ] {
        assert!(
            found.contains(&expected.to_string()),
            "{expected} not in {found:?}"
        );
    }
    assert!(found.iter().all(|t| !t.starts_with("3:11")), "{found:?}");
}

#[test]
fn types_variant_constructor_call() {
    let found = tokens("enum E {\n    A(n)\n}\nprint(E.A(1))\n");

    assert!(found.contains(&"4:7 1 enum []".to_string()));
    assert!(found.contains(&"4:9 1 enumMember []".to_string()));
}

#[test]
fn types_names_in_variant_write() {
    let found = tokens("enum Color {\n    Red\n}\nColor.Red = 3\n");

    assert!(found.contains(&"4:1 5 enum []".to_string()), "{found:?}");
    assert!(
        found.contains(&"4:7 3 enumMember []".to_string()),
        "{found:?}"
    );
}

#[test]
fn types_trailing_block_parameters() {
    let found = tokens("print([1].reduce(0) { a, b -> a + b })\n");

    for expected in [
        "1:23 1 parameter [declaration]",
        "1:26 1 parameter [declaration]",
        "1:31 1 parameter []",
        "1:35 1 parameter []",
    ] {
        assert!(
            found.contains(&expected.to_string()),
            "{expected} not in {found:?}"
        );
    }
}

#[test]
fn leaves_hidden_tuple_parameter_out() {
    let found = tokens("[[1, 2]].forEach { (a, b) -> print(a + b) }\n");

    assert_eq!(
        vec![
            "1:21 1 variable [declaration, readonly]",
            "1:24 1 variable [declaration, readonly]",
            "1:30 5 function [defaultLibrary]",
            "1:36 1 variable [readonly]",
            "1:40 1 variable [readonly]",
        ],
        found
    );
}

#[test]
fn types_lambda_parameters() {
    let found = tokens("val f = fn(p, q) { p + q }\n");

    for expected in [
        "1:12 1 parameter [declaration]",
        "1:15 1 parameter [declaration]",
        "1:20 1 parameter []",
        "1:24 1 parameter []",
    ] {
        assert!(
            found.contains(&expected.to_string()),
            "{expected} not in {found:?}"
        );
    }
}

#[test]
fn types_match_arm_bindings() {
    let source = "enum E {\n    A(n)\n}\nmatch E.A(1) {\n    E.A(m) -> print(m)\n    other -> print(other)\n}\n";

    let found = tokens(source);

    for expected in [
        "5:9 1 variable [declaration]",
        "5:21 1 variable []",
        "6:5 5 variable [declaration]",
        "6:20 5 variable []",
    ] {
        assert!(
            found.contains(&expected.to_string()),
            "{expected} not in {found:?}"
        );
    }
}

#[test]
fn types_catch_binding() {
    let found = tokens("try {\n    throw 1\n} catch (err) {\n    print(err)\n}\n");

    for expected in ["3:10 3 variable [declaration]", "4:11 3 variable []"] {
        assert!(
            found.contains(&expected.to_string()),
            "{expected} not in {found:?}"
        );
    }
}

#[test]
fn types_names_in_test_bodies() {
    let source = "test \"adds\" {\n    val a = 1\n    fn inner(p) { p + a }\n    print(inner(helper(a)))\n    print(Pt(1))\n}\nfn helper(x) { x }\nstruct Pt {\n    val x\n}\n";

    let found = tokens(source);

    for expected in [
        "2:9 1 variable [declaration, readonly]",
        "3:8 5 function [declaration]",
        "3:14 1 parameter [declaration]",
        "4:11 5 function []",
        "5:11 2 struct []",
    ] {
        assert!(
            found.contains(&expected.to_string()),
            "{expected} not in {found:?}"
        );
    }
    assert!(
        found.iter().all(|token| !token.starts_with("1:")),
        "{found:?}"
    );
}
