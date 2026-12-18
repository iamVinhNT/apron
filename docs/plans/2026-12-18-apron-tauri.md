# Plan: Apron desktop (Rust + Tauri 2 + Leptos)
Doc: APRON-PLAN-001    Version: v2    Updated: 2026-12-18 09:28
Spec: docs/specs/2026-12-18-apron-tauri.md (APRON-SPEC-001 v4)    Status: superseded    Type: plan
Design: docs/specs/2026-12-18-apron-design.md (APRON-DESIGN-001, approved)
Review round: 0
Superseded by: docs/plans/2026-12-18-apron-mvp-orca.md (APRON-PLAN-002)

## Overview
Xây Apron theo spec đã duyệt, gồm 3 khối: backend Rust (cấu hình, chạy process, log, cổng), UI Leptos theo bản vẽ `docs/design/gate-sketch.html`, và đóng gói `.deb`. Thứ tự: dựng khung và hợp đồng kiểu dữ liệu trước, rồi làm các module độc lập song song, sau đó nối lại, cuối cùng hoàn thiện UI, đóng gói và review.

## Architecture decisions
- Cargo workspace 3 crate: `crates/shared` (kiểu dữ liệu và payload sự kiện, dùng chung), `src-tauri` (crate `apron`, backend), `ui` (Leptos CSR, build bằng `trunk`). Lý do: UI và backend dùng chung struct, đổi một chỗ là cả hai biên dịch lại.
- Hợp đồng chung chốt ở Task 1 và không đổi trong wave 1: `Project`, `Process`, `ProcessState`, `ProcessStatus`, `LogLine`, `AppEvent`; chữ ký các lệnh Tauri; hàm `ports::is_listening(u16) -> bool`.
- Backend giữ trạng thái trong một `AppState` (Mutex) duy nhất; UI nhận cập nhật qua Tauri Channel (log) và event `apron://state` (trạng thái). UI không bao giờ gửi chuỗi lệnh shell; chỉ gửi id.
- Dừng process: `process_group(0)` khi spawn, `killpg` qua crate `nix` (SIGTERM, sau 8 s SIGKILL).
- PATH: chạy `$SHELL -ilc 'printf %s "$PATH"'` một lần lúc khởi động; lỗi thì dùng PATH hiện tại + thư mục `bin` của nvm mới nhất (như bản Python).
- Plugin Tauri chính thức: `single-instance`, `opener`, `dialog`, `notification`; tray dùng tính năng `tray-icon` của Tauri.

## Task List

### Wave 0 (tuần tự)

### Task 1: Khung workspace, hợp đồng kiểu dữ liệu, verify.sh
Type: implement    Size: M
Covers: AC16 (một phần: capabilities, CSP)
Description: Tạo workspace 3 crate. `shared` có đủ kiểu của hợp đồng chung. `src-tauri` mở được cửa sổ, đăng ký 4 plugin, có lệnh `ping`, capabilities tối thiểu, CSP không nguồn remote. `ui` là Leptos CSR gọi `ping` và hiện kết quả. Thêm `scripts/verify.sh fast|changed|full`.
Acceptance: - [ ] `cargo tauri dev` mở cửa sổ hiện kết quả `ping` - [ ] `scripts/verify.sh fast` và `full` chạy qua - [ ] hợp đồng chung có trong `crates/shared/src/lib.rs`
Verify: - [ ] `scripts/verify.sh full` - [ ] chụp màn hình cửa sổ
Depends on: none
Write scope (sole owner): `Cargo.toml`, `crates/shared/`, `src-tauri/` (khung), `ui/` (khung), `scripts/verify.sh`    Off limits: `docs/specs/`
Shared interface/resource: hợp đồng chung (do task này định nghĩa)
Status: todo

### Checkpoint: sau wave 0
- [ ] Khung build được; hợp đồng chung đã chốt

### Wave 1 (song song được: phạm vi ghi tách rời)

### Task 2: Module cấu hình
Type: implement    Size: S
Covers: AC1, AC2
Description: `config.rs`: đọc/ghi `~/.config/apron/projects.json` và `state.json` (đường dẫn truyền vào để test được), tạo dữ liệu mẫu lần đầu, kiểm tra hợp lệ (thư mục, tên trùng, có process, cổng 1–65535), cảnh báo cổng trùng giữa dự án. File hỏng thì trả lỗi kèm đường dẫn, không ghi đè.
Acceptance: - [ ] dữ liệu mẫu đúng thiết kế - [ ] file hỏng/sai schema trả lỗi, file giữ nguyên - [ ] mỗi luật kiểm tra có test
Verify: - [ ] `cargo test -p apron config::`
Depends on: 1
Write scope (sole owner): `src-tauri/src/config.rs`    Off limits: `crates/shared/`
Status: todo

### Task 3: Module chạy process
Type: implement    Size: M
Covers: AC4, AC5, AC6, AC8
Description: `shell_env.rs` (PATH login shell) và `runner.rs`: spawn mỗi process một group với cwd/env/PATH; máy trạng thái Đã dừng → Đang khởi động → Đang chạy / Hoàn tất / Lỗi theo thiết kế; dừng SIGTERM rồi SIGKILL sau 8 s; phân biệt dừng do người dùng; chạy/dừng từng process; bỏ qua `start_with_project = false` khi chạy cả dự án. Đẩy dòng log ra qua callback (Task 6 nối vào Channel).
Acceptance: - [ ] `sh -c 'sleep 300 & sleep 300'` bị dừng sạch trong 10 s - [ ] exit 0 → Hoàn tất, exit 3 → Lỗi(3), người dùng dừng → Đã dừng - [ ] process không chạy cùng dự án bị bỏ qua
Verify: - [ ] `cargo test -p apron runner::`
Depends on: 1
Write scope (sole owner): `src-tauri/src/runner.rs`, `src-tauri/src/shell_env.rs`, `src-tauri/tests/runner.rs`    Off limits: `crates/shared/`
Shared interface/resource: dùng `ports::is_listening` (stub từ Task 1, Task 4 cài đặt)
Status: todo

### Task 4: Module log và cổng
Type: implement    Size: S
Covers: AC7 (backend), AC9 (backend), AC10
Description: `logs.rs`: ring buffer 5000 dòng mỗi process, giữ nguyên mã ANSI. `ports.rs`: `is_listening`, tìm PID và tên process đang chiếm cổng (đọc `/proc/net/tcp*` và `/proc/*/fd`), bắt cổng từ dòng log (`http://127.0.0.1:NNNN`, `localhost:NNNN`).
Acceptance: - [ ] buffer không vượt 5000 dòng - [ ] tìm đúng PID của `python3 -m http.server` trên cổng ngẫu nhiên - [ ] bắt cổng từ log Vite và log api mẫu
Verify: - [ ] `cargo test -p apron logs:: ports::`
Depends on: 1
Write scope (sole owner): `src-tauri/src/logs.rs`, `src-tauri/src/ports.rs`    Off limits: `crates/shared/`
Status: todo

### Task 5: Giao diện tĩnh theo bản vẽ
Type: implement    Size: L
Covers: AC17, AC18 (phần dựng)
Description: Dựng UI Leptos từ `docs/design/gate-sketch.html` với dữ liệu giả từ `shared`: sidebar, thẻ lên máy bay, bảng process, log viewer (tab, tìm kiếm, lọc lỗi, tạm dừng cuộn, copy, xóa, màu ANSI), bộ icon SVG có tooltip và `aria-label`, focus, phím tắt. Token màu theo thiết kế; `#ffb000` chỉ cho thay đổi chưa xem. Đọc `reference/craft-floor.md` của impeccable trước khi dựng.
Acceptance: - [ ] khớp bố cục và màu của bản vẽ ở 1440×900 và cửa sổ hẹp 1024×700 - [ ] mọi nút dùng được bằng bàn phím, có tooltip và nhãn - [ ] log viewer chạy với 5000 dòng giả không giật
Verify: - [ ] `trunk build --release` - [ ] chụp màn hình so với bản vẽ
Depends on: 1
Write scope (sole owner): `ui/`    Off limits: `src-tauri/`, `crates/shared/`
Status: todo

### Checkpoint: sau wave 1
- [ ] `scripts/verify.sh changed` qua; các module có test xanh; UI tĩnh khớp bản vẽ

### Wave 2 (tuần tự: cùng sửa `src-tauri/src/lib.rs`)

### Task 6: Nối backend với UI
Type: implement    Size: L
Covers: AC4–AC10 (đầu cuối), AC16
Description: `commands.rs` + `AppState`: lệnh theo id (chạy/dừng/chạy lại dự án và process, đọc trạng thái, mở log qua Channel); event trạng thái; theo dõi "thay đổi chưa xem" và xóa khi mở dự án; vòng kiểm tra cổng 2 s cho dự án đang dừng; hỏi dừng process ngoài khi cổng bị chiếm; thông báo desktop khi process chết. UI chuyển từ dữ liệu giả sang dữ liệu thật.
Acceptance: - [ ] chạy english-study trên app thật, web 5373 trả 200 - [ ] id lạ trả lỗi - [ ] `python3 -m http.server 5273` làm net-dojo sáng `#ffb000`
Verify: - [ ] `cargo test -p apron commands::` - [ ] `scripts/verify.sh changed` - [ ] quan sát trên app
Depends on: 2, 3, 4, 5
Write scope (sole owner): `src-tauri/src/commands.rs`, `src-tauri/src/lib.rs`, `src-tauri/capabilities/`, `ui/src/api.rs`, `ui/src/app.rs`
Status: todo

### Task 7: Thêm, sửa, xóa dự án
Type: implement    Size: M
Covers: AC2 (UI), AC3, AC11
Description: Form dự án: chọn thư mục (dialog), gợi ý script từ `package.json`, sửa process (tên, lệnh, cwd, cổng, env, cờ chạy cùng dự án), lỗi hiện tại trường, cảnh báo cổng trùng; sửa khi đang chạy hiện nhắc chạy lại; xóa chặn khi đang chạy và hỏi xác nhận.
Acceptance: - [ ] thêm dự án thử có `package.json` - [ ] lưu sai hiện lỗi đúng trường - [ ] xóa dự án đang chạy bị chặn
Verify: - [ ] `scripts/verify.sh changed` - [ ] quan sát trên app
Depends on: 6
Write scope (sole owner): `ui/src/form.rs`, `src-tauri/src/commands.rs` (thêm lệnh lưu/xóa)
Status: todo

### Task 8: Khay, một instance, process mồ côi, mở web/thư mục
Type: implement    Size: M
Covers: AC12, AC13, AC14, AC15
Description: `tray.rs`: menu khay, đóng cửa sổ thì ẩn (không tạo được khay thì thoát), Thoát dừng mọi process; single-instance focus cửa sổ; ghi/đọc group đang chạy ở `state.json` và nhận lại khi mở lại; mở web và thư mục bằng opener.
Acceptance: - [ ] sau Thoát không còn cổng nào của 3 dự án - [ ] mở lần hai focus cửa sổ cũ - [ ] `kill -9` Apron rồi mở lại vẫn Dừng được net-dojo
Verify: - [ ] `scripts/verify.sh changed` - [ ] làm đúng các bước trên app
Depends on: 6
Write scope (sole owner): `src-tauri/src/tray.rs`, `src-tauri/src/lib.rs`
Status: todo

### Checkpoint: sau wave 2
- [ ] `scripts/verify.sh full` qua; AC1–AC16 có bằng chứng

### Wave 3

### Task 9: Đóng gói .deb
Type: implement    Size: S
Covers: AC19
Description: Icon app, cấu hình bundle deb, tên hiển thị "Apron". Build `.deb`; người dùng cài bằng `sudo dpkg -i`; kiểm tra mở từ menu vẫn thấy `node`.
Acceptance: - [ ] có file `.deb` - [ ] cài xong có icon Apron trong menu, chạy được english-study
Verify: - [ ] `cargo tauri build --bundles deb` - [ ] người dùng cài và xác nhận
Depends on: 8
Write scope (sole owner): `src-tauri/tauri.conf.json`, `src-tauri/icons/`
Status: todo

### Task 10: Hoàn thiện giao diện và DESIGN.md
Type: review + implement    Size: M
Covers: AC17, AC18
Description: Chạy `impeccable critique`, `audit`, `detect` trên app thật; sửa các điểm chặn; viết DESIGN.md từ giao diện đã dựng (documenter của impeccable).
Acceptance: - [ ] không còn phát hiện mức chặn từ detect - [ ] DESIGN.md có ở gốc repo
Verify: - [ ] `impeccable detect --json` trên `ui/` - [ ] chụp màn hình trước/sau
Depends on: 7, 8
Write scope (sole owner): `ui/`, `DESIGN.md`
Status: todo

### Task 11: Review độc lập và nghiệm thu
Type: review    Size: M
Covers: AC1–AC20
Description: Reviewer không phải người viết, mỗi lượt một mục đích, dùng `~/.agents/briefs/review.md`: correctness (`backend-verification-review`, `frontend-verification-review`), security (`security-and-hardening`: lệnh Tauri, capabilities, chạy lệnh shell), UI (`ui-ux-checklist` là bước cuối). Tối đa 2 vòng sửa-review. Ghi kết quả từng AC vào plan. Kiểm tra AC20 (`git status` 3 repo, `apron.py`).
Acceptance: - [ ] mỗi AC có bằng chứng hoặc ghi rõ chưa đạt - [ ] receipt `verify-receipt check full`
Verify: - [ ] `~/.agents/bin/verify-receipt check full --root ~/DEV/apron`
Depends on: 9, 10
Write scope (sole owner): `docs/plans/2026-12-18-apron-tauri.md` (ghi kết quả)
Status: todo

## AC coverage
AC1 → 2 · AC2 → 2, 7 · AC3 → 7 · AC4 → 3, 6 · AC5 → 3, 6 · AC6 → 3, 6 · AC7 → 4, 6 · AC8 → 3, 6 · AC9 → 4, 5, 6 · AC10 → 4, 6 · AC11 → 7 · AC12 → 8 · AC13 → 8 · AC14 → 8 · AC15 → 8 · AC16 → 1, 6, 11 · AC17 → 5, 10 · AC18 → 5, 10, 11 · AC19 → 9 · AC20 → 11
Không có AC nào thiếu task; task nào cũng phủ ít nhất một AC.

## Cách chia việc (cần người dùng chọn)
- **A (khuyên dùng): một phiên, tôi làm tuần tự; reviewer subagent ở cuối.** Các task dính chặt vào nhau (chung hợp đồng kiểu, chung `lib.rs`), tổng khoảng một ngày làm. Một lần thử trước đây cho thấy chạy nhiều agent tốn khoảng 25 lần token và 15 lần thời gian so với một agent.
- **B: Orca workers cho wave 1.** Task 2, 3, 4, 5 chạy song song ở 4 worktree, review bằng provider khác. Nhanh hơn ở wave 1, nhưng tốn token hơn nhiều và phải gộp code.

## Risks and mitigations
| Risk | Impact | Mitigation |
|---|---|---|
| Leptos + Tauri plugin chỉ có API JS | Phải viết lớp nối | Gọi plugin từ lệnh Rust ở backend, UI chỉ gọi lệnh |
| Process con thoát khỏi group (daemon tự `setsid`) | Dừng không sạch, cổng bị giữ | Sau SIGKILL, kiểm tra cổng; còn bận thì hiện PID cho người dùng dừng |
| PATH từ login shell chậm hoặc treo | App mở chậm | Timeout 3 s, rồi dùng PATH dự phòng |
| Wayland + khay | Icon khay không hiện | Đã có `ubuntu-appindicators`; nếu lỗi, đóng cửa sổ là thoát (AC12) |
| Log rất nhiều dòng làm UI giật | Trải nghiệm kém | Ring buffer 5000 dòng, chỉ render phần nhìn thấy |

## Open questions
- Chọn A hay B ở mục "Cách chia việc". Mặc định: A. Chặn: bắt đầu Task 1.
