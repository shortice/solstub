//! Static documentation site generator written in Rust.
//!
//! It renders the contents of [`crate::docs`] into a self-contained website.
//! No JavaScript, no template engine, no network dependencies.

use std::fmt::Write as _;
use std::path::Path;

use anyhow::{Context, Result};

use crate::docs;

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn page(title: &str, body: &str) -> String {
    format!(r#"<!doctype html>
<html lang="en"><head><meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1">
<title>{title} — solstub</title>
<style>
:root {{ color-scheme: light dark; --fg:#1c1e21; --bg:#fff; --muted:#57606a; --line:#d0d7de; --accent:#0969da; }}
@media (prefers-color-scheme: dark) {{ :root {{ --fg:#e6edf3; --bg:#0d1117; --muted:#8b949e; --line:#30363d; --accent:#58a6ff; }} }}
* {{ box-sizing:border-box }} body {{ margin:0; background:var(--bg); color:var(--fg); font:16px/1.6 system-ui,-apple-system,"Segoe UI",sans-serif }}
.wrap {{ max-width:960px; margin:0 auto; padding:2rem 1.25rem 4rem }}
header {{ border-bottom:1px solid var(--line); padding-bottom:1rem; margin-bottom:2rem }}
h1 {{ font-size:2.2rem; margin:0 0 .25rem }} h2 {{ margin-top:2.4rem; border-bottom:1px solid var(--line); padding-bottom:.3rem }}
a {{ color:var(--accent) }} nav a {{ margin-right:1rem }} code,pre {{ font-family:ui-monospace,SFMono-Regular,Consolas,monospace }}
pre {{ background:color-mix(in srgb,var(--fg) 6%,var(--bg)); padding:1rem; overflow:auto; border-radius:8px }}
table {{ border-collapse:collapse; width:100% }} th,td {{ border:1px solid var(--line); padding:.5rem .75rem; text-align:left; vertical-align:top }}
th {{ background:color-mix(in srgb,var(--fg) 5%,var(--bg)) }} .card {{ border:1px solid var(--line); border-radius:8px; padding:.75rem 1rem; margin:.75rem 0 }}
.muted {{ color:var(--muted) }}
</style></head><body><div class="wrap">
<header><h1><a href="index.html">solstub</a></h1><div class="muted">{tagline}</div>
<nav><a href="features.html">Features</a><a href="limitations.html">Limitations</a><a href="guide.html">Guide</a><a href="tutorial.html">C++ → Lua</a><a href="compile-commands.html">compile_commands</a></nav></header>
{body}
</div></body></html>"#, title = esc(title), tagline = esc(docs::TAGLINE), body = body)
}

fn table(rows: &[(&str, &str)]) -> String {
    let mut out = String::from("<table><thead><tr><th>Item</th><th>Description</th></tr></thead><tbody>");
    for (a, b) in rows {
        let _ = writeln!(out, "<tr><td><code>{}</code></td><td>{}</td></tr>", esc(a), esc(b));
    }
    out.push_str("</tbody></table>");
    out
}

/// Generate the whole static site into `out`.
pub fn build(out: &Path) -> Result<()> {
    std::fs::create_dir_all(out).with_context(|| format!("creating {}", out.display()))?;

    let index = format!(r#"
<h2>What it does</h2>
<p>solstub turns ordinary sol2 registrations into <a href="https://luals.github.io/wiki/annotations/">LuaLS</a>
<code>.lua</code> stubs. It parses C++ directly with a tree-sitter backed Rust parser; no runtime instrumentation is required.</p>
<pre>{quickstart}</pre>
<h2>Commands</h2>
{commands}
<p><a href="tutorial.html">See a full C++ → Lua example →</a></p>
<p><a href="guide.html">Read the general guide →</a></p>
"#, quickstart = esc(docs::QUICKSTART), commands = table(docs::COMMANDS));
    std::fs::write(out.join("index.html"), page("Documentation", &index))?;

    let features = format!("<h2>Supported features</h2>{}", table(docs::FEATURES));
    std::fs::write(out.join("features.html"), page("Features", &features))?;

    let limits = format!("<h2>Known limitations</h2>{}", table(docs::LIMITATIONS));
    std::fs::write(out.join("limitations.html"), page("Limitations", &limits))?;

    let guide = format!(r#"
<h2>Workflow</h2>
<ol>
<li>Register your API with sol2 in normal C++ code.</li>
<li>Run <code>solstub from-cpp</code> on the entry point.</li>
<li>Point LuaLS at the generated <code>.lua</code> file.</li>
</ol>
<h2>Type mapping</h2>
{typemap}
<h2>Annotation tags in comments</h2>
<p><code>/// @param name TYPE</code>, <code>/// @return TYPE</code>,
<code>/// @type TYPE</code> and <code>/// @readonly</code> override inferred types.</p>
<h2>Building the docs</h2>
<pre>{build}</pre>
<p>The documentation content lives in Rust source and is rendered by the solstub CLI.</p>
"#, typemap = table(docs::TYPE_MAP), build = esc(docs::BUILD));
    std::fs::write(out.join("guide.html"), page("Guide", &guide))?;

    let tutorial = format!(r#"
<h2>C++ input</h2>
<pre>{cpp}</pre>
<h2>Generate the stub</h2>
<pre>solstub from-cpp src/host.cpp api.lua --module demo</pre>
<h2>Generated Lua</h2>
<pre>{lua}</pre>
<h2>How each registration maps</h2>
{notes}
<p>Next: <a href="compile-commands.html">use compile_commands.json for larger projects</a>.</p>
"#, cpp = esc(docs::TUTORIAL_CPP), lua = esc(docs::TUTORIAL_LUA), notes = table(docs::TUTORIAL_NOTES));
    std::fs::write(out.join("tutorial.html"), page("C++ to Lua", &tutorial))?;

    let compile = format!(r#"
<h2>Why use a compilation database</h2>
<p>For larger projects the registration entry point often includes headers from several
directories. solstub reads include paths from <code>compile_commands.json</code> and follows
quoted <code>#include</code> directives, so definitions and registrations can live in different files.</p>
<h2>Commands</h2>
<pre>{commands}</pre>
<h2>Details</h2>
{notes}
"#, commands = esc(docs::COMPILE_COMMANDS), notes = table(docs::COMPILE_NOTES));
    std::fs::write(out.join("compile-commands.html"), page("compile_commands.json", &compile))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn site_generator_writes_pages() {
        let dir = std::env::temp_dir().join(format!("solstub-site-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        build(&dir).unwrap();
        let index = std::fs::read_to_string(dir.join("index.html")).unwrap();
        assert!(index.contains("from-cpp"));
        assert!(!index.contains("Rust API"));
        assert!(dir.join("features.html").exists());
        assert!(dir.join("limitations.html").exists());
        assert!(dir.join("guide.html").exists());
        let tutorial = std::fs::read_to_string(dir.join("tutorial.html")).unwrap();
        assert!(tutorial.contains("new_usertype"));
        assert!(tutorial.contains("---@class Counter"));
        let compile = std::fs::read_to_string(dir.join("compile-commands.html")).unwrap();
        assert!(compile.contains("compile_commands.json"));
        assert!(!dir.join("rustdoc").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
