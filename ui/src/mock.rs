//! Fake data for building the UI in a plain browser (`trunk serve`), where the
//! backend is not available. T10 stops using it once the UI is wired to Tauri.
//!
//! Contract file: only the lead changes it.

use apron_shared::{LogLine, Process, ProcessState, ProcessStatus, Project, Snapshot, Stream};
use std::collections::BTreeMap;

fn process(id: &str, command: &str, ports: &[u16]) -> Process {
    Process {
        id: id.into(),
        name: id.into(),
        command: command.into(),
        cwd: None,
        ports: ports.to_vec(),
        env: BTreeMap::new(),
        start_with_project: true,
    }
}

fn state(project: &str, process: &str, status: ProcessStatus, pid: Option<u32>) -> ProcessState {
    ProcessState {
        project_id: project.into(),
        process_id: process.into(),
        started_at: pid.map(|_| 1_766_021_781_000),
        status,
        pid,
        detected_ports: Vec::new(),
        from_previous_session: false,
        unseen: false,
    }
}

/// The three sample projects in the states of `docs/design/gate-sketch.html`,
/// plus a failed fourth project.
pub fn snapshot() -> Snapshot {
    let home = "/home/me";
    let mut seed = process("seed", "npm run seed", &[]);
    seed.start_with_project = false;
    let projects = vec![
        Project {
            id: "english-study".into(),
            name: "english-study".into(),
            root_dir: format!("{home}/DEV/english-study"),
            color: "#7aa2f7".into(),
            web_url: None,
            processes: vec![
                process("api", "npm run dev:server", &[4310]),
                process(
                    "web",
                    "npm run dev:web -- --port 5373 --strictPort",
                    &[5373],
                ),
                seed,
            ],
        },
        Project {
            id: "kube-dojo".into(),
            name: "kube-dojo".into(),
            root_dir: format!("{home}/DEV/kube-dojo"),
            color: "#bb9af7".into(),
            web_url: None,
            processes: vec![process("dev", "npm run dev", &[4000, 5173])],
        },
        Project {
            id: "net-dojo".into(),
            name: "net-dojo".into(),
            root_dir: format!("{home}/DEV/net-dojo"),
            color: "#9ece6a".into(),
            web_url: None,
            processes: vec![process("dev", "npm run dev", &[4100, 5273])],
        },
        Project {
            id: "broken".into(),
            name: "broken-demo".into(),
            root_dir: format!("{home}/DEV/broken-demo"),
            color: "#e0af68".into(),
            web_url: None,
            processes: vec![process("dev", "npm run dev", &[])],
        },
    ];
    let mut net = state(
        "net-dojo",
        "dev",
        ProcessStatus::PortBusy {
            port: 5273,
            pid: 51234,
            name: "python3".into(),
        },
        None,
    );
    net.unseen = true;
    let mut broken = state(
        "broken",
        "dev",
        ProcessStatus::Failed { code: Some(3) },
        None,
    );
    broken.unseen = true;
    Snapshot {
        projects,
        processes: vec![
            state("english-study", "api", ProcessStatus::Running, Some(47102)),
            state("english-study", "web", ProcessStatus::Running, Some(47115)),
            state("english-study", "seed", ProcessStatus::Done, None),
            state("kube-dojo", "dev", ProcessStatus::Stopped, None),
            net,
            broken,
        ],
        config_error: None,
        needs_restart: Vec::new(),
        tray_available: true,
        home: home.into(),
    }
}

/// `n` log lines for english-study, with ANSI colours, warnings and errors.
pub fn log_lines(n: usize) -> Vec<LogLine> {
    let samples: [(&str, Stream, &str); 6] = [
        (
            "api",
            Stream::Stdout,
            "English Study: http://127.0.0.1:4310",
        ),
        (
            "web",
            Stream::Stdout,
            "\x1b[1m\x1b[32mVITE v8.4.4\x1b[0m  ready in \x1b[1m340\x1b[0m ms",
        ),
        (
            "web",
            Stream::Stdout,
            "  \x1b[32m➜\x1b[0m  \x1b[1mLocal\x1b[0m:   \x1b[36mhttp://127.0.0.1:5373/\x1b[0m",
        ),
        (
            "api",
            Stream::Stdout,
            "GET /api/lessons \x1b[32m200\x1b[0m 12ms",
        ),
        (
            "api",
            Stream::Stderr,
            "\x1b[33mWARN\x1b[0m  slow query lessons.list 410ms",
        ),
        (
            "api",
            Stream::Stderr,
            "\x1b[31mError\x1b[0m: connect ECONNREFUSED 127.0.0.1:5432",
        ),
    ];
    (0..n)
        .map(|i| {
            let (process_id, stream, text) = samples[i % samples.len()];
            LogLine {
                project_id: "english-study".into(),
                process_id: process_id.into(),
                ts: 1_766_021_782_000 + i as u64 * 700,
                stream,
                text: format!("{text} #{i}"),
            }
        })
        .collect()
}
