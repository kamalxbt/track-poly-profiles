//! Run with cargo run --locked --bin build-site after installing the
//! wasm32-unknown-unknown target and Node.js with npx.
use base64::{engine::general_purpose::STANDARD, Engine};
use std::{env, error::Error, fs, process::Command};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

fn embed(html: &mut String, start: &str, end: &str, value: &str) -> Result<()> {
    let first = html.find(start).ok_or_else(|| format!("Missing {start}"))? + start.len();
    let len = html[first..]
        .find(end)
        .ok_or_else(|| format!("Missing {end}"))?;
    html.replace_range(first..first + len, value);
    Ok(())
}

fn main() -> Result<()> {
    env::set_current_dir(env!("CARGO_MANIFEST_DIR"))?;
    let status = Command::new(env!("CARGO"))
        .args([
            "build",
            "--locked",
            "--release",
            "--lib",
            "--target",
            "wasm32-unknown-unknown",
            "--target-dir",
            "target",
        ])
        .status()?;
    if !status.success() {
        return Err("WASM compilation failed".into());
    }
    let wasm = fs::read("target/wasm32-unknown-unknown/release/tracker.wasm")?;
    let mut html = fs::read_to_string("index.html")?;
    const CSS: &str = "<style id=\"tw\">";
    const JS: &str = "const binary=\"";

    // Exclude generated assets from Tailwind's class scan.
    embed(&mut html, CSS, "</style>", "")?;
    embed(&mut html, JS, "\"", "")?;
    let content = "target/site-content.txt";
    fs::write(content, &html)?;
    let npx = if cfg!(windows) { "npx.cmd" } else { "npx" };
    let output = Command::new(npx)
        .args([
            "--yes",
            "tailwindcss@3.4.17",
            "--content",
            content,
            "--minify",
        ])
        .output()?;
    let css = String::from_utf8(output.stdout)?;
    if !output.status.success() || !css.contains(".flex{") {
        return Err(format!(
            "Tailwind failed: {}",
            String::from_utf8_lossy(&output.stderr)
        )
        .into());
    }
    embed(&mut html, CSS, "</style>", &css)?;
    embed(&mut html, JS, "\"", &STANDARD.encode(wasm))?;
    fs::write("index.html.tmp", html)?;
    fs::rename("index.html.tmp", "index.html")?;
    Ok(())
}
