// Renders a sample of every language natively and in the web engine with built-in and run-time highlighting, and fails on any difference.
// Run after scripts/build-diff-web.sh: node scripts/web-grammar-parity.mjs
import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { join } from "node:path";

import { compileGrammar, linkGrammar } from "../web/review/src/local/linkGrammar.ts";

const root = join(import.meta.dirname, "..");
const wasm = join(root, "web/review/src/wasm");
const samples = {
  "View.m": "#import \"View.h\"\n@interface View : NSObject\n@property NSString *title;\n@end\nvoid show(View *v) { [v setTitle:@\"hello\"]; }\n",
  "View.mm": "#import <Foundation/Foundation.h>\nauto label = [view title]; // objc++\n",
  "project.pbxproj": "{ /* section */ objects = (Alpha, \"B\\\"eta\"); // tail\n name = App; }\n",
  "Build.xcconfig": "#include \"Base.xcconfig\"\nPRODUCT_NAME[sdk=iphoneos*] = $(TARGET_NAME) // note\n",
  ".gitignore": "# build\n!app/**/test?.[ch]\n",
  ".gitattributes": "# text\n*.rs text eol=lf\n",
  "CODEOWNERS": "# files\n/src/** @org/app-team\n",
  "go.mod": "module example.org/demo\n\ngo 1.24\nrequire example.org/lib v1.2.3 // indirect\n",
  "go.work": "go 1.24\nuse (\n \"./hello\" // local\n)\n",
  "greet.ex": "defmodule Demo do\n @doc \"\"\"\n docs\n \"\"\"\n def greet(x), do: ~s(hi #{format(\")\")})\nend\n",
  "Main.hs": "module Main where\n{- outer {- inner -} fin -}\nfold' x = Just 'x' -- note\n",
  "Main.elm": "module Main exposing (letter)\n{- outer {- inner -} fin -}\nletter = Just 'x'\n",
  "Main.purs": "module Main where\n{- outer {- inner -} fin -}\nfold' x = Just 'x'\n",
  "Main.lean": "/- outer /- inner -/ fin -/\n@[simp] theorem add_zero' (n : ℕ) : n + 0 = n := by simp -- note\n",
  "main.ml": "(* outer (* inner *) fin *)\nlet id (x : 'a) = ('q', x)\n",
  "main.fsx": "(* outer (* inner *) fin *)\nlet id (x : 'a) = ('q', x) // note\nlet raw = \"\"\"he said \"hello\" \"\"\"\n",
  "main.clj": "(do ; note\n (my-fn! :name \\\" \"hello\"))\n",
  "init.el": "(progn ; note\n (my-fn! :name ?\\\" \"hello\"))\n",
  "main.scm": "#| outer #| inner |# fin |#\n(my-fn! #\\\" \"hello\")\n",
  "main.rkt": "#lang racket\n#| outer #| inner |# fin |#\n(my-fn! #\\\" \"hello\")\n",
  "main.lisp": "#| outer #| inner |# fin |#\n(my-fn! :name #\\\" \"hello\")\n",
  "main.wgsl": "/* outer /* inner */ fin */\n@fragment fn main() -> @location(0) vec4<f32> { return vec4<f32>(1.0); }\n",
  "main.frag": "#version 450\n/* \" */ layout(location=0) out vec4 color;\nvoid main() { color = vec4(1.0); }\n",
  "main.hlsl": "#include \"common.hlsl\"\n/* \" */ float4 main() : SV_Target { return float4(1,0,0,1); }\n",

  "README.md":
    "# Title\n\nSome *emphasis*, `code`, and [a link](https://example.com).\n\n```rust\nfn x() {}\n```\n",
  "src/lib.rs": '// note\npub fn answer(name: &str) -> String {\n    format!("hi {name}")\n}\n',
  "Sources/App.swift":
    '// note\nstruct App { let name = "hi"\n  func run() -> Int { return 1 } }\n',
  "web/app.js": "// note\nexport const greet = (name) => `hi ${name}`;\nclass A extends B {}\n",
  "web/app.jsx": 'export default function App() {\n  return <div className="x">{1}</div>;\n}\n',
  "web/app.ts": "// note\ninterface User { name: string }\nexport function f(u: User): void {}\n",
  "web/App.tsx":
    'export function App(): JSX.Element {\n  return <main className="app">{1}</main>;\n}\n',
  "tool.py": '# note\ndef greet(name: str) -> str:\n    return f"hi {name}"\n',
  "main.go": '// note\npackage main\nfunc main() { fmt.Println("hi", 42) }\n',
  "Main.java": '// note\npublic class Main { static int x = 42; String s = "hi"; }\n',
  "Main.kt": '// note\nfun greet(name: String) = "Hello $name"\nval raw = """a ${1 + 2}"""\n',
  "main.c": '// note\n#include <stdio.h>\nint main(void) { printf("hi %d", 42); return 0; }\n',
  "Program.cs": '// note\npublic class Greeter { string Name = $"Hello {1}"; }\n',
  "main.cpp": "// note\ntemplate <typename T> class Box { T value; };\nint main() { return 0; }\n",
  "greet.rb": "# note\ndef greet(name)\n  <<~TEXT\n    Hello #{name}\n  TEXT\nend\n",
  "run.sh": '# note\nfor f in *.txt; do\n  echo "file $f" && exit 0\ndone\n',
  "config.fish": '# note\nfunction greet\n    echo "hi $argv"\nend\n',
  "app.ftl":
    "# note\nhello = Hello, { $name }!\nitems = { $count ->\n    [one] One\n   *[other] Many\n}\n",
  "index.html":
    '<!-- note -->\n<div class="x"><p>hi</p></div>\n<style>.x { color: #fff; }</style>\n<script>const n = 42;</script>\n',
  "style.css": "/* note */\n.a > b { color: #fff; margin: 0 4px; }\n",
  "data.json": '{ "name": "hi", "count": 42, "ok": true }\n',
  "index.php": "<?php\n// note\nfunction greet($name) { return <<<EOT\nHello {$name}\nEOT; }\n",
  "Cargo.toml": '# note\n[package]\nname = "x"\nversion = 1\n',
  "ci.yml": "# note\non: push\njobs: { build: { runs-on: ubuntu } }\n",
  "query.sql": "-- note\nSELECT name FROM users WHERE id = 'a' LIMIT 10;\n",
  "Info.plist": '<?xml version="1.0"?>\n<!-- note -->\n<plist><key>Name</key></plist>\n',
  "build.ps1": '# note\nfunction Get-Hi { param($Name) Write-Host "hi $Name" }\n',
  "build.bat": "@echo off\nREM note\nset NAME=hi\necho %NAME%\n",
  "settings.ini": "; note\n[section]\nkey = value\n",
  "CMakeLists.txt": "# note\ncmake_minimum_required(VERSION 3.20)\nproject(x LANGUAGES C)\n",
  "Token.sol": "// note\ncontract Token { uint256 public total = 42; function f() public {} }\n",
  "main.zig": "// note\npub fn main() void { const x: u32 = 42; _ = x; }\n",
  "flake.nix": '# note\n{ pkgs, ... }: { name = "x"; value = 42; }\n',
  "init.lua": '-- note\nlocal function greet(name) return "hi " .. name end\n',
  Makefile: "# note\nbuild: main.o\n\tcc -o app main.o\n",
  "main.dart": '// note\nclass Greeter { final String name = "Hello"; }\n',
  Dockerfile: '# note\nFROM rust:1.90 AS build\nENTRYPOINT ["/app"]\n',
  justfile: '# note\nset shell := ["bash", "-c"]\nbuild:\n  cargo build\n',
  "api.proto": '// note\nsyntax = "proto3";\nmessage User { string name = 1; }\n',
  "main.tf": '# café\nresource "example" "web" {}\n',
  "Build.scala": '/* nested /* café */ */\nobject Build { val x = """界""" }\n',
  "query.gql": "query Find($id: ID!) { node(id: $id) { name } }\n",
  "theme.scss": "@mixin theme($color) { color: $color; }\n",
  Jenkinsfile: "@Library('shared')\npipeline { agent any }\n",
  "doc.tex": "\\section{Café} % note\n$x + 1$\n",
  "analysis.R": '# note\nscore <- function(x) if (x > 0) "up" else "down"\n',
  "main.tf":
    '# note\nresource "aws_s3_bucket" "logs" {\n  bucket = "jayjay-logs"\n  enabled = true\n}\n',
  "Main.scala":
    '// note\nobject Greeter {\n  def greet(name: String): String = "Hello"\n}\n',
};

const native = JSON.parse(
  execFileSync(
    "cargo",
    ["run", "--locked", "--quiet", "-p", "jj-diff-web", "--example", "render_native"],
    {
      cwd: root,
      input: JSON.stringify(samples),
      maxBuffer: 1 << 26,
      stdio: ["pipe", "pipe", "inherit"],
    },
  ).toString(),
);

const engine = await import(join(wasm, "engine/jj_diff.js"));
await engine.default({
  module_or_path: readFileSync(join(wasm, "engine/jj_diff_bg.wasm")),
});
const manifest = JSON.parse(readFileSync(join(wasm, "grammars.json"), "utf8"));
const linked = new Map();
const register = async (language) => {
  const { grammar, requires, injections } = manifest.languages[language];
  for (const required of requires) await register(required);
  if (!linked.has(grammar)) {
    const bytes = readFileSync(join(wasm, "grammars", `${grammar}.wasm`));
    linked.set(grammar, linkGrammar(engine, await compileGrammar(bytes), manifest.imports));
  }
  const query = readFileSync(join(wasm, "queries", `${language}.scm`), "utf8");
  engine.register_grammar(language, linked.get(grammar), query, injections);
};

const covered = new Set();
let failures = 0;
for (const [path, source] of Object.entries(samples)) {
  const language = engine.language_for(path, source);
  const required = language === "markdown" ? engine.markdown_fence_languages(source) : [language];
  for (const name of required) if (manifest.languages[name]) await register(name);
  const web = engine.render_diff(path, "", source, false, true, false, false);
  const highlighted = JSON.parse(web).rows.some((row) =>
    row.cells.some((cell) => cell?.spans.some((span) => span.token !== "Plain")),
  );
  covered.add(language);
  const same = web === native[path] && highlighted;
  if (!same) failures++;
  console.log(`${same ? "same" : "DIFFERENT"}  ${language.padEnd(12)} ${path}`);
}
const lexical = [
  "gitignore",
  "gitattributes",
  "gomod",
  "clojure",
  "objc",
  "objcpp",
  "openstep",
  "xcconfig",
  "codeowners",
  "gowork",
  "elixir",
  "haskell",
  "purescript",
  "lean",
  "ocaml",
  "fsharp",
  "commonlisp",
  "wgsl",
  "glsl",
  "hlsl",

  "batch",
  "cmake",
  "csharp",
  "dart",
  "dockerfile",
  "fluent",
  "graphql",
  "groovy",
  "hcl",
  "ini",
  "json",
  "just",
  "kotlin",
  "latex",
  "make",
  "markdown",
  "php",
  "proto",
  "r",
  "ruby",
  "scala",
  "scss",
  "solidity",
  "sql",
  "toml",
  "xml",
  "yaml",
];
for (const language of lexical) {
  if (manifest.languages[language]) {
    failures++;
    console.log(`unexpected grammar asset for built-in language: ${language}`);
  }
}
const missing = [...lexical, ...Object.keys(manifest.languages)].filter(
  (language) => !covered.has(language) && !["jsx", "bash"].includes(language),
);
if (missing.length) {
  failures++;
  console.log(`no sample for: ${missing.join(", ")}`);
}
console.log(failures ? `${failures} failed` : `all ${covered.size} languages match native output`);
process.exitCode = failures ? 1 : 0;
