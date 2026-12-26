use super::*;

/// Each occurrence as `line role[ in container]`.
fn found(path: &str, source: &str, name: &str) -> Vec<String> {
    symbol_occurrences(source, symbol_language(path).unwrap(), name)
        .unwrap()
        .into_iter()
        .map(|found| {
            let role = match found.role {
                SymbolRole::Definition(kind) => kind.label(),
                SymbolRole::Local => "local",
                SymbolRole::Reference => "use",
            };
            let container = found.container.map(|name| format!(" in {name}"));
            format!("{} {role}{}", found.line, container.unwrap_or_default())
        })
        .collect()
}

#[test]
fn definitions_and_uses_are_told_apart_in_each_language() {
    for (path, source, name, expected) in [
        (
            "a.rs",
            "// load\nimpl<T> Store<T> {\n    pub fn load(&self) {}\n}\nfn run(s: S) {\n    s.load();\n    \"load\";\n    reload();\n}\ntrait Loads {\n    fn load(&self);\n}\n",
            "load",
            &["3 function in Store", "6 use", "11 function in Loads"][..],
        ),
        (
            "a.swift",
            "struct Store {\n    let size: Int\n    func load() {}\n}\nextension Store {\n    static func load(from url: URL) {}\n}\nfunc run() {\n    store.load()\n    Text(\"load\")\n}\n",
            "load",
            &["3 function in Store", "6 function in Store", "9 use"],
        ),
        (
            "a.ts",
            "export class Store {\n  load() {}\n}\nexport const load = () => 1;\nload(); // load\n",
            "load",
            &["2 function in Store", "4 value", "5 use"],
        ),
        (
            "a.ts",
            "enum Status {\n  load,\n  done = load,\n}\nStatus.load;\n",
            "load",
            &["2 value in Status", "3 use", "5 use"],
        ),
        (
            "a.py",
            "class Store:\n    def load(self):\n        pass\nload = 1\nstore.load()\n",
            "load",
            &["2 function in Store", "4 value", "5 use"],
        ),
        (
            "a.go",
            "package a\nfunc (s *Store[T]) Load() {}\nfunc run() { s.Load() }\n",
            "Load",
            &["2 function in Store", "3 use"],
        ),
        (
            "a.cpp",
            "class Store { void load(); };\nvoid Store::load() {}\nstatic int *load(int a) { return store.load(); }\n",
            "load",
            &[
                "1 function in Store",
                "2 function in Store",
                "3 function",
                "3 use",
            ],
        ),
        (
            "A.java",
            "class Store {\n  int size;\n  void load() { this.load(); }\n}\n",
            "load",
            &["3 function in Store", "3 use"],
        ),
    ] {
        assert_eq!(found(path, source, name), expected, "{path}");
    }
}

#[test]
fn a_destructured_name_is_a_definition_and_its_key_is_not() {
    for (path, source, expected) in [
        (
            "a.ts",
            "export const { load } = store;\nconst { load: other, x: [load = load] } = store;\nfunction run({ load }) {\n  const [...load] = store;\n}\n",
            &["1 value", "2 use", "2 value", "2 use", "3 local", "4 local"][..],
        ),
        (
            "a.py",
            "load, other = 1, 2\n(a, *load) = load\nstore.load, b = 1, 2\ndef run():\n    [load, c] = 1, 2\n",
            &["1 value", "2 value", "2 use", "3 use", "5 local"],
        ),
        ("a.swift", "let (load, other) = (1, 2)\n", &["1 value"]),
        ("a.cpp", "auto [load, other] = store;\n", &["1 value"]),
        (
            "a.rs",
            "fn run() {\n    let (load, other) = store;\n}\n",
            &["2 local"],
        ),
    ] {
        assert_eq!(found(path, source, "load"), expected, "{path}");
    }
}

#[test]
fn a_c_name_is_a_definition_inside_every_declarator() {
    let source = "class Store { const Foo &load() const; };\nFoo &Store::load() { return x; }\nFoo &load = store.load();\nint (*load)(void);\nvoid run(Foo &load) {}\n";
    assert_eq!(
        found("a.cpp", source, "load"),
        [
            "1 function in Store",
            "2 function in Store",
            "3 value",
            "3 use",
            "4 function",
            "5 local"
        ]
    );
}

#[test]
fn an_escaped_name_is_found_by_the_name_it_escapes() {
    for (path, source, name, expected) in [
        (
            "a.rs",
            "impl r#type {\n    fn r#match() {}\n}\nfn run() { r#type::r#match(); }\n",
            "match",
            &["2 function in type", "4 use"][..],
        ),
        (
            "a.swift",
            "struct Store {\n    static func `default`() {}\n}\nStore.`default`()\n",
            "default",
            &["2 function in Store", "4 use"],
        ),
        (
            "a.js",
            "class Store {\n  #load() {}\n  run() { this.#load(); }\n}\n",
            "load",
            &["2 function in Store", "3 use"],
        ),
    ] {
        assert_eq!(found(path, source, name), expected, "{path}");
    }
}

#[test]
fn names_bound_inside_a_function_are_not_definitions() {
    for (path, source) in [
        ("a.rs", "fn run(load: u8) {\n    let load = 1;\n}\n"),
        ("a.swift", "func run(load: Int) {\n    let load = 1\n}\n"),
        (
            "a.ts",
            "function run(load: number) {\n  const load = 1;\n}\n",
        ),
        ("a.js", "function* run(load) {\n  const load = 1;\n}\n"),
        ("a.go", "package a; func run(load int) {\n\tload := 1\n}\n"),
    ] {
        assert_eq!(
            found(path, source, "load"),
            ["1 local", "2 local"],
            "{path}"
        );
    }
}

#[test]
fn a_swift_extension_uses_the_type_it_extends() {
    assert_eq!(
        found(
            "a.swift",
            "extension Store {}\nenum Store { case one }\n",
            "Store"
        ),
        ["1 use", "2 type"]
    );
}
