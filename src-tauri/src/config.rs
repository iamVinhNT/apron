//! Read, write and validate `~/.config/apron/projects.json`; seed it on first run.
//!
//! Owner: T2. `state.json` belongs to `orphans`, not to this module.

use apron_shared::{FieldError, Process, Project, SaveResult, ScriptEntry};
use std::collections::{BTreeMap, HashSet};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

/// `$XDG_CONFIG_HOME/apron`, else `$HOME/.config/apron`.
pub fn config_dir() -> Result<PathBuf, String> {
    if let Some(dir) = std::env::var_os("XDG_CONFIG_HOME").filter(|d| !d.is_empty()) {
        return Ok(PathBuf::from(dir).join("apron"));
    }
    let home = std::env::var_os("HOME").ok_or("HOME is not set")?;
    Ok(PathBuf::from(home).join(".config").join("apron"))
}

/// Reads `path`. A missing file is created from [`seed`]; a broken file is left
/// untouched and the error names the path.
pub fn load_or_seed(path: &Path, home: &Path) -> Result<Vec<Project>, String> {
    match std::fs::read_to_string(path) {
        Ok(contents) => serde_json::from_str::<Vec<Project>>(&contents)
            .map_err(|e| format!("File cấu hình không hợp lệ {}: {e}", path.display())),
        Err(e) if e.kind() == ErrorKind::NotFound => {
            let projects = seed(home);
            save(path, &projects)?;
            Ok(projects)
        }
        Err(e) => Err(format!(
            "Không thể đọc file cấu hình {}: {e}",
            path.display()
        )),
    }
}

/// The three sample projects from the design, rooted under `home/DEV`.
pub fn seed(home: &Path) -> Vec<Project> {
    let dev = home.join("DEV");
    vec![
        Project {
            id: "english-study".into(),
            name: "english-study".into(),
            root_dir: dev.join("english-study").to_string_lossy().into_owned(),
            color: "#7aa2f7".into(),
            web_url: None,
            processes: vec![
                sample_process("api", "npm run dev:server", vec![4310]),
                sample_process(
                    "web",
                    "npm run dev:web -- --port 5373 --strictPort",
                    vec![5373],
                ),
            ],
        },
        Project {
            id: "kube-dojo".into(),
            name: "kube-dojo".into(),
            root_dir: dev.join("kube-dojo").to_string_lossy().into_owned(),
            color: "#73daca".into(),
            web_url: None,
            processes: vec![sample_process("dev", "npm run dev", vec![4000, 5173])],
        },
        Project {
            id: "net-dojo".into(),
            name: "net-dojo".into(),
            root_dir: dev.join("net-dojo").to_string_lossy().into_owned(),
            color: "#bb9af7".into(),
            web_url: None,
            processes: vec![sample_process("dev", "npm run dev", vec![4100, 5273])],
        },
    ]
}

fn sample_process(name: &str, command: &str, ports: Vec<u16>) -> Process {
    Process {
        id: name.into(),
        name: name.into(),
        command: command.into(),
        cwd: None,
        ports,
        env: BTreeMap::new(),
        start_with_project: true,
    }
}

/// Writes atomically (temp file, then rename), creating the parent directory.
pub fn save(path: &Path, projects: &[Project]) -> Result<(), String> {
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("Không thể tạo thư mục {}: {e}", parent.display()))?;
    }

    let json = serde_json::to_string_pretty(projects)
        .map_err(|e| format!("Không thể tuần tự hóa cấu hình {}: {e}", path.display()))?;

    let mut tmp = path.as_os_str().to_os_string();
    tmp.push(".tmp");
    let tmp_path = PathBuf::from(tmp);

    std::fs::write(&tmp_path, json)
        .map_err(|e| format!("Không thể ghi file tạm {}: {e}", tmp_path.display()))?;

    if let Err(e) = std::fs::rename(&tmp_path, path) {
        let _ = std::fs::remove_file(&tmp_path);
        return Err(format!(
            "Không thể lưu file cấu hình {}: {e}",
            path.display()
        ));
    }

    Ok(())
}

/// Checks `project` against the others (the list without `project` itself).
/// Errors: missing directory, duplicate name, no process, port outside 1–65535.
/// Warnings: a port also declared by another project.
pub fn validate(project: &Project, others: &[Project]) -> SaveResult {
    let mut result = SaveResult::default();

    let root = project.root_dir.trim();
    if root.is_empty() || !Path::new(root).is_dir() {
        result.errors.push(FieldError {
            field: "root_dir".into(),
            message: "Thư mục không tồn tại".into(),
        });
    }

    let name_norm = project.name.trim().to_lowercase();
    if name_norm.is_empty() {
        result.errors.push(FieldError {
            field: "name".into(),
            message: "Tên dự án không được để trống".into(),
        });
    } else if others
        .iter()
        .any(|o| o.name.trim().to_lowercase() == name_norm)
    {
        result.errors.push(FieldError {
            field: "name".into(),
            message: "Tên dự án đã tồn tại".into(),
        });
    }

    if project.processes.is_empty() {
        result.errors.push(FieldError {
            field: "processes".into(),
            message: "Dự án phải có ít nhất một process".into(),
        });
    }

    let mut seen_proc_names = HashSet::new();
    let mut warned_ports = HashSet::new();

    for (i, proc) in project.processes.iter().enumerate() {
        let proc_name_norm = proc.name.trim().to_lowercase();
        if proc_name_norm.is_empty() {
            result.errors.push(FieldError {
                field: format!("processes[{i}].name"),
                message: "Tên process không được để trống".into(),
            });
        } else if !seen_proc_names.insert(proc_name_norm) {
            result.errors.push(FieldError {
                field: format!("processes[{i}].name"),
                message: "Tên process bị trùng trong dự án".into(),
            });
        }

        if proc.command.trim().is_empty() {
            result.errors.push(FieldError {
                field: format!("processes[{i}].command"),
                message: "Lệnh không được để trống".into(),
            });
        }

        if proc.ports.contains(&0) {
            result.errors.push(FieldError {
                field: format!("processes[{i}].ports"),
                message: "Cổng phải nằm trong khoảng 1–65535".into(),
            });
        }

        for &port in &proc.ports {
            if port == 0 {
                continue;
            }
            for other in others {
                if other.processes.iter().any(|op| op.ports.contains(&port))
                    && warned_ports.insert((port, other.id.clone()))
                {
                    result.warnings.push(format!(
                        "Cổng {port} cũng đang được khai báo ở dự án {}",
                        other.name
                    ));
                }
            }
        }
    }

    result
}

/// Scripts from `dir/package.json`, each run as `npm run <name>`.
/// A directory without `package.json` gives an empty list.
pub fn package_scripts(dir: &Path) -> Result<Vec<ScriptEntry>, String> {
    let pkg_path = dir.join("package.json");
    let contents = match std::fs::read_to_string(&pkg_path) {
        Ok(c) => c,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(format!("Không thể đọc {}: {e}", pkg_path.display())),
    };

    let value: serde_json::Value = serde_json::from_str(&contents)
        .map_err(|e| format!("File package.json không hợp lệ {}: {e}", pkg_path.display()))?;

    let Some(scripts) = value.get("scripts").and_then(|s| s.as_object()) else {
        return Ok(Vec::new());
    };

    let entries = scripts
        .iter()
        .filter_map(|(name, body)| {
            if !is_safe_script_name(name) {
                return None;
            }
            body.as_str().map(|b| ScriptEntry {
                name: name.clone(),
                body: b.to_string(),
                command: format!("npm run {name}"),
            })
        })
        .collect();

    Ok(entries)
}

fn is_safe_script_name(name: &str) -> bool {
    !name.is_empty()
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b':' | b'_' | b'.' | b'-'))
}

#[cfg(test)]
mod test_support {
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64, Ordering};

    static NEXT_ID: AtomicU64 = AtomicU64::new(0);

    pub struct TempDir {
        pub path: PathBuf,
    }

    impl TempDir {
        pub fn new(label: &str) -> Self {
            let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir()
                .join(format!("apron-config-{label}-{}-{id}", std::process::id()));
            std::fs::create_dir_all(&path).unwrap();
            Self { path }
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.path);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::test_support::TempDir;
    use super::*;

    #[test]
    fn seed_matches_design() {
        let home = Path::new("/home/tester");
        let projects = seed(home);
        assert_eq!(projects.len(), 3);

        let colors: HashSet<&str> = projects.iter().map(|p| p.color.as_str()).collect();
        assert_eq!(colors.len(), 3);
        for p in &projects {
            assert_ne!(p.color.to_lowercase(), "#ffb000");
            assert!(p.color.starts_with('#'));
            assert_eq!(p.id, p.name);
            assert_eq!(p.web_url, None);
            assert_eq!(p.root_dir, home.join("DEV").join(&p.name).to_string_lossy());
            for proc in &p.processes {
                assert_eq!(proc.id, proc.name);
                assert!(proc.start_with_project);
                assert_eq!(proc.cwd, None);
                assert!(proc.env.is_empty());
            }
        }

        assert_eq!(projects[0].name, "english-study");
        assert_eq!(projects[0].processes.len(), 2);
        assert_eq!(projects[0].processes[0].name, "api");
        assert_eq!(projects[0].processes[0].command, "npm run dev:server");
        assert_eq!(projects[0].processes[0].ports, vec![4310]);
        assert_eq!(projects[0].processes[1].name, "web");
        assert_eq!(
            projects[0].processes[1].command,
            "npm run dev:web -- --port 5373 --strictPort"
        );
        assert_eq!(projects[0].processes[1].ports, vec![5373]);

        assert_eq!(projects[1].name, "kube-dojo");
        assert_eq!(projects[1].processes.len(), 1);
        assert_eq!(projects[1].processes[0].name, "dev");
        assert_eq!(projects[1].processes[0].command, "npm run dev");
        assert_eq!(projects[1].processes[0].ports, vec![4000, 5173]);

        assert_eq!(projects[2].name, "net-dojo");
        assert_eq!(projects[2].processes.len(), 1);
        assert_eq!(projects[2].processes[0].name, "dev");
        assert_eq!(projects[2].processes[0].command, "npm run dev");
        assert_eq!(projects[2].processes[0].ports, vec![4100, 5273]);
    }

    #[test]
    fn load_or_seed_creates_file_on_first_run() {
        let dir = TempDir::new("seed");
        let cfg_path = dir.path.join("nested").join("projects.json");
        let home = Path::new("/home/tester");

        assert!(!cfg_path.exists());
        let seeded = load_or_seed(&cfg_path, home).unwrap();
        assert!(cfg_path.exists());
        assert_eq!(seeded, seed(home));

        let loaded = load_or_seed(&cfg_path, home).unwrap();
        assert_eq!(loaded, seeded);
    }

    #[test]
    fn load_or_seed_broken_file_kept_unchanged() {
        let dir = TempDir::new("broken");
        let cfg_path = dir.path.join("projects.json");
        let broken_bytes = b"{ not valid json !!!";
        std::fs::write(&cfg_path, broken_bytes).unwrap();

        let err = load_or_seed(&cfg_path, Path::new("/home/tester")).unwrap_err();
        assert!(
            err.contains(&cfg_path.to_string_lossy().into_owned()),
            "expected error to contain path, got: {err}"
        );
        assert_eq!(std::fs::read(&cfg_path).unwrap(), broken_bytes);

        let wrong_schema = br#"{"unexpected": true}"#;
        std::fs::write(&cfg_path, wrong_schema).unwrap();
        let err = load_or_seed(&cfg_path, Path::new("/home/tester")).unwrap_err();
        assert!(err.contains(&cfg_path.to_string_lossy().into_owned()));
        assert_eq!(std::fs::read(&cfg_path).unwrap(), wrong_schema);
    }

    #[test]
    fn save_writes_pretty_json_atomically() {
        let dir = TempDir::new("save");
        let cfg_path = dir.path.join("sub").join("projects.json");
        let projects = seed(Path::new("/home/tester"));

        save(&cfg_path, &projects).unwrap();

        let raw = std::fs::read_to_string(&cfg_path).unwrap();
        assert!(raw.contains('\n'));
        let parsed: Vec<Project> = serde_json::from_str(&raw).unwrap();
        assert_eq!(parsed, projects);

        let mut tmp = cfg_path.as_os_str().to_os_string();
        tmp.push(".tmp");
        assert!(!PathBuf::from(tmp).exists());
    }

    #[test]
    fn package_scripts_without_package_json() {
        let dir = TempDir::new("no-pkg");
        let scripts = package_scripts(&dir.path).unwrap();
        assert!(scripts.is_empty());
    }

    #[test]
    fn package_scripts_reads_valid_package_json() {
        let dir = TempDir::new("with-pkg");
        std::fs::write(
            dir.path.join("package.json"),
            r#"{"name":"demo","scripts":{"dev":"vite","build":"vite build"}}"#,
        )
        .unwrap();

        let scripts = package_scripts(&dir.path).unwrap();
        assert_eq!(
            scripts,
            vec![
                ScriptEntry {
                    name: "build".into(),
                    body: "vite build".into(),
                    command: "npm run build".into(),
                },
                ScriptEntry {
                    name: "dev".into(),
                    body: "vite".into(),
                    command: "npm run dev".into(),
                },
            ]
        );
    }

    #[test]
    fn package_scripts_broken_json_returns_error_with_path() {
        let dir = TempDir::new("bad-pkg");
        let pkg_path = dir.path.join("package.json");
        std::fs::write(&pkg_path, b"{ broken").unwrap();

        let err = package_scripts(&dir.path).unwrap_err();
        assert!(err.contains(&pkg_path.to_string_lossy().into_owned()));
    }

    #[test]
    fn package_scripts_filters_unsafe_names() {
        let dir = TempDir::new("unsafe-pkg");
        std::fs::write(
            dir.path.join("package.json"),
            r#"{"name":"demo","scripts":{"dev:server":"node a.js","test_1.0-rc":"vitest","bad; rm -rf /":"echo 1","with space":"echo 2","$(whoami)":"echo 3","":"echo 4"}}"#,
        )
        .unwrap();

        let scripts = package_scripts(&dir.path).unwrap();
        let names: Vec<&str> = scripts.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names, vec!["dev:server", "test_1.0-rc"]);
    }
}

#[cfg(test)]
mod validate {
    use super::test_support::TempDir;
    use super::*;

    fn sample_valid(root: &Path) -> Project {
        Project {
            id: "demo".into(),
            name: "demo".into(),
            root_dir: root.to_string_lossy().into_owned(),
            color: "#7aa2f7".into(),
            web_url: None,
            processes: vec![Process {
                id: "dev".into(),
                name: "dev".into(),
                command: "npm run dev".into(),
                cwd: None,
                ports: vec![3000],
                env: BTreeMap::new(),
                start_with_project: true,
            }],
        }
    }

    #[test]
    fn valid_project_has_no_errors_or_warnings() {
        let dir = TempDir::new("val-ok");
        let proj = sample_valid(&dir.path);
        let res = validate(&proj, &[]);
        assert!(res.errors.is_empty());
        assert!(res.warnings.is_empty());
    }

    #[test]
    fn missing_root_dir() {
        let dir = TempDir::new("val-root");
        let mut proj = sample_valid(&dir.path);
        proj.root_dir = dir
            .path
            .join("does-not-exist")
            .to_string_lossy()
            .into_owned();

        let res = validate(&proj, &[]);
        assert_eq!(res.errors.len(), 1);
        assert_eq!(res.errors[0].field, "root_dir");
    }

    #[test]
    fn empty_project_name() {
        let dir = TempDir::new("val-empty-name");
        let mut proj = sample_valid(&dir.path);
        proj.name = "   ".into();

        let res = validate(&proj, &[]);
        assert_eq!(res.errors.len(), 1);
        assert_eq!(res.errors[0].field, "name");
    }

    #[test]
    fn duplicate_project_name_case_insensitive() {
        let dir = TempDir::new("val-dup-name");
        let proj = sample_valid(&dir.path);
        let mut other = sample_valid(&dir.path);
        other.id = "other".into();
        other.name = "  DEMO ".into();
        other.processes[0].ports = vec![3001];

        let res = validate(&proj, &[other]);
        assert_eq!(res.errors.len(), 1);
        assert_eq!(res.errors[0].field, "name");
    }

    #[test]
    fn no_processes() {
        let dir = TempDir::new("val-no-proc");
        let mut proj = sample_valid(&dir.path);
        proj.processes.clear();

        let res = validate(&proj, &[]);
        assert_eq!(res.errors.len(), 1);
        assert_eq!(res.errors[0].field, "processes");
    }

    #[test]
    fn port_zero_is_invalid() {
        let dir = TempDir::new("val-port-zero");
        let mut proj = sample_valid(&dir.path);
        proj.processes[0].ports = vec![0];

        let res = validate(&proj, &[]);
        assert_eq!(res.errors.len(), 1);
        assert_eq!(res.errors[0].field, "processes[0].ports");
    }

    #[test]
    fn empty_process_name() {
        let dir = TempDir::new("val-proc-name");
        let mut proj = sample_valid(&dir.path);
        proj.processes[0].name = " ".into();

        let res = validate(&proj, &[]);
        assert_eq!(res.errors.len(), 1);
        assert_eq!(res.errors[0].field, "processes[0].name");
    }

    #[test]
    fn empty_process_command() {
        let dir = TempDir::new("val-proc-cmd");
        let mut proj = sample_valid(&dir.path);
        proj.processes[0].command = "".into();

        let res = validate(&proj, &[]);
        assert_eq!(res.errors.len(), 1);
        assert_eq!(res.errors[0].field, "processes[0].command");
    }

    #[test]
    fn duplicate_process_name_within_project() {
        let dir = TempDir::new("val-dup-proc");
        let mut proj = sample_valid(&dir.path);
        let mut second = proj.processes[0].clone();
        second.id = "dev2".into();
        second.name = " DEV ".into();
        second.ports = vec![3001];
        proj.processes.push(second);

        let res = validate(&proj, &[]);
        assert_eq!(res.errors.len(), 1);
        assert_eq!(res.errors[0].field, "processes[1].name");
    }

    #[test]
    fn duplicate_port_across_projects_warns_only() {
        let dir = TempDir::new("val-warn-port");
        let proj = sample_valid(&dir.path);
        let mut other = sample_valid(&dir.path);
        other.id = "net-dojo".into();
        other.name = "net-dojo".into();

        let res = validate(&proj, &[other]);
        assert!(res.errors.is_empty());
        assert_eq!(res.warnings.len(), 1);
        assert!(res.warnings[0].contains("3000"));
        assert!(res.warnings[0].contains("net-dojo"));
    }
}
