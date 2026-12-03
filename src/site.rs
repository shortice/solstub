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
.wrap {{ max-width:1040px; margin:0 auto; padding:2rem 1.25rem 4rem }}
header {{ border-bottom:1px solid var(--line); padding-bottom:1rem; margin-bottom:2rem }}
h1 {{ font-size:2.2rem; margin:0 0 .25rem }} h2 {{ margin-top:2.4rem; border-bottom:1px solid var(--line); padding-bottom:.3rem }}
h3 {{ margin-top:1.8rem }} a {{ color:var(--accent) }} nav a {{ margin-right:1rem }}
code,pre {{ font-family:ui-monospace,SFMono-Regular,Consolas,monospace }}
pre {{ background:color-mix(in srgb,var(--fg) 6%,var(--bg)); padding:1rem; overflow:auto; border-radius:8px }}
table {{ border-collapse:collapse; width:100% }} th,td {{ border:1px solid var(--line); padding:.5rem .75rem; text-align:left; vertical-align:top }}
th {{ background:color-mix(in srgb,var(--fg) 5%,var(--bg)) }} .card {{ border:1px solid var(--line); border-radius:8px; padding:.75rem 1rem; margin:1rem 0 }}
.muted {{ color:var(--muted) }}
</style></head><body><div class="wrap">
<header><h1><a href="index.html">solstub</a></h1><div class="muted">{tagline}</div>
<nav>
<a href="tutorial.html">Tutorial</a><a href="features.html">Features</a><a href="recipes.html">Recipes</a>
<a href="cli.html">CLI</a><a href="config.html">Config</a><a href="compile-commands.html">Includes</a><a href="guide.html">Guide</a>
</nav></header>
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

fn write_page(out: &Path, file: &str, title: &str, body: &str) -> Result<()> {
    std::fs::write(out.join(file), page(title, body))
        .with_context(|| format!("writing {}", out.join(file).display()))
}

/// Generate the whole static site into `out`.
pub fn build(out: &Path) -> Result<()> {
    std::fs::create_dir_all(out).with_context(|| format!("creating {}", out.display()))?;

    let index = format!(r#"
<h2>What it does</h2>
<p>solstub turns sol2 registrations in C++ source into <a href="https://luals.github.io/wiki/annotations/">LuaLS</a>
<code>.lua</code> stubs. It parses ordinary source with a tree-sitter backed Rust parser —
no runtime instrumentation and no manual stub editing.</p>
<pre>{quickstart}</pre>
<h2>Start here</h2>
<ul>
<li><a href="tutorial.html">C++ → Lua walkthrough</a> with exact before/after code.</li>
<li><a href="features.html">All supported capabilities</a> with examples.</li>
<li><a href="recipes.html">Recipes by use case</a>: functions, usertypes, properties, constructors, enums, constants.</li>
<li><a href="config.html">solstub.yaml</a> — describe the project once, then run <code>solstub from-cpp .</code></li>
<li><a href="cli.html">CLI reference</a> with every flag and output mode.</li>
<li><a href="compile-commands.html">compile_commands.json and include resolution</a>.</li>
</ul>
"#, quickstart = esc(docs::QUICKSTART));
    write_page(out, "index.html", "Documentation", &index)?;

    let features = format!("<h2>All capabilities</h2>{}", table(docs::FEATURES));
    write_page(out, "features.html", "Capabilities", &features)?;

    let mut recipes = String::from("<h2>Recipes by use case</h2><p>Each recipe shows the C++ registration and the corresponding LuaLS stub fragment.</p>");
    for (title, cpp, lua) in docs::RECIPES {
        let _ = writeln!(recipes, "<div class=\"card\"><h3>{}</h3><h4>C++</h4><pre>{}</pre><h4>Lua stub</h4><pre>{}</pre></div>", esc(title), esc(cpp), esc(lua));
    }
    write_page(out, "recipes.html", "Recipes", &recipes)?;

    let cli = format!("<h2>CLI reference</h2>{}\n<h2>Building the docs</h2><pre>{}</pre>", table(docs::CLI_OPTIONS), esc(docs::BUILD));
    write_page(out, "cli.html", "CLI", &cli)?;

    let guide = format!(r#"
<h2>The idea</h2>
<p>You keep writing normal sol2 registrations in C++. solstub reads those files,
figures out what Lua sees, and writes a LuaLS <code>.lua</code> stub. The stub gives
completion and diagnostics in Lua editors without running the game or modifying C++.</p>
<h2>Start with one file</h2>
<p>Here is a complete, small host. Pay attention to the comments on the right: every
C++ registration has a direct Lua counterpart.</p>
<h3>C++ input</h3><pre>{}</pre>
<h3>Generated Lua stub</h3><pre>{}</pre>
<h3>Line by line</h3>{}
<h2>One feature at a time</h2>
<p>Each chapter below explains what the C++ code means and what solstub writes for Lua.</p>
"#, esc(docs::START_CPP), esc(docs::START_LUA), table(docs::START_NOTES));
    let mut guide = guide;
    for (title, what, cpp, lua) in docs::GUIDE_SECTIONS {
        let _ = writeln!(guide, "<div class=\"card\"><h3>{}</h3><p>{}</p><h4>C++</h4><pre>{}</pre><h4>Lua stub</h4><pre>{}</pre></div>", esc(title), esc(what), esc(cpp), esc(lua));
    }
    let _ = write!(guide, r#"
<h2>Types you get for free</h2>
{}
<h2>When inference is not enough</h2>
<p>Add <code>/// @param name TYPE</code>, <code>/// @return TYPE</code>,
<code>/// @type TYPE</code> or <code>/// @readonly</code> above a registration. See chapter 9.</p>
<h2>Limits to keep in mind</h2>
{}
<p>Next: <a href="tutorial.html">repeat the walkthrough</a>,
<a href="recipes.html">copy a recipe</a>, or
<a href="compile-commands.html">set up include resolution</a>.</p>
"#, table(docs::TYPE_MAP), table(docs::LIMITATIONS));
    write_page(out, "guide.html", "Guide", &guide)?;

    let tutorial = format!(r#"
<h2>C++ input</h2><pre>{}</pre>
<h2>Generated Lua stub</h2><pre>{}</pre>
<h2>What changed</h2>{}
<p><a href="recipes.html">See more examples →</a></p>
"#, esc(docs::TUTORIAL_CPP), esc(docs::TUTORIAL_LUA), table(docs::TUTORIAL_NOTES));
    write_page(out, "tutorial.html", "C++ to Lua tutorial", &tutorial)?;

    let config = format!(r#"
<h2>Why a config file</h2>
<pre>{intro}</pre>
<h2>solstub.yaml</h2>
<pre>{example}</pre>
<h2>Keys</h2>
{keys}
<h2>Patterns</h2>
<p><code>include</code> and <code>exclude</code> accept globs and regular
expressions. A pattern is matched against the path relative to the project
root, always with <code>/</code> separators.</p>
{patterns}
<h2>Details that matter</h2>
{notes}
<h2>Where the stub came from</h2>
<pre>{provenance}</pre>
"#,
        intro = esc(docs::CONFIG_INTRO),
        example = esc(docs::CONFIG_EXAMPLE),
        keys = table(docs::CONFIG_KEYS),
        patterns = table(docs::CONFIG_PATTERNS),
        notes = table(docs::CONFIG_NOTES),
        provenance = esc(docs::PROVENANCE));
    write_page(out, "config.html", "Configuration", &config)?;

    let compile = format!(r#"
<h2>Include resolution and compile_commands.json</h2>
<pre>{}</pre>
{}
<h2>Output modes for verification</h2>
<ul><li><code>--verbose</code> — show discovered files and include roots.</li>
<li><code>--dry-run</code> — print counts instead of writing a file.</li>
<li><code>--stdout</code> — inspect the generated stub before saving it.</li></ul>
"#, esc(docs::COMPILE_COMMANDS), table(docs::COMPILE_NOTES));
    write_page(out, "compile-commands.html", "compile_commands.json", &compile)?;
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
        for name in ["features.html", "recipes.html", "cli.html", "config.html", "guide.html", "tutorial.html", "compile-commands.html"] {
            assert!(dir.join(name).exists(), "missing {}", name);
        }
        let recipe = std::fs::read_to_string(dir.join("recipes.html")).unwrap();
        assert!(recipe.contains("sol::readonly"));
        assert!(recipe.contains("new_usertype"));
        let config = std::fs::read_to_string(dir.join("config.html")).unwrap();
        assert!(config.contains("solstub.yaml"));
        assert!(config.contains("re:"));
        assert!(config.contains("relative to the project root"));
        let guide = std::fs::read_to_string(dir.join("guide.html")).unwrap();
        assert!(guide.contains("One feature at a time"));
        assert!(guide.contains("11. Macros and assignment style"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
