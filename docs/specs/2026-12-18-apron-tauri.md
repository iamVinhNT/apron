# Spec: Apron desktop (Rust + Tauri 2 + Leptos)
Doc: APRON-SPEC-001    Version: v4    Updated: 2026-12-18 09:20
Status: approved    Type: spec    Owner: Claude (lead)    Approved by: người dùng, 2026-12-18

Thiết kế nguồn: `docs/specs/2026-12-18-apron-design.md` (APRON-DESIGN-001, approved). Spec này không nhắc lại thiết kế; khi hai file vênh nhau, thiết kế thắng và spec phải được sửa.

## Problem
Bản Python `apron.py` chạy được nhưng là trang web: danh sách dự án nằm cứng trong code, log không màu, không báo khi process chết, không biết process nào chiếm cổng. Người dùng cần một app desktop mở bằng một click để quản lý các dự án dev local, mỗi dự án nhiều process.

## Outcomes
- Thêm, sửa, xóa dự án và process ngay trong app.
- Chạy, dừng, chạy lại theo dự án hoặc từng process; mở web; xem log có màu.
- Thấy ngay process chết hoặc cổng bị chiếm, và thay đổi đó sáng lên cho tới khi được xem.
- App sống ở khay hệ thống; cài bằng gói `.deb`.

## Non-goals
Windows, macOS; tự restart khi crash; thứ tự phụ thuộc giữa dự án; Docker; auto-update, ký gói, AppImage; đo CPU/RAM; tự chạy khi đăng nhập.

## Constraints
- Rust stable 1.96, Tauri 2, Leptos CSR build bằng `trunk`, target `wasm32-unknown-unknown`.
- Linux GNOME (Wayland), khay qua extension `ubuntu-appindicators`.
- Lệnh dự án chạy với PATH của login shell, kể cả khi mở app từ icon.
- Không ghi gì vào repo dự án. Cấu hình `~/.config/apron/projects.json`, trạng thái `~/.config/apron/state.json`.

## Commands
```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
trunk build --release                     # trong ui/
cargo tauri dev                           # chạy thử
cargo tauri build --bundles deb           # đóng gói
scripts/verify.sh fast|changed|full       # fast: fmt+clippy; changed: + test; full: + trunk build + tauri build
```

## Touch points
- `Cargo.toml` (workspace), `crates/shared/` (kiểu dữ liệu dùng chung UI và backend).
- `src-tauri/`: `config`, `runner`, `logs`, `ports`, `shell_env`, `commands`, `tray`; `capabilities/`, `tauri.conf.json`.
- `ui/`: Leptos (sidebar, thẻ lên máy bay, bảng process, log viewer, form dự án).
- `scripts/verify.sh`. Test: unit test cạnh module, test tích hợp ở `src-tauri/tests/`.

## Code style
```rust
// Every process gets its own group so Stop can kill npm, vite and node together.
let child = Command::new("bash")
    .arg("-c").arg(&process.command)
    .current_dir(&cwd)
    .env("PATH", &login_path)
    .envs(&process.env)
    .process_group(0)
    .stdout(Stdio::piped()).stderr(Stdio::piped())
    .spawn()?;
```
Lỗi trả về UI là `Result<T, String>` có thông điệp đọc được; không `unwrap()` ngoài test.

## Testing strategy
- Unit test cho `config` (seed, file hỏng, kiểm tra hợp lệ), `logs` (ring buffer), `ports` (bắt cổng từ log), máy trạng thái của `runner`.
- Test tích hợp `runner` với lệnh thật vô hại (`sh -c 'sleep 300 & sleep 300'`, `exit 0`, `exit 3`) và cổng ngẫu nhiên.
- UI: kiểm tra trên app thật bằng `cargo tauri dev`, chụp màn hình, review UI bằng `impeccable` critique/audit rồi `ui-ux-checklist`.

## Boundaries
- Always: chạy `scripts/verify.sh` trước khi báo xong; giữ mọi AC có bằng chứng.
- Ask first: `sudo dpkg -i`; xóa `apron.py`; đổi quyền hiển thị repo GitHub; force-push.
- Được phép (người dùng đồng ý 2026-12-18): cài `tauri-cli`, `trunk`, target wasm32; commit và push lên repo public `apron` trên GitHub.
- Never: sửa file trong 3 repo dự án; nhận chuỗi lệnh shell từ UI; đưa nội dung direction contract vào code giao cho trình duyệt.

## Acceptance criteria
- AC1: Lần đầu chạy, app tạo `projects.json` với 3 dự án mẫu đúng như thiết kế (english-study: `api` 4310 + `web` 5373; kube-dojo và net-dojo: 1 process `dev`). File hỏng hoặc sai schema thì app vẫn mở, hiện lỗi kèm đường dẫn file, không ghi đè file. — verify: `cargo test -p apron config::`
- AC2: Lưu dự án bị từ chối và báo lỗi tại trường khi: thư mục không tồn tại, tên trùng, không có process, cổng ngoài 1–65535. Cổng trùng với dự án khác hiện cảnh báo nhưng vẫn cho lưu. — verify: `cargo test -p apron config::validate`
- AC3: Thêm dự án: chọn thư mục bằng hộp thoại; nếu có `package.json` thì liệt kê script để tick thành process. — verify: thêm thư mục thử có `package.json` trên app thật
- AC4: Chạy dự án spawn mọi process có `start_with_project = true`, mỗi process một process group, với cwd, env và PATH login shell. Trạng thái Đang khởi động → Đang chạy theo quy tắc trong thiết kế. — verify: `cargo test -p apron runner::start`; mở app từ icon, chạy english-study, web 5373 trả 200
- AC5: Dừng gửi SIGTERM cả group, sau 8 s còn sống thì SIGKILL; không còn process nào của group và cổng được giải phóng trong 10 s; trạng thái về Đã dừng, không báo lỗi. — verify: `cargo test -p apron runner::stop_kills_group`; `ss -ltn` sau khi dừng cả 3 dự án
- AC6: Thoát mã 0 → Hoàn tất. Thoát mã khác 0 không do người dùng → Lỗi kèm mã thoát, giữ log cuối, bắn một thông báo desktop, dòng sáng `#ffb000` tới khi mở dự án đó. — verify: `cargo test -p apron runner::exit_states`; dự án thử có process `exit 3`
- AC7: Cổng của dự án đang dừng được kiểm tra mỗi 2 s; bị process ngoài chiếm thì hiện Cổng bị chiếm kèm PID và tên, dòng sáng `#ffb000`, không thông báo desktop. Bấm Chạy khi cổng bị chiếm thì hỏi có dừng process ngoài không; hủy thì không làm gì. — verify: `python3 -m http.server 5273` rồi quan sát net-dojo
- AC8: Chạy/dừng/chạy lại từng process độc lập; process có `start_with_project = false` không chạy khi chạy cả dự án. — verify: `cargo test -p apron runner::per_process`; quan sát trên app
- AC9: Log stream qua Tauri Channel, tối đa 5000 dòng mỗi process, hiện màu ANSI, tab Tất cả | từng process, tìm kiếm, lọc chỉ lỗi, tự dừng cuộn khi cuộn lên, copy, xóa. — verify: `cargo test -p apron logs::`; quan sát với kube-dojo
- AC10: Process không khai báo cổng thì cổng bắt từ log (`http://127.0.0.1:NNNN`, `localhost:NNNN`) hiện trên bảng. — verify: `cargo test -p apron ports::from_log`
- AC11: Sửa dự án đang chạy thì lưu được và hiện nhắc "chạy lại để áp dụng". Xóa dự án đang chạy bị chặn; xóa dự án đã dừng phải xác nhận. — verify: quan sát trên app
- AC12: Đóng cửa sổ thì ẩn xuống khay, process vẫn chạy; menu khay mở cửa sổ, chạy/dừng từng dự án, chạy/dừng tất cả, thoát. Thoát dừng mọi process rồi mới thoát. Không tạo được khay thì đóng cửa sổ là thoát. — verify: thao tác khay; sau Thoát `ss -ltn` không còn 4000/4100/4310/5173/5273/5373
- AC13: Chỉ một instance; mở lần hai focus cửa sổ đang có. — verify: bấm icon hai lần
- AC14: Apron bị kill đột ngột thì lần mở sau nhận lại group còn sống từ `state.json`, hiện Đang chạy kèm "từ phiên trước, không có log", và Dừng được. — verify: `kill -9` Apron khi đang chạy net-dojo, mở lại, bấm Dừng
- AC15: Mở web mở `web_url` (hoặc cổng mặc định) bằng trình duyệt; Mở thư mục mở cwd bằng file manager. — verify: quan sát
- AC16: Lệnh Tauri chỉ nhận id dự án/process; id lạ trả lỗi. Capabilities chỉ cấp quyền cần dùng; CSP không cho nguồn remote. — verify: `cargo test -p apron commands::unknown_id`; review security đọc `capabilities/` và `tauri.conf.json`
- AC17: Giao diện khớp bản vẽ đã chọn (`docs/design/gate-sketch.html`): bố cục sidebar + thẻ lên máy bay + bảng process + log; `#ffb000` chỉ dùng cho thay đổi chưa xem; không có nền zinc + nút xanh `#3b82f6`. DESIGN.md được viết khi xong. — verify: `impeccable critique`, `impeccable audit`, `impeccable detect` trên UI
- AC18: Mọi nút chỉ có icon nhưng có tooltip và `aria-label`, dùng được bằng bàn phím, focus nhìn thấy được; trạng thái có icon + chữ; tương phản WCAG AA. — verify: pass `ui-ux-checklist`
- AC19: `cargo tauri build --bundles deb` tạo gói `.deb`; cài xong có icon "Apron" trong menu ứng dụng; mở từ icon vẫn tìm thấy `node`. — verify: build, `sudo dpkg -i` (người dùng đồng ý), mở từ menu và chạy english-study
- AC20: Không thay đổi: `git status` sạch ở 3 repo dự án; `apron.py` vẫn chạy được tới khi người dùng đồng ý xóa. — verify: `git status` ở 3 repo; chạy `apron.py`

## Open questions
None.

## Decisions
- 2026-12-18 — Mỗi dự án nhiều process (B) — english-study cần api + web riêng.
- 2026-12-18 — Bố cục danh sách + chi tiết (C).
- 2026-12-18 — UI bằng Leptos — người dùng muốn cả app viết bằng Rust.
- 2026-12-18 — Thế giới hình ảnh "thẻ lên máy bay + bảng cửa ra" — người dùng chọn sau 3 vòng impeccable.
- 2026-12-18 — Đổi tên devdash thành Apron.
- 2026-12-18 — Spec chuyển sang dạng đầy đủ vì công việc lớn (3 khối: backend, UI, đóng gói).
- 2026-12-18 — Q1: code ở repo public `apron` trên GitHub. Q2: cho cài `tauri-cli`, `trunk`, target wasm32.
