mod runner {
    use apron_lib::runner::{
        Exit, STARTUP_GRACE, STOP_GRACE, SpawnSpec, group_alive, is_ready, processes_to_start,
        resolve_cwd, spawn, status_after_exit, stop_group,
    };
    use apron_shared::{Process, ProcessStatus, Project, Stream};
    use std::collections::BTreeMap;
    use std::path::PathBuf;
    use std::sync::{Arc, Mutex, mpsc};
    use std::time::{Duration, Instant};

    fn dummy_project(root_dir: &str, processes: Vec<Process>) -> Project {
        Project {
            id: "proj-1".into(),
            name: "test".into(),
            root_dir: root_dir.into(),
            color: "#7aa2f7".into(),
            web_url: None,
            processes,
        }
    }

    fn dummy_process(id: &str, start_with_project: bool, cwd: Option<&str>) -> Process {
        Process {
            id: id.into(),
            name: id.into(),
            command: "true".into(),
            cwd: cwd.map(str::to_string),
            ports: Vec::new(),
            env: BTreeMap::new(),
            start_with_project,
        }
    }

    #[test]
    fn start_streams_lines_and_applies_env_and_cwd() {
        let cwd = std::env::temp_dir().canonicalize().unwrap();
        let mut env = BTreeMap::new();
        env.insert("FOO".into(), "bar_val".into());
        let path_env = std::env::var("PATH").unwrap_or_default();

        let spec = SpawnSpec {
            command: "printf '%s\\n' \"$FOO\"; pwd; sleep 300",
            cwd: &cwd,
            path_env: &path_env,
            env: &env,
        };

        let (line_tx, line_rx) = mpsc::channel();
        let line_tx = Arc::new(Mutex::new(line_tx));
        let pid = spawn(
            &spec,
            move |stream, line| {
                let _ = line_tx.lock().unwrap().send((stream, line));
            },
            |_| {},
        )
        .unwrap();

        assert!(pid > 0);
        assert!(group_alive(pid));

        let first = line_rx.recv_timeout(Duration::from_secs(3)).unwrap();
        let second = line_rx.recv_timeout(Duration::from_secs(3)).unwrap();
        assert_eq!(first, (Stream::Stdout, "bar_val".to_string()));
        assert_eq!(second, (Stream::Stdout, cwd.to_string_lossy().into_owned()));

        stop_group(pid, Duration::from_secs(1)).unwrap();
        assert!(!group_alive(pid));
    }

    #[test]
    fn start_missing_cwd_returns_readable_error() {
        let missing = PathBuf::from("/nonexistent-apron-test-dir-xyz");
        let env = BTreeMap::new();
        let spec = SpawnSpec {
            command: "echo hi",
            cwd: &missing,
            path_env: "/usr/bin:/bin",
            env: &env,
        };

        let err = spawn(&spec, |_, _| {}, |_| {}).unwrap_err();
        assert!(err.contains("echo hi"));
        assert!(err.contains("nonexistent-apron-test-dir-xyz"));
    }

    #[test]
    fn stop_kills_group_cleanly_within_grace() {
        let cwd = std::env::temp_dir();
        let env = BTreeMap::new();
        let path_env = std::env::var("PATH").unwrap_or_default();
        let spec = SpawnSpec {
            command: "sh -c 'sleep 300 & sleep 300'",
            cwd: &cwd,
            path_env: &path_env,
            env: &env,
        };

        let pid = spawn(&spec, |_, _| {}, |_| {}).unwrap();
        std::thread::sleep(Duration::from_millis(100));
        assert!(group_alive(pid));

        let started = Instant::now();
        stop_group(pid, STOP_GRACE).unwrap();
        assert!(started.elapsed() < Duration::from_secs(10));
        assert!(!group_alive(pid));
    }

    #[test]
    fn stop_kills_group_ignoring_sigterm_after_grace() {
        let cwd = std::env::temp_dir();
        let env = BTreeMap::new();
        let path_env = std::env::var("PATH").unwrap_or_default();
        let spec = SpawnSpec {
            command: "trap '' TERM; sleep 300",
            cwd: &cwd,
            path_env: &path_env,
            env: &env,
        };

        let pid = spawn(&spec, |_, _| {}, |_| {}).unwrap();
        std::thread::sleep(Duration::from_millis(100));
        assert!(group_alive(pid));

        let started = Instant::now();
        stop_group(pid, Duration::from_secs(1)).unwrap();
        let elapsed = started.elapsed();
        assert!(elapsed >= Duration::from_secs(1));
        assert!(elapsed < Duration::from_secs(5));
        assert!(!group_alive(pid));
    }

    #[test]
    fn exit_states_cover_zero_nonzero_and_user_stop() {
        let cwd = std::env::temp_dir();
        let env = BTreeMap::new();
        let path_env = std::env::var("PATH").unwrap_or_default();

        let (tx0, rx0) = mpsc::channel();
        spawn(
            &SpawnSpec {
                command: "exit 0",
                cwd: &cwd,
                path_env: &path_env,
                env: &env,
            },
            |_, _| {},
            move |exit| {
                let _ = tx0.send(exit);
            },
        )
        .unwrap();
        let exit0 = rx0.recv_timeout(Duration::from_secs(3)).unwrap();
        assert_eq!(exit0, Exit::Code(0));
        assert_eq!(status_after_exit(exit0, false), ProcessStatus::Done);

        let (tx3, rx3) = mpsc::channel();
        spawn(
            &SpawnSpec {
                command: "exit 3",
                cwd: &cwd,
                path_env: &path_env,
                env: &env,
            },
            |_, _| {},
            move |exit| {
                let _ = tx3.send(exit);
            },
        )
        .unwrap();
        let exit3 = rx3.recv_timeout(Duration::from_secs(3)).unwrap();
        assert_eq!(exit3, Exit::Code(3));
        assert_eq!(
            status_after_exit(exit3, false),
            ProcessStatus::Failed { code: Some(3) }
        );

        let (tx_stop, rx_stop) = mpsc::channel();
        let pid = spawn(
            &SpawnSpec {
                command: "sleep 300",
                cwd: &cwd,
                path_env: &path_env,
                env: &env,
            },
            |_, _| {},
            move |exit| {
                let _ = tx_stop.send(exit);
            },
        )
        .unwrap();
        std::thread::sleep(Duration::from_millis(50));
        stop_group(pid, Duration::from_secs(1)).unwrap();
        let exit_stop = rx_stop.recv_timeout(Duration::from_secs(3)).unwrap();
        assert_eq!(status_after_exit(exit_stop, true), ProcessStatus::Stopped);
        assert_eq!(
            status_after_exit(Exit::Signal(15), false),
            ProcessStatus::Failed { code: None }
        );
    }

    #[test]
    fn per_process_filtering_cwd_and_readiness() {
        let p1 = dummy_process("api", true, None);
        let p2 = dummy_process("seed", false, Some("scripts"));
        let p3 = dummy_process("web", true, Some("/tmp/web"));
        let project = dummy_project("/home/user/proj", vec![p1, p2, p3]);

        let to_start: Vec<&str> = processes_to_start(&project)
            .iter()
            .map(|p| p.id.as_str())
            .collect();
        assert_eq!(to_start, vec!["api", "web"]);

        assert_eq!(
            resolve_cwd(&project, &project.processes[0]),
            PathBuf::from("/home/user/proj")
        );
        assert_eq!(
            resolve_cwd(&project, &project.processes[1]),
            PathBuf::from("/home/user/proj/scripts")
        );
        assert_eq!(
            resolve_cwd(&project, &project.processes[2]),
            PathBuf::from("/tmp/web")
        );

        assert!(!is_ready(
            &[4000, 5173],
            &[],
            Duration::from_secs(10),
            |p| p == 4000
        ));
        assert!(is_ready(&[4000, 5173], &[], Duration::ZERO, |_| true));
        assert!(!is_ready(
            &[],
            &[],
            STARTUP_GRACE - Duration::from_millis(1),
            |_| false
        ));
        assert!(is_ready(&[], &[5173], Duration::ZERO, |_| false));
        assert!(is_ready(&[], &[], STARTUP_GRACE, |_| false));
    }
}
