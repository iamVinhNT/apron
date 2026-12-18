#!/usr/bin/env python3
"""Apron (Python prototype): a small local dashboard to start, stop and watch dev projects.

Run:  python3 ~/DEV/apron/apron.py   ->  http://127.0.0.1:4999
Stopping the dashboard (Ctrl+C) also stops every project it started.
"""
import glob
import json
import os
import re
import shutil
import signal
import socket
import subprocess
import sys
import time
import webbrowser
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from urllib.parse import parse_qs, urlparse

PORT = 4999
DEV = Path.home() / "DEV"
LOGS = Path(__file__).resolve().parent / "logs"
LOG_TAIL_BYTES = 64 * 1024

# Commands are fixed here; the web page can only pick a project id, never send a command.
PROJECTS = {
    "english-study": {
        "cwd": DEV / "english-study",
        # Web on 5373 because kube-dojo owns 5173 with strictPort.
        "cmd": "npm run dev:server & npm run dev:web -- --port 5373 --strictPort & wait",
        "url": "http://127.0.0.1:5373",
        "ports": [4310, 5373],
    },
    "kube-dojo": {
        "cwd": DEV / "kube-dojo",
        "cmd": "npm run dev",
        "url": "http://127.0.0.1:5173",
        "ports": [4000, 5173],
    },
    "net-dojo": {
        "cwd": DEV / "net-dojo",
        "cmd": "npm run dev",
        "url": "http://127.0.0.1:5273",
        "ports": [4100, 5273],
    },
}

ALLOWED_HOSTS = {f"127.0.0.1:{PORT}", f"localhost:{PORT}"}
ALLOWED_ORIGINS = {f"http://{h}" for h in ALLOWED_HOSTS}
ANSI = re.compile(r"\x1b\[[0-9;?]*[ -/]*[@-~]")

procs: dict[str, subprocess.Popen] = {}


def child_env() -> dict:
    """Environment for projects. Adds an nvm node to PATH when launched from a desktop icon."""
    env = {**os.environ, "FORCE_COLOR": "0"}
    if not shutil.which("node"):
        # ponytail: picks the last nvm version by name sort, add .nvmrc support if projects pin different versions
        bins = sorted(glob.glob(str(Path.home() / ".nvm/versions/node/*/bin")))
        if bins:
            env["PATH"] = bins[-1] + os.pathsep + env.get("PATH", "")
    return env


def group_alive(pid: int) -> bool:
    try:
        os.killpg(pid, 0)
        return True
    except ProcessLookupError:
        return False
    except PermissionError:
        return True


def is_running(pid_key: str) -> bool:
    p = procs.get(pid_key)
    if not p:
        return False
    p.poll()  # reap the shell if it exited, so it does not count as alive
    return group_alive(p.pid)


def port_busy(port: int) -> bool:
    try:
        with socket.create_connection(("127.0.0.1", port), timeout=0.2):
            return True
    except OSError:
        return False


def start(pid_key: str) -> None:
    if is_running(pid_key):
        return
    cfg = PROJECTS[pid_key]
    LOGS.mkdir(exist_ok=True)
    with open(LOGS / f"{pid_key}.log", "wb") as log:
        log.write(f"--- start {time.strftime('%Y-%m-%d %H:%M:%S')}: {cfg['cmd']}\n".encode())
        log.flush()
        # Own process group: Stop kills npm, vite and node children together.
        procs[pid_key] = subprocess.Popen(
            ["bash", "-c", cfg["cmd"]],
            cwd=cfg["cwd"],
            stdin=subprocess.DEVNULL,
            stdout=log,
            stderr=subprocess.STDOUT,
            start_new_session=True,
            env=child_env(),
        )


def stop(pid_key: str) -> None:
    p = procs.get(pid_key)
    if not p or not group_alive(p.pid):
        return
    os.killpg(p.pid, signal.SIGTERM)
    deadline = time.time() + 8
    while time.time() < deadline:
        p.poll()
        if not group_alive(p.pid):
            return
        time.sleep(0.2)
    try:
        os.killpg(p.pid, signal.SIGKILL)
    except ProcessLookupError:
        pass
    p.poll()


def status() -> dict:
    out = {}
    for key, cfg in PROJECTS.items():
        running = is_running(key)
        out[key] = {
            "running": running,
            "url": cfg["url"],
            "ports": cfg["ports"],
            # A port in use while we did not start it: the project runs in another terminal.
            "busy": [] if running else [p for p in cfg["ports"] if port_busy(p)],
        }
    return out


def read_log(pid_key: str) -> str:
    path = LOGS / f"{pid_key}.log"
    if not path.exists():
        return ""
    with open(path, "rb") as f:
        size = f.seek(0, os.SEEK_END)
        f.seek(max(0, size - LOG_TAIL_BYTES))
        text = f.read().decode("utf-8", "replace")
    if size > LOG_TAIL_BYTES:
        text = text.split("\n", 1)[-1]
    return ANSI.sub("", text)


ACTIONS = {
    "start": start,
    "stop": stop,
    "restart": lambda k: (stop(k), start(k)),
}


class Handler(BaseHTTPRequestHandler):
    def log_message(self, *args):  # keep the terminal quiet
        pass

    def send(self, code: int, body: str, ctype: str = "application/json") -> None:
        data = body.encode()
        self.send_response(code)
        self.send_header("Content-Type", f"{ctype}; charset=utf-8")
        self.send_header("Content-Length", str(len(data)))
        self.send_header("Cache-Control", "no-store")
        self.end_headers()
        self.wfile.write(data)

    def host_ok(self) -> bool:
        # Blocks DNS rebinding: other sites cannot read logs or status through a fake host name.
        return self.headers.get("Host") in ALLOWED_HOSTS

    def do_GET(self):
        if not self.host_ok():
            return self.send(403, '{"error":"bad host"}')
        url = urlparse(self.path)
        if url.path == "/":
            return self.send(200, PAGE, "text/html")
        if url.path == "/api/status":
            return self.send(200, json.dumps(status()))
        if url.path == "/api/log":
            key = parse_qs(url.query).get("id", [""])[0]
            if key not in PROJECTS:
                return self.send(404, '{"error":"unknown project"}')
            return self.send(200, read_log(key), "text/plain")
        self.send(404, '{"error":"not found"}')

    def do_POST(self):
        # Blocks CSRF: a page on another origin cannot start or stop projects.
        if not self.host_ok() or self.headers.get("Origin") not in ALLOWED_ORIGINS:
            return self.send(403, '{"error":"bad origin"}')
        url = urlparse(self.path)
        action = url.path.removeprefix("/api/")
        key = parse_qs(url.query).get("id", [""])[0]
        keys = list(PROJECTS) if key == "all" else [key]
        if action not in ACTIONS or not all(k in PROJECTS for k in keys):
            return self.send(400, '{"error":"bad request"}')
        try:
            for k in keys:
                ACTIONS[action](k)
        except OSError as e:
            return self.send(500, json.dumps({"error": str(e)}))
        self.send(200, json.dumps(status()))


PAGE = """<!DOCTYPE html>
<html lang="vi">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>Apron</title>
<link rel="icon" href="data:,">
<style>
  :root { color-scheme: light dark; --bg:#f6f6f4; --card:#fff; --fg:#1d1d1b; --muted:#6b6b66;
          --line:#e2e2dc; --ok:#1f8a4c; --warn:#b26a00; --off:#9a9a94; --accent:#2b59c3; --on-accent:#fff; }
  @media (prefers-color-scheme: dark) {
    :root { --bg:#151514; --card:#1f1f1d; --fg:#ececea; --muted:#a3a39d; --line:#33332f;
            --ok:#4cc47f; --warn:#e0a040; --off:#77776f; --accent:#7ea2ff; --on-accent:#0b1530; }
  }
  * { box-sizing: border-box; }
  body { margin:0; font:15px/1.45 system-ui, sans-serif; background:var(--bg); color:var(--fg); }
  main { max-width:1100px; margin:0 auto; padding:24px 20px 40px; }
  header { display:flex; align-items:center; gap:12px; flex-wrap:wrap; margin-bottom:18px; }
  h1 { font-size:20px; margin:0 auto 0 0; }
  .grid { display:grid; grid-template-columns:repeat(auto-fit, minmax(300px, 1fr)); gap:14px; }
  .card { background:var(--card); border:1px solid var(--line); border-radius:10px; padding:14px 16px; }
  .card.sel { border-color:var(--accent); }
  .row { display:flex; align-items:center; gap:8px; flex-wrap:wrap; }
  .name { font-weight:600; font-size:16px; margin-right:auto; background:none; border:0; color:inherit;
          font:inherit; font-weight:600; cursor:pointer; padding:0; }
  .state { font-size:13px; color:var(--muted); display:flex; align-items:center; gap:6px; }
  .dot { width:9px; height:9px; border-radius:50%; background:var(--off); }
  .on .dot { background:var(--ok); } .busy .dot { background:var(--warn); }
  .meta { color:var(--muted); font-size:13px; margin:6px 0 12px; }
  button, a.btn { font:inherit; font-size:14px; padding:7px 12px; border-radius:7px; border:1px solid var(--line);
          background:var(--bg); color:var(--fg); cursor:pointer; text-decoration:none; min-height:36px;
          display:inline-flex; align-items:center; }
  button.primary { background:var(--accent); border-color:var(--accent); color:var(--on-accent); }
  button:disabled { opacity:.45; cursor:default; }
  button:focus-visible, a.btn:focus-visible, .name:focus-visible { outline:2px solid var(--accent); outline-offset:2px; }
  section.logs { margin-top:18px; }
  section.logs h2 { font-size:15px; margin:0 0 8px; }
  pre { background:#111; color:#ddd; border-radius:10px; padding:12px 14px; height:52vh; overflow:auto;
        font:12.5px/1.5 ui-monospace, monospace; white-space:pre-wrap; word-break:break-word; margin:0; }
  .err { color:#c0392b; font-size:13px; min-height:1em; }
</style>
</head>
<body>
<main>
  <header>
    <h1>Apron</h1>
    <button class="primary" data-act="start" data-id="all">Chạy tất cả</button>
    <button data-act="stop" data-id="all">Dừng tất cả</button>
  </header>
  <p class="err" id="err" role="alert"></p>
  <div class="grid" id="grid"></div>
  <section class="logs">
    <h2 id="logtitle">Log</h2>
    <pre id="log" tabindex="0" aria-live="off"></pre>
  </section>
</main>
<script>
const grid = document.getElementById('grid'), logEl = document.getElementById('log');
const errEl = document.getElementById('err');
let selected = null, data = {};

function render() {
  grid.innerHTML = '';
  for (const [id, s] of Object.entries(data)) {
    const cls = s.running ? 'on' : (s.busy.length ? 'busy' : '');
    const text = s.running ? 'Đang chạy'
      : s.busy.length ? 'Cổng ' + s.busy.join(', ') + ' đang bị chiếm (chạy ở nơi khác?)' : 'Đã dừng';
    const card = document.createElement('div');
    card.className = 'card' + (id === selected ? ' sel' : '');
    card.innerHTML = `
      <div class="row"><button class="name" data-sel="${id}">${id}</button>
        <span class="state ${cls}"><span class="dot"></span>${text}</span></div>
      <div class="meta">Cổng ${s.ports.join(', ')}</div>
      <div class="row">
        <button class="primary" data-act="start" data-id="${id}" ${s.running ? 'disabled' : ''}>Chạy</button>
        <button data-act="stop" data-id="${id}" ${s.running ? '' : 'disabled'}>Dừng</button>
        <button data-act="restart" data-id="${id}" ${s.running ? '' : 'disabled'}>Chạy lại</button>
        <a class="btn" href="${s.url}" target="_blank" rel="noopener">Mở web</a>
        <button data-sel="${id}">Xem log</button>
      </div>`;
    grid.appendChild(card);
  }
}

async function refresh() {
  try { data = await (await fetch('/api/status')).json(); render(); errEl.textContent = ''; }
  catch { errEl.textContent = 'Mất kết nối tới Apron.'; }
}

async function loadLog() {
  if (!selected) return;
  const atBottom = logEl.scrollHeight - logEl.scrollTop - logEl.clientHeight < 40;
  let r;
  try { r = await fetch('/api/log?id=' + encodeURIComponent(selected)); } catch { return; }
  logEl.textContent = (await r.text()) || '(chưa có log)';
  if (atBottom) logEl.scrollTop = logEl.scrollHeight;
}

function select(id) {
  selected = id;
  document.getElementById('logtitle').textContent = 'Log: ' + id;
  render(); loadLog().then(() => { logEl.scrollTop = logEl.scrollHeight; });
}

document.addEventListener('click', async (e) => {
  const b = e.target.closest('button');
  if (!b) return;
  if (b.dataset.sel) return select(b.dataset.sel);
  if (!b.dataset.act) return;
  b.disabled = true;
  if (b.dataset.id !== 'all') select(b.dataset.id);
  const r = await fetch(`/api/${b.dataset.act}?id=${encodeURIComponent(b.dataset.id)}`, { method: 'POST' });
  if (r.ok) { data = await r.json(); render(); } else { errEl.textContent = 'Lỗi: ' + (await r.text()); }
  loadLog();
});

refresh(); setInterval(refresh, 2000); setInterval(loadLog, 1500);
select('english-study');
</script>
</body>
</html>
"""


def main() -> None:
    url = f"http://127.0.0.1:{PORT}"
    try:
        server = ThreadingHTTPServer(("127.0.0.1", PORT), Handler)
    except OSError:
        # Already running (for example a second click on the desktop icon): just show it.
        print(f"Apron already runs at {url}")
        webbrowser.open(url)
        return
    signal.signal(signal.SIGTERM, lambda *_: sys.exit(0))
    print(f"Apron: {url}  (Ctrl+C to stop dashboard and all projects)")
    if "--no-browser" not in sys.argv:
        webbrowser.open(url)
    try:
        server.serve_forever()
    except KeyboardInterrupt:
        pass
    finally:
        for key in PROJECTS:
            stop(key)
        server.server_close()


if __name__ == "__main__":
    main()
