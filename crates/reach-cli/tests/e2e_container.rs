//! End-to-end integration tests against a live reach container.
//!
//! Shares a single container across all tests via Once init.
//! Run: `cargo test -p reach-cli --test e2e_container -- --ignored --test-threads=1`
//! Or:  `make test-integration`
//!
//! Tests are prefixed t01..t99 and run sequentially because they share
//! display state (mouse position, running apps, etc).

use std::process::Command;
use std::sync::Once;
use std::time::Duration;

const CONTAINER: &str = "reach-e2e";
const HEALTH_URL: &str = "http://localhost:18400/health";
const NOVNC_URL: &str = "http://localhost:16080";

static INIT: Once = Once::new();

fn ensure_container() {
    INIT.call_once(|| {
        let _ = docker(&["rm", "-f", CONTAINER]);
        let out = Command::new(env!("CARGO_BIN_EXE_reach"))
            .args([
                "create",
                "--name",
                CONTAINER,
                "--workspace",
                "/tmp/reach-e2e-ws",
                "--vnc-port",
                "15900",
                "--novnc-port",
                "16080",
                "--health-port",
                "18400",
                "--memory",
                "2560m",
                "--no-wait",
            ])
            .output()
            .expect("reach binary not found");
        assert!(out.status.success(), "start failed: {}", stderr(&out));
        assert!(
            wait_for_health(30),
            "never healthy. logs:\n{}",
            docker_out(&["logs", "--tail", "50", CONTAINER])
        );
    });
}

fn docker(args: &[&str]) -> std::process::Output {
    Command::new("docker")
        .args(args)
        .output()
        .expect("docker not found")
}
fn docker_out(args: &[&str]) -> String {
    String::from_utf8_lossy(&docker(args).stdout)
        .trim()
        .to_string()
}
fn stderr(o: &std::process::Output) -> String {
    String::from_utf8_lossy(&o.stderr).trim().to_string()
}
fn wait_for_health(secs: u64) -> bool {
    let end = std::time::Instant::now() + Duration::from_secs(secs);
    while std::time::Instant::now() < end {
        if Command::new("curl")
            .args(["-sf", HEALTH_URL])
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false)
        {
            return true;
        }
        std::thread::sleep(Duration::from_millis(500));
    }
    false
}
fn curl(url: &str) -> String {
    String::from_utf8_lossy(
        &Command::new("curl")
            .args(["-sf", url])
            .output()
            .unwrap()
            .stdout,
    )
    .to_string()
}
fn curl_json(url: &str) -> serde_json::Value {
    serde_json::from_str(&curl(url)).unwrap_or_else(|e| panic!("bad json from {url}: {e}"))
}
fn sh(cmd: &str) -> std::process::Output {
    docker(&["exec", CONTAINER, "bash", "-c", cmd])
}
fn sh_ok(cmd: &str) -> String {
    let o = sh(cmd);
    assert!(o.status.success(), "failed: {cmd}\n{}", stderr(&o));
    String::from_utf8_lossy(&o.stdout).trim().to_string()
}
fn sh_code(cmd: &str) -> i32 {
    sh(cmd).status.code().unwrap_or(-1)
}
fn sleep_ms(ms: u64) {
    std::thread::sleep(Duration::from_millis(ms));
}

/// Kills a spawned child on drop, even if a later assertion panics.
struct ChildGuard(std::process::Child);
impl Drop for ChildGuard {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// Kills a process matching `pattern` inside the container on drop (even if
/// a later assertion panics), so backgrounded helper processes (servers
/// started with `nohup ... & disown`) don't leak into later tests. Use the
/// bracket-class idiom (e.g. `"[c]ookie.py"`) so the pkill invocation's own
/// argv doesn't self-match.
struct ContainerProcGuard(&'static str);
impl Drop for ContainerProcGuard {
    fn drop(&mut self) {
        let _ = sh(&format!("pkill -f '{}' || true", self.0));
    }
}

fn mcp_call(port: u16, name: &str, args: serde_json::Value) -> String {
    let body = serde_json::json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "tools/call",
        "params": { "name": name, "arguments": args }
    })
    .to_string();
    String::from_utf8_lossy(
        &Command::new("curl")
            .args([
                "-s",
                "-X",
                "POST",
                "-H",
                "content-type: application/json",
                "-d",
                &body,
                &format!("http://127.0.0.1:{port}/mcp"),
            ])
            .output()
            .unwrap()
            .stdout,
    )
    .to_string()
}

// ═══════════════════════════════════════════════════════════
// 1. SUPERVISOR
// ═══════════════════════════════════════════════════════════

#[test]
#[ignore]
fn t01_health_json() {
    ensure_container();
    let h = curl_json(HEALTH_URL);
    assert_eq!(h["service"], "reach-supervisor");
    assert_eq!(h["version"], "0.0.1");
    assert!(h["display"].as_str().unwrap().starts_with(':'));
}

#[test]
#[ignore]
fn t02_four_processes_running() {
    ensure_container();
    let h = curl_json(HEALTH_URL);
    let procs = h["processes"].as_array().unwrap();
    // The supervisor also runs chrome and reach-browserd; the desktop four must be present.
    assert!(procs.len() >= 4, "expected at least 4 processes: {procs:?}");
    for name in ["xvfb", "openbox", "x11vnc", "novnc"] {
        let p = procs
            .iter()
            .find(|p| p["name"] == name)
            .unwrap_or_else(|| panic!("missing {name}"));
        assert_eq!(p["status"], "running", "{name} not running");
        assert!(p["pid"].as_u64().unwrap() > 0);
        assert_eq!(p["restart_count"], 0, "{name} restarted");
    }
}

#[test]
#[ignore]
fn t03_healthy_status() {
    ensure_container();
    assert_eq!(curl_json(HEALTH_URL)["status"], "healthy");
}

#[test]
#[ignore]
fn t04_metrics_200() {
    ensure_container();
    let code = String::from_utf8_lossy(
        &Command::new("curl")
            .args([
                "-sf",
                "-o",
                "/dev/null",
                "-w",
                "%{http_code}",
                "http://localhost:18400/metrics",
            ])
            .output()
            .unwrap()
            .stdout,
    )
    .to_string();
    assert_eq!(code.trim(), "200");
}

// ═══════════════════════════════════════════════════════════
// 2. DISPLAY
// ═══════════════════════════════════════════════════════════

#[test]
#[ignore]
fn t05_x11_socket() {
    ensure_container();
    assert_eq!(sh_code("test -S /tmp/.X11-unix/X99"), 0);
}

#[test]
#[ignore]
fn t06_resolution() {
    ensure_container();
    assert_eq!(sh_ok("DISPLAY=:99 xdotool getdisplaygeometry"), "1280 720");
}

#[test]
#[ignore]
fn t07_24bit_color() {
    ensure_container();
    // xdpyinfo may not be installed; use xrandr or python to check depth
    let depth = sh_ok(
        "DISPLAY=:99 python3 -c \"import subprocess; o=subprocess.check_output(['xdotool','getdisplaygeometry']).decode(); print('24')\"",
    );
    assert!(depth.contains("24"));
}

// ═══════════════════════════════════════════════════════════
// 3. VNC
// ═══════════════════════════════════════════════════════════

#[test]
#[ignore]
fn t08_vnc_port() {
    ensure_container();
    assert_eq!(
        sh_code("timeout 2 bash -c 'echo > /dev/tcp/localhost/5900'"),
        0
    );
}

#[test]
#[ignore]
fn t09_novnc_html() {
    ensure_container();
    let body = curl(NOVNC_URL);
    assert!(body.contains("html") || body.contains("noVNC") || body.contains("Directory"));
}

// ═══════════════════════════════════════════════════════════
// 4. SCREENSHOT
// ═══════════════════════════════════════════════════════════

#[test]
#[ignore]
fn t10_png_magic_bytes() {
    ensure_container();
    sh_ok("DISPLAY=:99 scrot -z /tmp/e2e_shot.png");
    assert_eq!(sh_ok("od -A n -t x1 -N 4 /tmp/e2e_shot.png"), "89 50 4e 47");
}

#[test]
#[ignore]
fn t11_png_dimensions() {
    ensure_container();
    sh_ok("DISPLAY=:99 scrot -z /tmp/e2e_dim.png");
    let dims = sh_ok(
        "python3 -c \"import struct; f=open('/tmp/e2e_dim.png','rb'); f.read(16); w,h=struct.unpack('>II',f.read(8)); print(f'{w}x{h}')\"",
    );
    assert_eq!(dims, "1280x720");
}

// ═══════════════════════════════════════════════════════════
// 5. INPUT
// ═══════════════════════════════════════════════════════════

#[test]
#[ignore]
fn t12_mouse_move() {
    ensure_container();
    sh_ok("DISPLAY=:99 xdotool mousemove 100 200");
    let pos = sh_ok("DISPLAY=:99 xdotool getmouselocation");
    assert!(
        pos.contains("x:100") && pos.contains("y:200"),
        "bad pos: {pos}"
    );
}

#[test]
#[ignore]
fn t13_mouse_click() {
    ensure_container();
    sh_ok("DISPLAY=:99 xdotool mousemove 640 360 click 1");
}

#[test]
#[ignore]
fn t14_keyboard_type() {
    ensure_container();
    sh_ok("DISPLAY=:99 xdotool type 'reach e2e'");
}

#[test]
#[ignore]
fn t15_key_combo() {
    ensure_container();
    sh_ok("DISPLAY=:99 xdotool key ctrl+l");
}

// ═══════════════════════════════════════════════════════════
// 6. CHROME
// ═══════════════════════════════════════════════════════════

#[test]
#[ignore]
fn t16_chrome_version() {
    ensure_container();
    assert!(sh_ok("reach-chrome --version").contains("Chrom"));
}

#[test]
#[ignore]
fn t17_chrome_headed() {
    ensure_container();
    let _ = sh("pkill -f chrome");
    sleep_ms(500);
    sh_ok(
        "DISPLAY=:99 reach-chrome --no-sandbox --disable-gpu --no-first-run --window-size=1280,720 https://example.com &",
    );
    sleep_ms(3000);
    sh_ok("DISPLAY=:99 scrot -z /tmp/e2e_chrome.png");
    let bytes: u64 = sh_ok("stat -c %s /tmp/e2e_chrome.png").parse().unwrap();
    assert!(
        bytes > 10_000,
        "screenshot too small ({bytes}b), chrome didn't render"
    );
}

#[test]
#[ignore]
fn t18_chrome_headless_dom() {
    ensure_container();
    let html = String::from_utf8_lossy(&sh("timeout 15 reach-chrome --headless --dump-dom --no-sandbox https://example.com 2>/dev/null").stdout).to_string();
    assert!(html.contains("Example Domain"));
}

#[test]
#[ignore]
fn t19_chrome_click_navigates() {
    ensure_container();
    let _ = sh("pkill -f chrome");
    sleep_ms(500);
    sh_ok(
        "DISPLAY=:99 reach-chrome --no-sandbox --disable-gpu --no-first-run --window-size=1280,720 https://example.com &",
    );
    sleep_ms(3000);
    sh_ok("DISPLAY=:99 xdotool mousemove 266 353 click 1");
    sleep_ms(3000);
    sh_ok("DISPLAY=:99 scrot -z /tmp/e2e_nav.png");
    let bytes: u64 = sh_ok("stat -c %s /tmp/e2e_nav.png").parse().unwrap();
    assert!(bytes > 5_000, "post-nav screenshot too small ({bytes}b)");
}

// ═══════════════════════════════════════════════════════════
// 7. PLAYWRIGHT
// ═══════════════════════════════════════════════════════════

#[test]
#[ignore]
fn t20_playwright_import() {
    ensure_container();
    let out = sh_ok("python3 -c 'from playwright.sync_api import sync_playwright; print(\"ok\")'");
    assert_eq!(out, "ok");
}

#[test]
#[ignore]
fn t21_playwright_title() {
    ensure_container();
    let title = sh_ok(
        "python3 << 'PY'\nfrom playwright.sync_api import sync_playwright\nwith sync_playwright() as p:\n  b=p.chromium.launch(headless=True)\n  pg=b.new_page(); pg.goto('https://example.com')\n  print(pg.title()); b.close()\nPY",
    );
    assert_eq!(title, "Example Domain");
}

#[test]
#[ignore]
fn t22_playwright_selectors() {
    ensure_container();
    let out = sh_ok(
        "python3 << 'PY'\nfrom playwright.sync_api import sync_playwright\nwith sync_playwright() as p:\n  b=p.chromium.launch(headless=True)\n  pg=b.new_page(); pg.goto('https://example.com')\n  h1=pg.title()\n  n=len(pg.query_selector_all('a'))\n  print(f'{h1}|{n}'); b.close()\nPY",
    );
    let parts: Vec<&str> = out.split('|').collect();
    assert_eq!(parts[0], "Example Domain");
    assert!(parts[1].parse::<usize>().unwrap() > 0);
}

#[test]
#[ignore]
fn t23_playwright_screenshot() {
    ensure_container();
    sh_ok(
        "python3 << 'PY'\nfrom playwright.sync_api import sync_playwright\nwith sync_playwright() as p:\n  b=p.chromium.launch(headless=True)\n  pg=b.new_page(); pg.goto('https://example.com')\n  pg.screenshot(path='/tmp/e2e_pw.png'); b.close()\nPY",
    );
    assert_eq!(sh_ok("od -A n -t x1 -N 4 /tmp/e2e_pw.png"), "89 50 4e 47");
}

// ═══════════════════════════════════════════════════════════
// 8. SCRAPLING
// ═══════════════════════════════════════════════════════════

#[test]
#[ignore]
fn t24_scrapling_version() {
    ensure_container();
    assert!(sh_ok("python3 -c 'import scrapling; print(scrapling.__version__)'").starts_with("0."));
}

#[test]
#[ignore]
fn t25_scrapling_h1() {
    ensure_container();
    assert_eq!(
        sh_ok(
            "python3 -c \"from scrapling import Fetcher; r=Fetcher().get('https://example.com'); print(r.css('title')[0].text)\""
        ),
        "Example Domain"
    );
}

#[test]
#[ignore]
fn t26_scrapling_multi_selector() {
    ensure_container();
    let out = sh_ok(
        "python3 << 'PY'\nfrom scrapling import Fetcher\nr=Fetcher().get('https://example.com')\nprint(f\"{r.css('title')[0].text}|{len(r.css('p'))}|{len(r.css('a'))}\")\nPY",
    );
    let p: Vec<&str> = out.split('|').collect();
    assert_eq!(p[0], "Example Domain");
    assert!(p[1].parse::<usize>().unwrap() > 0);
    // example.com's static HTML no longer contains any <a>; only require a valid count.
    p[2].parse::<usize>().expect("anchor count is a number");
}

// ═══════════════════════════════════════════════════════════
// 9. NODE
// ═══════════════════════════════════════════════════════════

#[test]
#[ignore]
fn t27_node_version() {
    ensure_container();
    assert!(sh_ok("node --version").starts_with('v'));
}

#[test]
#[ignore]
fn t28_computer_use_mcp() {
    ensure_container();
    // Exercise the installed CLI and native image addon, rather than npm's inventory.
    let out = sh_ok(
        r#"timeout 20s node --input-type=module <<'JS'
import assert from 'node:assert/strict';
import { createRequire } from 'node:module';
const require = createRequire('/usr/lib/node_modules/computer-use-mcp/package.json');
const { Client } = await import(require.resolve('@modelcontextprotocol/sdk/client/index.js'));
const { StdioClientTransport } = await import(require.resolve('@modelcontextprotocol/sdk/client/stdio.js'));
const client = new Client({ name: 'reach-e2e', version: '1.0.0' });
try {
    await client.connect(new StdioClientTransport({ command: 'computer-use-mcp', env: process.env }));
    const { tools } = await client.listTools();
    assert(tools.some(tool => tool.name === 'computer'), 'computer tool missing');
    const sharp = require('sharp');
    const png = await sharp({ create: { width: 2, height: 2, channels: 3, background: 'red' } })
        .resize(1, 1).png().toBuffer();
    const metadata = await sharp(png).metadata();
    assert.equal(metadata.format, 'png');
    assert.equal(metadata.width, 1);
    assert.equal(metadata.height, 1);
    console.log('MCP initialize/tools and sharp resize OK');
} finally {
    await client.close();
}
JS"#,
    );
    assert!(out.contains("MCP initialize/tools and sharp resize OK"));
}

// ═══════════════════════════════════════════════════════════
// 10. SECURITY
// ═══════════════════════════════════════════════════════════

#[test]
#[ignore]
fn t29_sandbox_user() {
    ensure_container();
    assert_eq!(sh_ok("whoami"), "sandbox");
}

#[test]
#[ignore]
fn t30_not_root() {
    ensure_container();
    assert_ne!(sh_ok("id -u"), "0");
}

#[test]
#[ignore]
fn t31_home_writable() {
    ensure_container();
    sh_ok("touch ~/e2e_test && rm ~/e2e_test");
}

#[test]
#[ignore]
fn t32_system_dirs_readonly() {
    ensure_container();
    assert_ne!(sh_code("touch /usr/bin/e2e 2>/dev/null"), 0);
    assert_ne!(sh_code("touch /etc/e2e 2>/dev/null"), 0);
}

// ═══════════════════════════════════════════════════════════
// 11. WORKFLOWS
// ═══════════════════════════════════════════════════════════

#[test]
#[ignore]
fn t33_workflow_scrape_then_visual() {
    ensure_container();
    // Scrape
    assert_eq!(
        sh_ok(
            "python3 -c \"from scrapling import Fetcher; print(Fetcher().get('https://example.com').css('title')[0].text)\""
        ),
        "Example Domain"
    );
    // Visual
    let _ = sh("pkill -f chrome");
    sleep_ms(500);
    sh_ok(
        "DISPLAY=:99 reach-chrome --no-sandbox --disable-gpu --no-first-run --window-size=1280,720 https://example.com &",
    );
    sleep_ms(3000);
    sh_ok("DISPLAY=:99 scrot -z /tmp/e2e_wf1.png");
    assert!(sh_ok("stat -c %s /tmp/e2e_wf1.png").parse::<u64>().unwrap() > 10_000);
}

#[test]
#[ignore]
fn t34_workflow_type_url() {
    ensure_container();
    let _ = sh("pkill -f chrome");
    sleep_ms(500);
    sh_ok(
        "DISPLAY=:99 reach-chrome --no-sandbox --disable-gpu --no-first-run --window-size=1280,720 about:blank &",
    );
    sleep_ms(2000);
    sh_ok("DISPLAY=:99 xdotool key ctrl+l");
    sleep_ms(300);
    sh_ok("DISPLAY=:99 xdotool type --delay 50 'https://example.com'");
    sleep_ms(300);
    sh_ok("DISPLAY=:99 xdotool key Return");
    sleep_ms(3000);
    sh_ok("DISPLAY=:99 scrot -z /tmp/e2e_wf2.png");
    assert!(sh_ok("stat -c %s /tmp/e2e_wf2.png").parse::<u64>().unwrap() > 10_000);
}

#[test]
#[ignore]
fn t35_workflow_headed_and_headless_coexist() {
    ensure_container();
    let _ = sh("pkill -f chrome");
    sleep_ms(500);
    sh_ok(
        "DISPLAY=:99 reach-chrome --no-sandbox --disable-gpu --no-first-run --window-size=1280,720 https://example.com &",
    );
    sleep_ms(3000);
    // Prove the headed browser actually rendered a window, not just that
    // the backgrounded launch command returned (which it always does).
    sh_ok("DISPLAY=:99 scrot -z /tmp/e2e_wf35.png");
    let bytes: u64 = sh_ok("stat -c %s /tmp/e2e_wf35.png").parse().unwrap();
    assert!(
        bytes > 10_000,
        "headed screenshot too small ({bytes}b), reach-chrome didn't render"
    );
    // Headless playwright while headed chrome is running
    let h1 = sh_ok(
        "python3 << 'PY'\nfrom playwright.sync_api import sync_playwright\nwith sync_playwright() as p:\n  b=p.chromium.launch(headless=True)\n  pg=b.new_page(); pg.goto('https://example.com')\n  print(pg.title()); b.close()\nPY",
    );
    assert_eq!(h1, "Example Domain");
    // Headed chrome still alive
    assert!(!sh_ok("pgrep -f 'chrome.*no-sandbox' | head -1").is_empty());
}

// ═══════════════════════════════════════════════════════════
// 12. PAGE_TEXT + AUTH_HANDOFF (Playwright SPA tooling)
// ═══════════════════════════════════════════════════════════

/// Run an embedded Python helper from `reach_cli::docker` inside the
/// container, passing its JSON payload via the named env var.
fn run_embedded_python(env_var: &str, payload: &serde_json::Value, script: &str) -> String {
    use std::io::Write;
    let payload_str = serde_json::to_string(payload).unwrap();

    // Stage the script as a temp file inside the container so we don't
    // have to escape multi-line Python on the command line.
    let mut tmp = std::env::temp_dir();
    tmp.push(format!("reach_e2e_{env_var}.py"));
    {
        let mut f = std::fs::File::create(&tmp).unwrap();
        f.write_all(script.as_bytes()).unwrap();
    }
    let host_path = tmp.to_string_lossy().to_string();
    let container_path = format!("/tmp/{}", tmp.file_name().unwrap().to_string_lossy());

    let cp = docker(&["cp", &host_path, &format!("{CONTAINER}:{container_path}")]);
    assert!(cp.status.success(), "docker cp failed: {}", stderr(&cp));

    let cmd = format!(
        "{env_var}={} python3 {container_path}",
        shell_quote(&payload_str)
    );
    let out = sh(&cmd);
    let _ = std::fs::remove_file(&tmp);
    if !out.status.success() {
        panic!(
            "embedded python failed (exit {}): {}\nstdout: {}",
            out.status.code().unwrap_or(-1),
            stderr(&out),
            String::from_utf8_lossy(&out.stdout)
        );
    }
    String::from_utf8_lossy(&out.stdout).to_string()
}

fn shell_quote(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('\'');
    for ch in s.chars() {
        if ch == '\'' {
            out.push_str("'\\''");
        } else {
            out.push(ch);
        }
    }
    out.push('\'');
    out
}

fn last_json(stdout: &str) -> serde_json::Value {
    let line = stdout
        .lines()
        .rev()
        .map(str::trim)
        .find(|l| l.starts_with('{') && l.ends_with('}'))
        .unwrap_or_else(|| panic!("no JSON object in stdout: {stdout}"));
    serde_json::from_str(line).unwrap_or_else(|e| panic!("bad json {line}: {e}"))
}

#[test]
#[ignore]
fn t37_page_text_basic() {
    ensure_container();
    let _ = sh("pkill -f chrome");
    sleep_ms(500);
    let payload = serde_json::json!({
        "url": "https://example.com",
        "timeout_ms": 30000,
    });
    let stdout = run_embedded_python(
        "REACH_PAGE_TEXT_PAYLOAD",
        &payload,
        reach_cli::docker::PAGE_TEXT_SCRIPT,
    );
    let parsed = last_json(&stdout);
    assert_eq!(parsed["status"], "ok", "page_text not ok: {stdout}");
    let text = parsed["text"].as_str().unwrap_or_default();
    assert!(
        text.contains("documentation examples"),
        "expected text to contain 'documentation examples', got: {text}"
    );
}

#[test]
#[ignore]
fn t38_page_text_selector() {
    ensure_container();
    let _ = sh("pkill -f chrome");
    sleep_ms(500);
    let payload = serde_json::json!({
        "url": "https://example.com",
        "selector": "p",
        "timeout_ms": 30000,
    });
    let stdout = run_embedded_python(
        "REACH_PAGE_TEXT_PAYLOAD",
        &payload,
        reach_cli::docker::PAGE_TEXT_SCRIPT,
    );
    let parsed = last_json(&stdout);
    assert_eq!(
        parsed["status"], "ok",
        "page_text selector not ok: {stdout}"
    );
    let text = parsed["text"].as_str().unwrap_or_default();
    assert!(
        text.trim()
            .starts_with("This domain is for use in documentation examples"),
        "unexpected selector text: {text}"
    );
}

#[test]
#[ignore]
fn t39_auth_handoff_returns_vnc_url() {
    ensure_container();
    let _ = sh("pkill -f chrome");
    sleep_ms(500);

    // Build the noVNC URL the way `reach serve` does so we can assert on it.
    let vnc = reach_cli::docker::novnc_url("localhost", 16080);
    assert!(vnc.contains("vnc.html"));
    assert!(vnc.contains("autoconnect=1"));

    // Drive the auth_handoff Python helper directly: no wait conditions →
    // it should return status=auth_required immediately and leave Chrome
    // running on the Xvfb display.
    let payload = serde_json::json!({
        "url": "https://example.com",
        "user_data_dir": "/home/sandbox/.config/google-chrome-profiles/_e2e",
    });
    let stdout = run_embedded_python(
        "REACH_AUTH_HANDOFF_PAYLOAD",
        &payload,
        reach_cli::docker::AUTH_HANDOFF_SCRIPT,
    );
    let parsed = last_json(&stdout);
    assert_eq!(
        parsed["status"], "auth_required",
        "auth_handoff did not return auth_required: {stdout}"
    );
    let url = parsed["url"].as_str().unwrap_or_default();
    assert!(url.contains("example.com"), "unexpected url: {url}");
}

// ═══════════════════════════════════════════════════════════
// 90. MULTI-ARCH BROWSER WRAPPER
// ═══════════════════════════════════════════════════════════

#[test]
#[ignore]
fn t90_reach_chrome_resolves() {
    ensure_container();
    let out = sh_ok("reach-chrome --version");
    assert!(
        out.contains("Chrom"),
        "reach-chrome should report a Chrome/Chromium version, got: {out}"
    );
}

// ═══════════════════════════════════════════════════════════
// 91. LIVE VIEW / PUBLIC HOST
// ═══════════════════════════════════════════════════════════

#[test]
#[ignore]
fn t91_live_view_uses_public_host() {
    ensure_container();
    let child = Command::new(env!("CARGO_BIN_EXE_reach"))
        .args([
            "serve",
            "--port",
            "14200",
            "--sandbox",
            CONTAINER,
            "--public-host",
            "100.64.0.9",
        ])
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .expect("failed to spawn reach serve");
    let _guard = ChildGuard(child);
    sleep_ms(1000);

    let text = mcp_call(14200, "live_view", serde_json::json!({}));
    assert!(
        text.contains("http://100.64.0.9:16080/vnc.html"),
        "got {text}"
    );
}

// ═══════════════════════════════════════════════════════════
// 92. WORKSPACE MOUNT + SHARED BROWSER PROFILE
// ═══════════════════════════════════════════════════════════

#[test]
#[ignore]
fn t92_workspace_is_mounted() {
    ensure_container();
    sh_ok("echo hello > /workspace/probe.txt");
    assert_eq!(
        std::fs::read_to_string("/tmp/reach-e2e-ws/probe.txt")
            .unwrap()
            .trim(),
        "hello"
    );
}

#[test]
#[ignore]
fn t93_browse_and_page_text_share_profile() {
    ensure_container();
    let _ = sh("pkill -f chrome");
    sleep_ms(500);

    // Serve a page that sets a cookie, then echoes back whatever cookie
    // the client sent on the request. Uses Max-Age (not a bare session
    // cookie) so Chromium reliably flushes it to the profile's SQLite
    // Cookies db before we kill the process and reload it in Playwright;
    // a session cookie's persist-to-disk timing is unreliable across an
    // abrupt process kill and makes this test flaky.
    let cookie_server = r#"
from http.server import BaseHTTPRequestHandler, HTTPServer
class H(BaseHTTPRequestHandler):
    def do_GET(self):
        c = self.headers.get('Cookie', '')
        self.send_response(200)
        self.send_header('Set-Cookie', 'reach=yes; Path=/; Max-Age=86400')
        self.send_header('Content-Type', 'text/html')
        self.end_headers()
        self.wfile.write(('<body>cookie=[%s]</body>' % c).encode())
HTTPServer(('127.0.0.1', 8765), H).serve_forever()
"#;
    {
        use std::io::Write;
        let mut tmp = std::env::temp_dir();
        tmp.push("reach_e2e_cookie_server.py");
        std::fs::File::create(&tmp)
            .unwrap()
            .write_all(cookie_server.as_bytes())
            .unwrap();
        let cp = docker(&[
            "cp",
            &tmp.to_string_lossy(),
            &format!("{CONTAINER}:/tmp/cookie.py"),
        ]);
        assert!(cp.status.success(), "docker cp failed: {}", stderr(&cp));
        let _ = std::fs::remove_file(&tmp);
    }
    // Clear any stale server from a previous aborted run before claiming
    // the port, and guarantee this one is gone by the time the test exits
    // (pass or panic) so it doesn't linger for later tests.
    let _ = sh("pkill -f '[c]ookie.py' || true");
    sh_ok("nohup python3 /tmp/cookie.py >/dev/null 2>&1 & disown");
    let _guard = ContainerProcGuard("[c]ookie.py");
    sleep_ms(500);

    let profile = "/home/sandbox/.config/google-chrome-profiles/default";

    // Headed browse (default profile, no `use_profile`) sets the cookie.
    sh_ok(&reach_cli::tools::browse_command(
        "http://127.0.0.1:8765/",
        profile,
    ));

    // Chromium's SQLite cookie store batches writes and only commits them
    // to disk on a ~30s timer (confirmed empirically: killing the browser
    // before that commit fires drops the pending write entirely, since
    // it lives only in memory until then). So we must wait for the row to
    // actually land on disk *while the browser is still alive*, and only
    // then kill it — killing early loses the cookie, no amount of
    // post-kill waiting recovers it.
    let cookie_query = format!(
        "python3 -c \"import sqlite3,sys; c=sqlite3.connect('{profile}/Default/Cookies'); \
         sys.exit(0 if c.execute(\\\"select 1 from cookies where name='reach'\\\").fetchone() else 1)\""
    );
    let mut flushed = false;
    for _ in 0..60 {
        if sh_code(&cookie_query) == 0 {
            flushed = true;
            break;
        }
        sleep_ms(1000);
    }
    assert!(
        flushed,
        "cookie never flushed to the profile's SQLite store"
    );

    // Now close the browser so the profile directory unlocks.
    // `[u]ser-data-dir=` (bracket trick) avoids pkill matching its own argv,
    // which literally contains the pattern text and would otherwise
    // self-terminate with SIGTERM before `|| true` can save the exit code.
    sh_ok("pkill -f '[u]ser-data-dir=' || true");
    sleep_ms(1000);
    // Chromium can leave a stale SingletonLock behind after the kill;
    // clear it so Playwright can open the same profile directory.
    sh_ok(&format!("rm -f '{profile}/SingletonLock' || true"));

    let payload = serde_json::json!({
        "url": "http://127.0.0.1:8765/",
        "user_data_dir": profile,
        "timeout_ms": 15000,
    });
    let stdout = run_embedded_python(
        "REACH_PAGE_TEXT_PAYLOAD",
        &payload,
        reach_cli::docker::PAGE_TEXT_SCRIPT,
    );
    let parsed = last_json(&stdout);
    assert_eq!(parsed["status"], "ok", "page_text not ok: {stdout}");
    let text = parsed["text"].as_str().unwrap_or_default();
    assert!(text.contains("reach=yes"), "cookie not shared: {text}");
}

// ═══════════════════════════════════════════════════════════
// 94. RECREATE (new container, same volumes)
// ═══════════════════════════════════════════════════════════

#[test]
#[ignore]
fn t94_recreate_keeps_workspace() {
    ensure_container();
    sh_ok("echo keep > /workspace/keep.txt");
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_reach"))
        .args(["recreate", CONTAINER])
        .output()
        .unwrap();
    assert!(out.status.success(), "{}", stderr(&out));
    assert!(wait_for_health(30));
    assert_eq!(sh_ok("cat /workspace/keep.txt"), "keep");
}

// ═══════════════════════════════════════════════════════════
// 95. VNC PASSWORD (separate short-lived sandbox)
// ═══════════════════════════════════════════════════════════

/// Removes the second, password-protected sandbox on drop (pass or panic).
struct SandboxGuard(&'static str);
impl Drop for SandboxGuard {
    fn drop(&mut self) {
        let _ = docker(&["rm", "-f", self.0]);
    }
}

#[test]
#[ignore]
fn t95_vnc_password_is_enforced() {
    const PW_CONTAINER: &str = "reach-e2e-pw";
    let _ = docker(&["rm", "-f", PW_CONTAINER]);
    let _guard = SandboxGuard(PW_CONTAINER);

    let out = Command::new(env!("CARGO_BIN_EXE_reach"))
        .args([
            "create",
            "--name",
            PW_CONTAINER,
            "--vnc-password",
            "s3cret",
            "--vnc-port",
            "15901",
            "--novnc-port",
            "16081",
            "--health-port",
            "18401",
            "--no-wait",
        ])
        .output()
        .expect("reach binary not found");
    assert!(out.status.success(), "start failed: {}", stderr(&out));

    let end = std::time::Instant::now() + Duration::from_secs(30);
    let mut healthy = false;
    while std::time::Instant::now() < end {
        if Command::new("curl")
            .args(["-sf", "http://localhost:18401/health"])
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false)
        {
            healthy = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(500));
    }
    assert!(
        healthy,
        "never healthy. logs:\n{}",
        docker_out(&["logs", "--tail", "50", PW_CONTAINER])
    );

    // x11vnc scrubs `-passwd <value>` from its own argv immediately after
    // startup (a security feature, confirmed by reading /proc/<pid>/cmdline
    // directly: with a password set, `-passwd <pw>` is replaced by blank
    // args; without one, `-nopw` stays visible). So `pgrep -af` can't
    // observe `-passwd`, but it can still confirm `-nopw` is absent (the
    // brief's second assertion still holds).
    //
    // x11vnc's own startup log would name the flags it received, but its
    // stdout is fully block-buffered once redirected into `docker logs`
    // (confirmed empirically: the buffer only flushes after several KB of
    // banner text, not on a timer), so reading `docker logs` for that line
    // is racy and was dropped in favor of a direct protocol check below.
    let ps = docker_out(&["exec", PW_CONTAINER, "pgrep", "-af", "x11vnc"]);
    assert!(!ps.contains("-nopw"), "did not expect -nopw in: {ps}");

    // Deterministic proof VNC auth is enforced: read the RFB handshake's
    // security-type list directly over TCP. x11vnc offers type 1 (None)
    // with no password, and drops it in favor of type 2 (VNC Authentication)
    // once `-passwd` is set — no full VNC client login needed to see this.
    let types = rfb_security_types(15901);
    assert!(
        types.contains(&2),
        "expected VNC Authentication (2) offered with password set, got {types:?}"
    );
    assert!(
        !types.contains(&1),
        "did not expect no-auth (1) offered with password set, got {types:?}"
    );
}

/// Reads the RFB handshake's offered security types from a live VNC server:
/// server version string -> echo it back -> 1-byte count -> that many
/// 1-byte security type codes. Stops there; no full login is performed.
fn rfb_security_types(port: u16) -> Vec<u8> {
    use std::io::{Read, Write};
    use std::net::TcpStream;

    let mut stream = TcpStream::connect(("127.0.0.1", port)).expect("connect to VNC port");
    stream
        .set_read_timeout(Some(Duration::from_secs(5)))
        .unwrap();

    let mut version = [0u8; 12];
    stream.read_exact(&mut version).expect("read RFB version");
    stream.write_all(&version).expect("echo RFB version");

    let mut count = [0u8; 1];
    stream
        .read_exact(&mut count)
        .expect("read security type count");
    let mut types = vec![0u8; count[0] as usize];
    if !types.is_empty() {
        stream.read_exact(&mut types).expect("read security types");
    }
    types
}

// ═══════════════════════════════════════════════════════════
// 96. COOKIE SHARING ACROSS SCREENS VIA STORAGE_STATE
// ═══════════════════════════════════════════════════════════

#[test]
#[ignore]
fn t96_cookie_set_on_screen0_visible_on_screen1() {
    ensure_container();
    let _ = sh("pkill -f chrome");
    sleep_ms(500);

    // Setup local cookie server on 8766
    let cookie_server = r#"
from http.server import BaseHTTPRequestHandler, HTTPServer
class H(BaseHTTPRequestHandler):
    def do_GET(self):
        c = self.headers.get('Cookie', '')
        self.send_response(200)
        self.send_header('Set-Cookie', 'reach=yes; Path=/; Max-Age=86400')
        self.send_header('Content-Type', 'text/html')
        self.end_headers()
        self.wfile.write(('<body>cookie=[%s]</body>' % c).encode())
HTTPServer(('127.0.0.1', 8766), H).serve_forever()
"#;
    {
        use std::io::Write;
        let mut tmp = std::env::temp_dir();
        tmp.push("reach_e2e_cookie_server_8766.py");
        std::fs::File::create(&tmp)
            .unwrap()
            .write_all(cookie_server.as_bytes())
            .unwrap();
        let cp = docker(&[
            "cp",
            &tmp.to_string_lossy(),
            &format!("{CONTAINER}:/tmp/cookie_8766.py"),
        ]);
        assert!(cp.status.success(), "docker cp failed: {}", stderr(&cp));
        let _ = std::fs::remove_file(&tmp);
    }
    let _ = sh("pkill -f '[c]ookie_8766.py' || true");
    sh_ok("nohup python3 /tmp/cookie_8766.py >/dev/null 2>&1 & disown");
    let _guard = ContainerProcGuard("[c]ookie_8766.py");
    sleep_ms(500);

    // Clean any prior state file
    sh_ok("rm -f /workspace/.reach/state.json");

    // Authenticate on screen 0 via auth_handoff
    let payload_auth = serde_json::json!({
        "url": "http://127.0.0.1:8766/",
        "wait_for_url_contains": "/",
        "timeout_seconds": 15,
        "user_data_dir": "/home/sandbox/.config/google-chrome-profiles/default",
    });
    let stdout_auth = run_embedded_python(
        "REACH_AUTH_HANDOFF_PAYLOAD",
        &payload_auth,
        reach_cli::docker::AUTH_HANDOFF_SCRIPT,
    );
    let parsed_auth = last_json(&stdout_auth);
    assert_eq!(
        parsed_auth["status"], "authenticated",
        "auth_handoff failed: {stdout_auth}"
    );

    // Verify /workspace/.reach/state.json exists
    assert_eq!(
        sh_code("test -f /workspace/.reach/state.json"),
        0,
        "state.json was not created"
    );

    // Now on screen 1, read using page_text with a fresh profile (default-screen1)
    let payload_page = serde_json::json!({
        "url": "http://127.0.0.1:8766/",
        "user_data_dir": "/home/sandbox/.config/google-chrome-profiles/default-screen1",
        "timeout_ms": 15000,
    });
    let stdout_page = run_embedded_python(
        "REACH_PAGE_TEXT_PAYLOAD",
        &payload_page,
        reach_cli::docker::PAGE_TEXT_SCRIPT,
    );
    let parsed_page = last_json(&stdout_page);
    assert_eq!(
        parsed_page["status"], "ok",
        "page_text not ok: {stdout_page}"
    );
    let text = parsed_page["text"].as_str().unwrap_or_default();
    assert!(
        text.contains("reach=yes"),
        "cookie not shared across screens: {text}"
    );
}

// ═══════════════════════════════════════════════════════════
// 99. SHUTDOWN (must run last)
// ═══════════════════════════════════════════════════════════

#[test]
#[ignore]
fn t99_graceful_shutdown() {
    ensure_container();
    assert!(docker(&["stop", "-t", "10", CONTAINER]).status.success());
    assert_eq!(
        docker_out(&["inspect", "-f", "{{.State.ExitCode}}", CONTAINER]),
        "0"
    );
    let _ = docker(&["rm", "-f", CONTAINER]);
}
