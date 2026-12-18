mod commands {
    use apron_lib::runner;
    use apron_lib::state::AppState;
    use apron_shared::{LogLine, Process, ProcessStatus, Project, STATE_EVENT, Snapshot, Stream};
    use std::collections::BTreeMap;
    use std::net::TcpListener;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};
    use tauri::ipc::Channel;
    use tauri::test::{MockRuntime, mock_builder, mock_context, noop_assets};
    use tauri::{App, Listener, Manager};

    static NEXT_DIR_ID: AtomicU64 = AtomicU64::new(0);

    struct TempDir {
        path: PathBuf,
    }

    impl TempDir {
        fn new(label: &str) -> Self {
            let id = NEXT_DIR_ID.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!(
                "apron-commands-test-{label}-{}-{id}",
                std::process::id()
            ));
            std::fs::create_dir_all(&path).expect("create temp dir");
            Self { path }
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.path);
        }
    }

    fn free_port() -> u16 {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind ephemeral port");
        listener.local_addr().expect("local_addr").port()
    }

    fn make_process(id: &str, command: &str, ports: Vec<u16>, start_with_project: bool) -> Process {
        Process {
            id: id.to_string(),
            name: id.to_string(),
            command: command.to_string(),
            cwd: None,
            ports,
            env: BTreeMap::new(),
            start_with_project,
        }
    }

    fn make_project(id: &str, root_dir: &str, processes: Vec<Process>) -> Project {
        Project {
            id: id.to_string(),
            name: id.to_string(),
            root_dir: root_dir.to_string(),
            color: "#7aa2f7".to_string(),
            web_url: None,
            processes,
        }
    }

    fn setup_mock_app(label: &str, projects: Vec<Project>) -> (TempDir, App<MockRuntime>) {
        let dir = TempDir::new(label);
        let projects_json = serde_json::to_string_pretty(&projects).expect("serialize projects");
        std::fs::write(dir.path.join("projects.json"), projects_json).expect("write projects.json");

        let app = mock_builder()
            .manage(AppState::new(dir.path.clone()))
            .build(mock_context(noop_assets()))
            .expect("build mock tauri app");

        app.state::<AppState>().init(app.handle().clone());
        (dir, app)
    }

    fn wait_until<F>(timeout: Duration, mut cond: F) -> bool
    where
        F: FnMut() -> bool,
    {
        let deadline = Instant::now() + timeout;
        while Instant::now() < deadline {
            if cond() {
                return true;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        cond()
    }

    fn process_status(
        snap: &Snapshot,
        project_id: &str,
        process_id: &str,
    ) -> Option<ProcessStatus> {
        snap.processes
            .iter()
            .find(|p| p.project_id == project_id && p.process_id == process_id)
            .map(|p| p.status.clone())
    }

    #[test]
    fn unknown_id_returns_errors() {
        let dir = TempDir::new("unknown");
        let proj = make_project(
            "p1",
            &dir.path.to_string_lossy(),
            vec![make_process("web", "sh -c 'sleep 300'", vec![], true)],
        );
        let (_cfg_dir, app) = setup_mock_app("unknown-id", vec![proj]);
        let state = app.state::<AppState>();

        assert!(state.start_project("missing").is_err());
        assert!(state.stop_project("missing").is_err());
        assert!(state.restart_project("missing").is_err());
        assert!(state.start_process("missing", "web").is_err());
        assert!(state.start_process("p1", "missing").is_err());
        assert!(state.stop_process("missing", "web").is_err());
        assert!(state.stop_process("p1", "missing").is_err());
        assert!(state.restart_process("missing", "web").is_err());
        assert!(state.restart_process("p1", "missing").is_err());
        assert!(state.mark_seen("missing").is_err());
        assert!(state.delete_project("missing").is_err());
        assert!(
            state
                .subscribe_logs("missing", Channel::new(|_| Ok(())))
                .is_err()
        );
        assert!(state.clear_logs("missing", None).is_err());
        assert!(state.clear_logs("p1", Some("missing")).is_err());
        assert!(state.web_url("missing").is_err());
        assert!(state.project_dir("missing").is_err());
        assert!(state.stop_port_holder("missing", "web").is_err());
        assert!(state.stop_port_holder("p1", "missing").is_err());

        let _ = state.stop_all();
    }

    #[test]
    fn start_and_stop_emits_running_then_stopped() {
        let work_dir = TempDir::new("start-stop-work");
        let proj = make_project(
            "demo",
            &work_dir.path.to_string_lossy(),
            vec![
                make_process("main", "sh -c 'echo ready; sleep 300'", vec![], true),
                make_process("manual", "sh -c 'sleep 300'", vec![], false),
            ],
        );
        let (_cfg_dir, app) = setup_mock_app("start-stop", vec![proj]);

        let events: Arc<Mutex<Vec<Snapshot>>> = Arc::new(Mutex::new(Vec::new()));
        let events_cb = Arc::clone(&events);
        app.listen(STATE_EVENT, move |event| {
            if let Ok(snap) = serde_json::from_str::<Snapshot>(event.payload())
                && let Ok(mut guard) = events_cb.lock()
            {
                guard.push(snap);
            }
        });

        let state = app.state::<AppState>();
        state.start_project("demo").expect("start_project");

        // `manual` has start_with_project=false so it must remain Stopped.
        let snap_now = state.snapshot();
        assert_eq!(
            process_status(&snap_now, "demo", "manual"),
            Some(ProcessStatus::Stopped)
        );

        let pgid = snap_now
            .processes
            .iter()
            .find(|p| p.project_id == "demo" && p.process_id == "main")
            .and_then(|p| p.pid)
            .expect("main process should have pid");
        assert!(runner::group_alive(pgid));

        // Without declared ports, STARTUP_GRACE is 3 s, so Running should be reached within 5 s.
        let reached_running = wait_until(Duration::from_secs(5), || {
            process_status(&state.snapshot(), "demo", "main") == Some(ProcessStatus::Running)
        });
        assert!(reached_running, "expected process to transition to Running");

        state.stop_project("demo").expect("stop_project");
        assert_eq!(
            process_status(&state.snapshot(), "demo", "main"),
            Some(ProcessStatus::Stopped)
        );
        assert!(
            !runner::group_alive(pgid),
            "process group should be gone after stop"
        );

        let seen_events = events.lock().expect("events lock");
        assert!(
            seen_events
                .iter()
                .any(|s| process_status(s, "demo", "main") == Some(ProcessStatus::Running)),
            "expected STATE_EVENT with Running"
        );
        assert!(
            seen_events
                .iter()
                .any(|s| process_status(s, "demo", "main") == Some(ProcessStatus::Stopped)),
            "expected STATE_EVENT with Stopped"
        );
    }

    #[test]
    fn exit_three_sets_failed_and_unseen() {
        let work_dir = TempDir::new("exit3-work");
        let proj = make_project(
            "failproj",
            &work_dir.path.to_string_lossy(),
            vec![make_process("boom", "sh -c 'exit 3'", vec![], true)],
        );
        let (_cfg_dir, app) = setup_mock_app("exit3", vec![proj]);
        let state = app.state::<AppState>();

        state
            .start_process("failproj", "boom")
            .expect("start_process");

        let failed = wait_until(Duration::from_secs(5), || {
            process_status(&state.snapshot(), "failproj", "boom")
                == Some(ProcessStatus::Failed { code: Some(3) })
        });
        assert!(failed, "expected Failed {{ code: Some(3) }}");

        let proc_state = state
            .snapshot()
            .processes
            .into_iter()
            .find(|p| p.project_id == "failproj" && p.process_id == "boom")
            .expect("proc_state");
        assert!(proc_state.unseen, "expected unseen=true after failure");

        state.mark_seen("failproj").expect("mark_seen");
        let proc_after = state
            .snapshot()
            .processes
            .into_iter()
            .find(|p| p.project_id == "failproj" && p.process_id == "boom")
            .expect("proc_after");
        assert!(!proc_after.unseen, "expected unseen=false after mark_seen");

        let _ = state.stop_all();
    }

    #[test]
    fn port_busy_detected_by_watcher_and_blocks_start() {
        let work_dir = TempDir::new("portbusy-work");
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind ephemeral port");
        let port = listener.local_addr().expect("local_addr").port();

        let proj = make_project(
            "portproj",
            &work_dir.path.to_string_lossy(),
            vec![make_process("srv", "sh -c 'sleep 300'", vec![port], true)],
        );
        let (_cfg_dir, app) = setup_mock_app("portbusy", vec![proj]);
        let state = app.state::<AppState>();

        let busy = wait_until(Duration::from_secs(4), || {
            matches!(
                process_status(&state.snapshot(), "portproj", "srv"),
                Some(ProcessStatus::PortBusy { port: p, .. }) if p == port
            )
        });
        assert!(busy, "expected watcher to detect PortBusy on port {port}");

        let proc_state = state
            .snapshot()
            .processes
            .into_iter()
            .find(|p| p.project_id == "portproj" && p.process_id == "srv")
            .expect("proc_state");
        assert!(
            proc_state.unseen,
            "expected unseen=true on PortBusy transition"
        );

        let start_err = state
            .start_process("portproj", "srv")
            .expect_err("start_process should fail when port is busy");
        assert!(
            start_err.contains(&port.to_string()),
            "expected error mentioning port {port}, got: {start_err}"
        );

        drop(listener);
        let cleared = wait_until(Duration::from_secs(4), || {
            process_status(&state.snapshot(), "portproj", "srv") == Some(ProcessStatus::Stopped)
        });
        assert!(cleared, "expected PortBusy to clear back to Stopped");

        let _ = state.stop_all();
    }

    #[test]
    fn delete_refused_while_running_and_allowed_when_stopped() {
        let work_dir = TempDir::new("delete-work");
        let proj = make_project(
            "delproj",
            &work_dir.path.to_string_lossy(),
            vec![make_process("svc", "sh -c 'sleep 300'", vec![], true)],
        );
        let (_cfg_dir, app) = setup_mock_app("delete", vec![proj]);
        let state = app.state::<AppState>();

        state
            .start_process("delproj", "svc")
            .expect("start_process");
        assert!(
            state.delete_project("delproj").is_err(),
            "delete_project must be refused while running"
        );

        state.stop_project("delproj").expect("stop_project");
        state
            .delete_project("delproj")
            .expect("delete_project should succeed once stopped");
        assert!(
            state.snapshot().projects.is_empty(),
            "project should be removed from snapshot"
        );
    }

    #[test]
    fn subscribe_logs_and_clear_logs_and_web_url() {
        let work_dir = TempDir::new("logs-work");
        let port = free_port();
        let proj = make_project(
            "logproj",
            &work_dir.path.to_string_lossy(),
            vec![make_process(
                "app",
                "sh -c 'echo hello-apron; sleep 300'",
                vec![port],
                true,
            )],
        );
        let (_cfg_dir, app) = setup_mock_app("logs", vec![proj]);
        let state = app.state::<AppState>();

        assert_eq!(
            state.web_url("logproj").expect("web_url"),
            format!("http://localhost:{port}")
        );

        let streamed: Arc<Mutex<Vec<LogLine>>> = Arc::new(Mutex::new(Vec::new()));
        let streamed_cb = Arc::clone(&streamed);
        let channel = Channel::new(move |body| {
            if let tauri::ipc::InvokeResponseBody::Json(json_str) = body
                && let Ok(line) = serde_json::from_str::<LogLine>(&json_str)
                && let Ok(mut guard) = streamed_cb.lock()
            {
                guard.push(line);
            }
            Ok(())
        });

        let initial = state
            .subscribe_logs("logproj", channel)
            .expect("subscribe_logs");
        assert!(initial.is_empty());

        state
            .start_process("logproj", "app")
            .expect("start_process");

        let got_output = wait_until(Duration::from_secs(5), || {
            let guard = streamed.lock().expect("streamed lock");
            guard
                .iter()
                .any(|l| l.stream == Stream::System && l.text.starts_with("$ "))
                && guard.iter().any(|l| l.text.contains("hello-apron"))
        });
        assert!(got_output, "expected system start line and stdout line");

        state.clear_logs("logproj", None).expect("clear_logs");
        let after_clear = state
            .subscribe_logs("logproj", Channel::new(|_| Ok(())))
            .expect("re-subscribe");
        assert!(after_clear.is_empty(), "logs should be empty after clear");

        let _ = state.stop_all();
    }

    #[test]
    fn init_emits_seeded_projects_for_tray_and_ui() {
        let dir = TempDir::new("init-emit");
        let app = mock_builder()
            .manage(AppState::new(dir.path.clone()))
            .build(mock_context(noop_assets()))
            .expect("build mock tauri app");

        let events: Arc<Mutex<Vec<Snapshot>>> = Arc::new(Mutex::new(Vec::new()));
        let events_cb = Arc::clone(&events);
        app.listen(STATE_EVENT, move |event| {
            if let Ok(snap) = serde_json::from_str::<Snapshot>(event.payload())
                && let Ok(mut guard) = events_cb.lock()
            {
                guard.push(snap);
            }
        });

        app.state::<AppState>().init(app.handle().clone());

        let emitted = wait_until(Duration::from_secs(2), || {
            events.lock().map(|g| !g.is_empty()).unwrap_or(false)
        });
        assert!(emitted, "init must emit STATE_EVENT with seeded projects");
        let guard = events.lock().expect("events lock");
        assert_eq!(guard[0].projects.len(), 3);
    }

    #[test]
    fn save_and_delete_blocked_when_config_error_set() {
        let dir = TempDir::new("broken-cfg");
        let projects_path = dir.path.join("projects.json");
        let broken_bytes = b"{ broken json !!";
        std::fs::write(&projects_path, broken_bytes).expect("write broken projects.json");

        let app = mock_builder()
            .manage(AppState::new(dir.path.clone()))
            .build(mock_context(noop_assets()))
            .expect("build mock tauri app");
        app.state::<AppState>().init(app.handle().clone());

        let state = app.state::<AppState>();
        assert!(state.snapshot().config_error.is_some());

        let work_dir = TempDir::new("broken-cfg-work");
        let new_proj = make_project(
            "newp",
            &work_dir.path.to_string_lossy(),
            vec![make_process("dev", "sh -c 'sleep 300'", vec![], true)],
        );

        let save_err = state
            .save_project(new_proj)
            .expect_err("save_project must fail while config_error is set");
        assert!(
            save_err.contains("sửa hoặc xóa file"),
            "unexpected save_project error: {save_err}"
        );
        assert!(
            save_err.contains(projects_path.to_string_lossy().as_ref()),
            "error should name projects.json path: {save_err}"
        );

        let del_err = state
            .delete_project("any")
            .expect_err("delete_project must fail while config_error is set");
        assert!(
            del_err.contains("sửa hoặc xóa file"),
            "unexpected delete_project error: {del_err}"
        );

        let after_bytes = std::fs::read(&projects_path).expect("read projects.json");
        assert_eq!(
            after_bytes, broken_bytes,
            "broken projects.json must stay byte-identical"
        );
    }

    #[test]
    fn stop_process_does_not_clobber_newer_run() {
        let work_dir = TempDir::new("stop-race-work");
        let proj = make_project(
            "raceproj",
            &work_dir.path.to_string_lossy(),
            vec![make_process(
                "svc",
                "(trap '' TERM; exec sleep 300) & wait",
                vec![],
                true,
            )],
        );
        let (_cfg_dir, app) = setup_mock_app("stop-race", vec![proj]);
        let state = app.state::<AppState>();

        state.start_process("raceproj", "svc").expect("first start");
        let old_pgid = state
            .snapshot()
            .processes
            .into_iter()
            .find(|p| p.project_id == "raceproj" && p.process_id == "svc")
            .and_then(|p| p.pid)
            .expect("first run pid");

        // Let the background subshell execute `trap '' TERM; exec sleep 300` before SIGTERM arrives.
        std::thread::sleep(Duration::from_millis(200));

        let handle = app.handle().clone();
        let stop_thread =
            std::thread::spawn(move || handle.state::<AppState>().stop_process("raceproj", "svc"));

        let became_stopped = wait_until(Duration::from_secs(5), || {
            process_status(&state.snapshot(), "raceproj", "svc") == Some(ProcessStatus::Stopped)
        });
        assert!(became_stopped, "leader bash should exit on SIGTERM");
        assert!(
            runner::group_alive(old_pgid),
            "background sleep trapping TERM should still be alive"
        );

        state
            .start_process("raceproj", "svc")
            .expect("second start");
        let new_pgid = state
            .snapshot()
            .processes
            .into_iter()
            .find(|p| p.project_id == "raceproj" && p.process_id == "svc")
            .and_then(|p| p.pid)
            .expect("second run pid");
        assert_ne!(old_pgid, new_pgid);

        stop_thread
            .join()
            .expect("stop thread panicked")
            .expect("old stop_process failed");

        let snap_after = state.snapshot();
        let proc_after = snap_after
            .processes
            .into_iter()
            .find(|p| p.project_id == "raceproj" && p.process_id == "svc")
            .expect("proc_after");
        assert!(
            matches!(
                proc_after.status,
                ProcessStatus::Starting | ProcessStatus::Running
            ),
            "newer run should still be Starting/Running, got {:?}",
            proc_after.status
        );
        assert_eq!(proc_after.pid, Some(new_pgid));
        assert!(runner::group_alive(new_pgid));

        let _ = state.stop_all();
        let _ = runner::stop_group(old_pgid, Duration::from_millis(100));
        let _ = runner::stop_group(new_pgid, Duration::from_millis(100));
    }

    #[test]
    fn save_project_rejects_removing_running_process() {
        let work_dir = TempDir::new("remove-running-work");
        let mut proj = make_project(
            "editproj",
            &work_dir.path.to_string_lossy(),
            vec![
                make_process("p1", "sh -c 'sleep 300'", vec![], true),
                make_process("p2", "sh -c 'sleep 300'", vec![], false),
            ],
        );
        let (_cfg_dir, app) = setup_mock_app("remove-running", vec![proj.clone()]);
        let state = app.state::<AppState>();

        state.start_process("editproj", "p1").expect("start p1");

        proj.processes.retain(|p| p.id != "p1");
        let res = state.save_project(proj.clone()).expect("save_project");
        assert!(
            res.errors.iter().any(|e| {
                e.field == "processes" && e.message == "Dừng process p1 trước khi xóa nó"
            }),
            "expected FieldError rejecting removal of running p1, got: {:?}",
            res.errors
        );
        assert_eq!(state.snapshot().projects[0].processes.len(), 2);

        state.stop_process("editproj", "p1").expect("stop p1");
        let res_after = state.save_project(proj).expect("save_project after stop");
        assert!(res_after.errors.is_empty());
        assert_eq!(state.snapshot().projects[0].processes.len(), 1);

        let _ = state.stop_all();
    }
}
