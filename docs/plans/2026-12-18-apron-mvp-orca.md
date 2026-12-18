# Plan: Apron MVP, chạy song song bằng Orca workers
Doc: APRON-PLAN-002    Version: v5    Updated: 2026-12-18 13:37
Spec: docs/specs/2026-12-18-apron-tauri.md (APRON-SPEC-001 v4, approved)    Status: approved    Type: plan    Approved by: người dùng, 2026-12-18 09:29
Design: docs/specs/2026-12-18-apron-design.md (APRON-DESIGN-001, approved)
Supersedes: docs/plans/2026-12-18-apron-tauri.md (APRON-PLAN-001, bản chạy một phiên)
Review round: 3 (vòng 3 do người dùng cho phép; mọi lượt review cuối đều PASS)

## Overview
Làm MVP từ khung tới gói `.deb` bằng nhiều worker chạy song song. Lead (Claude, phiên này) giữ hợp đồng chung, gộp code, nghiệm thu từng AC. Worker viết code là `antigravity` với model `gemini-4-hydrogen`, effort `medium` (người dùng chọn 2026-12-18); review do subagent `reviewer` của Claude làm (khác provider với người viết). Mỗi worker có worktree và nhánh riêng; chỉ lead gộp vào `main` và push.

Đồ thị phụ thuộc:

```
T1 (lead: khung + hợp đồng)
 ├─ T2 config ─────────┬─ T7 commands + state ─┬─ T10 nối UI ── T12 hoàn thiện UI ─┐
 ├─ T3 runner ─────────┤                       │                                   ├─ T13 review (4 lượt song song) ─ sửa ─ T14 nghiệm thu + .deb
 ├─ T4 logs + ports ───┘   T8 tray + mồ côi ───┤                                   │
 ├─ T5 UI khung ───────┬─ T9 form dự án ───────┘                                   │
 └─ T6 UI bảng + log ──┘                                         T11 đóng gói ─────┘
```

## Architecture decisions
- **Hợp đồng trước (T1, lead tự làm).** T1 tạo đủ mọi file module với chữ ký hàm, kiểu dữ liệu chung trong `crates/shared`, khai báo `mod` và đăng ký lệnh trong `src-tauri/src/lib.rs`, binding lệnh phía UI trong `ui/src/api.rs`, token màu trong `ui/style/tokens.css`. Sau T1, worker chỉ điền thân hàm trong file của mình; không ai sửa `lib.rs`, `crates/shared`, `api.rs` hay `tokens.css`. Cần đổi hợp đồng thì worker hỏi lead (`ask`), lead sửa trên `main` rồi báo mọi worker liên quan.
- Workspace 3 crate: `crates/shared`, `src-tauri` (crate `apron`), `ui` (Leptos CSR, `trunk`).
- Backend giữ một `AppState`; log đi qua Tauri Channel, trạng thái qua event `apron://state`. UI chỉ gửi id, không gửi chuỗi lệnh.
- Dừng process bằng `process_group(0)` + `killpg` (crate `nix`): SIGTERM, sau 8 s SIGKILL.
- Plugin chính thức: `single-instance`, `opener`, `dialog`, `notification`; khay dùng feature `tray-icon`.

### Hợp đồng đã chốt ở T1 (đọc code, không đọc lại ở đây)
- File hợp đồng, chỉ lead sửa: mọi `Cargo.toml`, `crates/shared/src/lib.rs`, `src-tauri/src/lib.rs`, `src-tauri/tauri.conf.json`, `src-tauri/capabilities/`, `ui/src/api.rs`, `ui/src/view.rs` (nhãn trạng thái, định dạng giờ, `act`, `confirm`), `ui/src/mock.rs` (dữ liệu giả), danh sách `mod` trong `ui/src/main.rs`, `ui/index.html`, `ui/style/tokens.css`, `scripts/verify.sh`.
- Chữ ký trong file của worker cũng là hợp đồng: worker điền thân hàm, không đổi chữ ký. Riêng `state.rs` (T7) được đổi field private tùy ý.
- `state.json` thuộc `orphans.rs` (T8); `config.rs` (T2) chỉ lo `projects.json`.
- `icons::IconName`, `Icon`, `IconButton` dùng chung cho T5, T6, T9; T5 vẽ SVG.
- Lệnh `subscribe_logs` thay kênh cũ: backend chỉ đẩy log vào một Channel tại một thời điểm.
- Mỗi dòng `state` đổi xong thì emit `apron://state` rồi gọi `tray::refresh`.
- `ui/src/main.rs` có `#![allow(dead_code)]` tới khi T10 nối xong; T10 bỏ dòng này.
- Hộp xác nhận dùng `window.confirm` (`view::confirm`); đổi sang dialog trong app nếu trông lệch.
- `trunk` chạy với `data-wasm-opt="0"` vì tải `wasm-opt` bị timeout trên máy này.

## Quy tắc cho mọi worker (chèn vào đầu mỗi worker spec)
- Đọc trước: spec `docs/specs/2026-12-18-apron-tauri.md` (các AC được giao), thiết kế `docs/specs/2026-12-18-apron-design.md`, plan này (task của mình).
- Chỉ sửa file trong "Write scope". Không sửa spec, plan, file hợp đồng, 3 repo dự án (`~/DEV/english-study`, `~/DEV/kube-dojo`, `~/DEV/net-dojo`).
- Không chạy dự án thật (cổng 4000, 4100, 4310, 5173, 5273, 5373), trừ T10. Test dùng lệnh giả (`sh -c 'sleep 300'`, `exit 3`) và cổng ngẫu nhiên.
- UI chạy thử bằng `trunk serve --port <cổng được giao>`, không dùng cổng 1420 trừ khi task ghi rõ.
- Commit trên nhánh của mình (`git commit -F`, kết thúc bằng dòng Co-Authored-By). Không push, không gộp.
- Trước khi báo xong: `scripts/verify.sh changed` qua; báo cáo gồm lệnh đã chạy, kết quả, AC nào đã có bằng chứng, việc còn dở.
- Quy tắc code: không `unwrap()` ngoài test; lỗi trả UI là `Result<T, String>` đọc được; giữ code ngắn, không thêm abstraction không ai yêu cầu.

## Task List

### Wave 0 (lead, tuần tự)

### Task 1: Khung workspace và hợp đồng chung
Type: implement (lead)    Size: L
Covers: AC16 (capabilities, CSP)
Description: Lead tự làm trên `main`. Tạo workspace, 4 plugin, capabilities tối thiểu, CSP không nguồn remote. Tạo stub cho mọi module (`config`, `runner`, `shell_env`, `logs`, `ports`, `commands`, `state`, `tray`, `orphans`) và mọi component UI (`sidebar`, `pass`, `board`, `log_view`, `ansi`, `icons`, `form`, `app`) với chữ ký đã chốt; `ui/style/tokens.css` lấy từ `docs/design/gate-sketch.html`. Thêm `scripts/verify.sh fast|changed|full`.
Acceptance: - [ ] `cargo tauri dev` mở cửa sổ - [ ] `scripts/verify.sh full` qua - [ ] mọi chữ ký trong hợp đồng có mặt và biên dịch được
Verify: - [ ] `scripts/verify.sh full` - [ ] chụp màn hình cửa sổ
Depends on: cài xong `trunk`
Write scope (sole owner): toàn repo    Off limits: `docs/specs/`
Shared interface/resource: định nghĩa hợp đồng chung
Status: done (2026-12-18 09:59)
Evidence: người dùng chạy `cargo tauri dev` và xác nhận cửa sổ mở (2026-12-18). `verify-receipt run full -- scripts/verify.sh full` exit 0 (fmt, clippy host + wasm, 2 test, `trunk build --release`, `Apron_0.1.0_amd64.deb` 4.37 MiB). `cargo tauri dev` chạy `target/debug/apron`; không chụp được cửa sổ vì GNOME Wayland chặn screenshot, nên chụp UI stub qua Playwright ở `localhost:1420`. Icon app là bản tạm, T11 thay.

### Checkpoint: sau wave 0
- [x] Hợp đồng đã chốt và commit trên `main`; worker wave 1 tách nhánh từ commit này

### Wave 1 (5 worker `antigravity` song song; khởi động 4, worker thứ 5 bắt đầu khi có worker xong)

### Task 2: Module cấu hình
Type: implement    Size: S
Covers: AC1, AC2 (backend)
Description: `config.rs`: đọc/ghi `projects.json` (đường dẫn truyền vào; `state.json` thuộc T8), tạo dữ liệu mẫu lần đầu, kiểm tra hợp lệ (thư mục, tên trùng, có process, cổng 1–65535), cảnh báo cổng trùng giữa dự án, đọc script từ `package.json` (cho AC3). File hỏng thì trả lỗi kèm đường dẫn, không ghi đè.
Acceptance: - [ ] dữ liệu mẫu đúng thiết kế - [ ] file hỏng giữ nguyên, trả lỗi - [ ] mỗi luật kiểm tra có test
Verify: - [ ] `cargo test -p apron config::`
Depends on: 1
Write scope (sole owner): `src-tauri/src/config.rs`    Off limits: file hợp đồng
Status: done (17 test (10 `config::validate`), `8db028c`)

### Task 3: Module chạy process
Type: implement    Size: M
Covers: AC4, AC5, AC6, AC8
Description: `shell_env.rs`: PATH login shell, timeout 3 s, dự phòng nvm. `runner.rs`: spawn mỗi process một group với cwd/env/PATH; máy trạng thái Đã dừng → Đang khởi động → Đang chạy / Hoàn tất / Lỗi; dừng SIGTERM rồi SIGKILL sau 8 s; phân biệt dừng do người dùng; chạy/dừng từng process; bỏ qua `start_with_project = false`; đẩy dòng log qua callback.
Acceptance: - [ ] `sh -c 'sleep 300 & sleep 300'` dừng sạch trong 10 s - [ ] exit 0 → Hoàn tất, exit 3 → Lỗi(3), người dùng dừng → Đã dừng - [ ] process không chạy cùng dự án bị bỏ qua
Verify: - [ ] `cargo test -p apron runner::`
Depends on: 1
Write scope (sole owner): `src-tauri/src/runner.rs`, `src-tauri/src/shell_env.rs`, `src-tauri/tests/runner.rs`    Off limits: file hợp đồng
Status: done (6 test `runner::` + 3 `shell_env::`, `fd1c2fd`)

### Task 4: Module log và cổng
Type: implement    Size: S
Covers: AC7 (backend), AC9 (backend), AC10
Description: `logs.rs`: ring buffer 5000 dòng mỗi process, giữ mã ANSI. `ports.rs`: `is_listening`, tìm PID và tên process giữ cổng (đọc `/proc/net/tcp*`, `/proc/*/fd`), bắt cổng từ dòng log.
Acceptance: - [ ] buffer không vượt 5000 dòng - [ ] tìm đúng PID của `python3 -m http.server` trên cổng ngẫu nhiên - [ ] bắt cổng từ log Vite và log api mẫu
Verify: - [ ] `cargo test -p apron logs:: ports::`
Depends on: 1
Write scope (sole owner): `src-tauri/src/logs.rs`, `src-tauri/src/ports.rs`    Off limits: file hợp đồng
Status: done (2 `logs::` + 6 `ports::`, `9622722`)

### Task 5: UI khung: sidebar và thẻ lên máy bay
Type: implement    Size: M
Covers: AC17, AC18 (phần sidebar và thẻ)
Description: Dựng theo `docs/design/gate-sketch.html` với dữ liệu giả: sidebar (chấm màu dự án, trạng thái icon + chữ, cổng, nút chạy/dừng nhanh, dòng sáng `#ffb000` cho thay đổi chưa xem), thẻ lên máy bay (ô cổng, process, uptime, thư mục; phần cuống có khối lệnh và icon hành động), bộ icon SVG có tooltip và `aria-label`, focus nhìn thấy, phím tắt. Đọc `reference/craft-floor.md` của skill `impeccable` trước khi sửa UI.
Acceptance: - [ ] khớp bản vẽ ở 1440×900 và 1024×700 - [ ] mọi nút dùng được bằng bàn phím, có tooltip và nhãn
Verify: - [ ] `trunk build --release` - [ ] `trunk serve --port 1431`, chụp màn hình so với bản vẽ
Depends on: 1
Write scope (sole owner): `ui/src/sidebar.rs`, `ui/src/pass.rs`, `ui/src/icons.rs`, `ui/style/layout.css`    Off limits: `ui/style/tokens.css`, `ui/src/api.rs`
Status: done (ảnh 1440×900 và 1024×700 trong worktree t5, `908d4c9`)

### Task 6: UI bảng process và log
Type: implement    Size: M
Covers: AC9 (UI), AC17, AC18 (phần bảng và log)
Description: Bảng process (giờ chạy, tên, lệnh, cổng, PID, trạng thái, hành động) và log viewer: tab Tất cả | từng process, màu ANSI (`ansi.rs` tự viết), tìm kiếm Ctrl+F, lọc chỉ lỗi, tự dừng cuộn khi cuộn lên, copy, xóa, chỉ render phần nhìn thấy. Dữ liệu giả 5000 dòng. Đọc `reference/craft-floor.md` của `impeccable` trước khi sửa UI.
Acceptance: - [ ] 5000 dòng giả cuộn không giật - [ ] ANSI 16 màu và bold hiện đúng - [ ] dùng được bằng bàn phím
Verify: - [ ] `cargo test -p apron-ui ansi::` - [ ] `trunk serve --port 1432`, chụp màn hình
Depends on: 1
Write scope (sole owner): `ui/src/board.rs`, `ui/src/log_view.rs`, `ui/src/ansi.rs`, `ui/style/board.css`    Off limits: `ui/style/tokens.css`, `ui/src/api.rs`
Status: done (4 test `ansi::`, ảnh `.playwright-mcp/t6/`, gộp `56d2fa4`)

### Dispatch wave 1 (Run `run_5ad1e24def36`)
- T2 `ctx_e3d7959814e9` · T3 `ctx_9bca5f9f83c6` · T4 `ctx_573c95021bfd` · T5 `ctx_7b00f14da93a` (worktree `~/orca/workspaces/apron/apron-tN`, nhánh `iamVinhNT/apron-tN`). T6 khởi động khi có worker xong.
- Sự cố: `new-child` tách nhánh từ `origin/main` cũ (`d0ec1b4`), không có T1. Lead đã báo worker `git merge --ff-only main`. Từ T6 trở đi dùng `--base-branch main`.

- T6 `ctx_cb9f6917126a` (từ `fa4e1fa`).
- Đã dọn worktree và nhánh của T2–T5 sau khi gộp; ảnh của T5 chép vào `.playwright-mcp/t5/` (không commit).
- Đã gộp: T2 (`aaa52da`), T3 (`3e08fb6`), T4 (`47c5351`), T5 (`582fa16`); `verify.sh changed` trên `main` qua (36 test backend + 2 UI).

### Dispatch wave 2 (khởi động sớm vì phụ thuộc đã gộp)
- T7 `ctx_f7abbcbf43fa` · T8 `ctx_b9fca3714997` · T9 `ctx_455fff7d7834`, tách từ `c15f3d6` (thêm `tauri` feature `test` cho test của T7).

### Checkpoint: sau wave 1 (lead)
- [ ] Gộp T2–T6 vào `main`, `scripts/verify.sh changed` qua trên bản gộp
- [ ] Lead xem nhanh UI gộp; lệch bản vẽ thì gửi lại worker trước khi sang wave 2

### Wave 2 (3 worker `antigravity` song song)

### Task 7: Lệnh Tauri và trạng thái app
Type: implement    Size: L
Covers: AC4–AC10 (đầu cuối backend), AC11 (backend), AC16
Description: `state.rs` + `commands.rs`: lệnh theo id (chạy/dừng/chạy lại dự án và process, đọc trạng thái, lưu/xóa dự án, mở log qua Channel, mở web/thư mục); event `apron://state`; theo dõi thay đổi chưa xem và xóa khi mở dự án; vòng kiểm tra cổng 2 s cho dự án đang dừng; dừng process ngoài khi người dùng đồng ý; thông báo desktop khi process chết; chặn xóa dự án đang chạy.
Acceptance: - [ ] id lạ trả lỗi - [ ] test tích hợp: chạy dự án giả, nhận event Đang chạy, dừng, nhận Đã dừng - [ ] cổng giả bị chiếm sinh trạng thái Cổng bị chiếm
Verify: - [ ] `cargo test -p apron commands::` - [ ] `scripts/verify.sh changed`
Depends on: 2, 3, 4
Write scope (sole owner): `src-tauri/src/commands.rs`, `src-tauri/src/state.rs`, `src-tauri/tests/commands.rs`    Off limits: file hợp đồng
Status: done (6 test `commands::`, gộp `aa56f3e`)

### Task 8: Khay, một instance, process mồ côi
Type: implement    Size: M
Covers: AC12, AC13, AC14
Description: `tray.rs`: menu khay (mở cửa sổ, chạy/dừng từng dự án, chạy/dừng tất cả, thoát), đóng cửa sổ thì ẩn, không tạo được khay thì thoát, Thoát dừng mọi process trước. `orphans.rs`: ghi group đang chạy vào `state.json`, lần mở sau nhận lại group còn sống. Single-instance focus cửa sổ cũ (đăng ký sẵn trong T1).
Acceptance: - [ ] Thoát xong không còn process giả nào - [ ] `kill -9` Apron rồi mở lại, process giả hiện "từ phiên trước" và dừng được - [ ] mở lần hai focus cửa sổ cũ
Verify: - [ ] `cargo test -p apron orphans::` - [ ] làm các bước trên với dự án giả trong `cargo tauri dev` (devUrl cổng 1420, chỉ worker này dùng)
Depends on: 3
Write scope (sole owner): `src-tauri/src/tray.rs`, `src-tauri/src/orphans.rs`    Off limits: file hợp đồng
Status: done (3 `orphans::` + 2 `tray::`; tray đăng ký D-Bus, single-instance thử được; ẩn khi đóng và click khay cần người dùng xác nhận; gộp `c87419d`)

### Task 9: Form thêm, sửa, xóa dự án
Type: implement    Size: M
Covers: AC2 (UI), AC3, AC11 (UI)
Description: `form.rs`: chọn thư mục (dialog), gợi ý script từ `package.json`, sửa process (tên, lệnh, cwd, cổng, env, cờ chạy cùng dự án), lỗi hiện tại trường, cảnh báo cổng trùng, nhắc "chạy lại để áp dụng", xóa có xác nhận và bị chặn khi đang chạy. Dùng binding trong `api.rs`; phía backend đã có stub từ T1, thân thật từ T7.
Acceptance: - [ ] form hiện đủ trường và lỗi đúng chỗ với dữ liệu giả - [ ] dùng được bằng bàn phím, nhãn đầy đủ
Verify: - [ ] `trunk serve --port 1433`, chụp màn hình các trạng thái form
Depends on: 2, 5
Write scope (sole owner): `ui/src/form.rs`, `ui/style/form.css`    Off limits: `ui/src/api.rs`, `ui/style/tokens.css`
Status: done (6 test form, ảnh `.playwright-mcp/t9/`, gộp `b2622fb`)

### Dispatch wave 3
- T10 `ctx_5c499221306d`, tách từ `b2622fb`. Được sửa thêm file component và backend khi gặp lỗi tích hợp (chỉ còn một worker viết). Chạy app thật qua `tauri-driver` + `WebKitWebDriver` vì Wayland chặn chụp màn hình.
- Worktree T6–T9 đã dọn sau khi gộp.

- T12 `ctx_acf35578ea7d`, tách từ `f3a0ea8`.

### Checkpoint: sau wave 2 (lead)
- [ ] Gộp T7–T9, `scripts/verify.sh changed` qua

### Wave 3 (2 việc song song)

### Task 10: Nối UI với backend và chạy thật
Type: implement    Size: M
Covers: AC3, AC4–AC11, AC15 (đầu cuối)
Description: `app.rs`: store trạng thái nghe event `apron://state`, mở Channel log khi chọn dự án, gỡ dữ liệu giả. Chạy 3 dự án thật qua app (worker duy nhất được dùng cổng thật).
Acceptance: - [ ] english-study chạy qua app, web 5373 trả 200 - [ ] `python3 -m http.server 5273` làm net-dojo sáng `#ffb000` - [ ] thêm một thư mục thử có `package.json` qua form
Verify: - [ ] `scripts/verify.sh changed` - [ ] `cargo tauri dev`, chụp màn hình từng bước
Depends on: 5, 6, 7, 9
Write scope (sole owner): `ui/src/app.rs`, `ui/src/main.rs`    Off limits: file hợp đồng
Status: done (9 bước chạy thật qua `tauri-driver`, 10 ảnh trong `.playwright-mcp/t10/`; hộp chọn thư mục và `window.confirm` không điều khiển được bằng WebDriver, cần người dùng thử; gộp `f3a0ea8`)

### Task 11: Đóng gói .deb (lead)
Type: implement (lead)    Size: S
Covers: AC19 (phần build)
Description: Icon app, bundle deb, tên hiển thị "Apron". Build thử khi T8 đã gộp.
Acceptance: - [ ] `cargo tauri build --bundles deb` tạo được gói
Verify: - [ ] lệnh build trên
Depends on: 8
Write scope (sole owner): `src-tauri/tauri.conf.json` (mục bundle), `src-tauri/icons/`
Status: done (icon thẻ lên máy bay 1024 px vẽ bằng PIL; `Apron_0.1.0_amd64.deb` có `Apron.desktop` (Name=Apron, Icon=apron), Depends tự thêm `libayatana-appindicator3-1`)

### Task 12: Hoàn thiện giao diện và DESIGN.md
Type: implement    Size: M
Covers: AC17, AC18
Description: Worker `antigravity` chạy `impeccable critique`, `audit`, `detect` trên app thật, sửa điểm chặn, viết `DESIGN.md` từ UI đã dựng.
Acceptance: - [ ] `impeccable detect` không còn mức chặn - [ ] có `DESIGN.md`
Verify: - [ ] chụp màn hình trước/sau
Depends on: 10
Write scope (sole owner): `ui/style/`, `ui/src/` (chỉ phần trình bày), `DESIGN.md`
Status: done (`impeccable detect` rỗng; ảnh trước/sau trong `.playwright-mcp/t12/`; có `DESIGN.md`; gộp `4487555`)

### Wave 4: review và nghiệm thu

### Task 13: Review độc lập (4 subagent `reviewer` của Claude song song, chỉ đọc)
Type: review    Size: M
Covers: AC1–AC20
Description: Mỗi worker một mục đích, kèm `~/.agents/briefs/review.md`, spec và AC: (a) correctness backend với `backend-verification-review`; (b) correctness frontend với `frontend-verification-review`; (c) security với `security-and-hardening` (lệnh Tauri, capabilities, CSP, chạy lệnh shell, đọc `/proc`); (d) UI với `ui-ux-checklist` (bước cuối, chạy sau T12). Reviewer chỉ chặn khi AC chưa đạt hoặc lỗi có cách tái hiện cụ thể.
Acceptance: - [ ] mỗi lượt trả danh sách phát hiện có mức độ và cách tái hiện
Verify: - [ ] báo cáo của 4 worker
Depends on: 10, 11 (a, b, c); 12 (d)
Write scope: không (chỉ đọc)
Status: done (4 lượt vòng 1, 4 lượt vòng 2, 1 lượt vòng 3; kết quả ở các mục review bên dưới)

### Sửa sau review
Lead gửi từng phát hiện chặn cho một worker `antigravity` mới tách từ `main` (worktree cũ đã dọn ngay sau khi gộp, theo yêu cầu người dùng 2026-12-18). Tối đa 2 vòng sửa-review; ghi số vòng ở đầu plan. Sau vòng 2 còn tồn đọng thì dừng và báo người dùng.

### Kết quả review vòng 1
- Security: BLOCK, 1 lỗi: nhận lại process group từ `state.json` chỉ dựa vào group còn sống, có thể kill nhầm group khác.
- Backend: BLOCK, 5 lỗi: khay thiếu dự án lúc mở; nhận lại group không kiểm danh tính (trùng security); lưu khi file cấu hình hỏng ghi đè file; `stop_process` ghi đè trạng thái lần chạy mới; sửa dự án bỏ process đang chạy làm rò group.
- Frontend: BLOCK, 2 lỗi: lỗi form gắn sai dòng process sau khi xóa dòng; log tự tắt cuộn khi output nhanh.
- UI: BLOCK, 4 lỗi: thẻ thiếu chữ trạng thái; `#ffb000` dùng cho cổng bị chiếm đã xem; chữ cổng bị chiếm đè nút; viền ô nhập 1.2:1.
- Sửa: worker `ctx_66cb17525ef6` (nhánh `apron-fix-be`, tách từ `4487555`), kèm 2 việc nhỏ: không giữ mutex khi gửi thông báo; chỉ nhận tên script an toàn.
- Sửa UI: worker `ctx_61e83cbe778a` (nhánh `apron-fix-ui`, tách từ `6d0b165`), kèm hiệu năng log, mã ANSI 38/48, Ctrl+F khi form mở, đóng form do kéo chọn chữ.

### Review vòng 2
- Security trên `145d345`: PASS (lỗi kill nhầm group đã đóng; theo dõi: tên script bắt đầu bằng `-`, test cho nhánh kiểm danh tính lúc dừng).
- Backend trên `145d345`: PASS.
- UI trên `291a3bf`: BLOCK. U1–U4 đã đóng; lỗi mới N1: chữ "Đang chạy" trên thẻ màu `#1f8a4c` trên `#f2f2f2` chỉ 3.91:1 (cần 4.5:1). Sửa nhỏ nhất: `--run-on-pass` thành `#1a7a42` (4.8:1).
- Frontend trên `291a3bf`: BLOCK. F1, F2 đã đóng; lỗi mới B1: log đứng hình khi một process đủ 5000 dòng (memo `filtered` chỉ giữ chỉ số nên không đổi). Sửa nhỏ nhất: thêm bộ đếm `version` vào `LogBuffers` và đưa vào giá trị memo, kèm test vượt ngưỡng.
- Theo quy tắc tối đa 2 vòng: dừng, báo người dùng quyết định (2026-12-18).
- Người dùng cho sửa vòng 3 (2026-12-18): worker `ctx_8c32c3f2c56f` (nhánh `apron-fix-r3`, tách từ `edcca23`) chỉ sửa B1 và N1; sau đó một lượt review ngắn chỉ cho 2 lỗi này.
- Vòng 3: sửa gộp `aa594d6`; review ngắn PASS (B1 tái hiện ở `edcca23`, hết ở `aa594d6`; tương phản 4.80:1).
- `verify.sh full` trên `main` sau khi gộp sửa: qua (69 test, `Apron_0.1.0_amd64.deb` 4.81 MiB).

### Nghiệm thu (T14, lead, 2026-12-18 13:45, trên `aa594d6`)
`verify-receipt run full -- scripts/verify.sh full`: exit 0 (70 test, `Apron_0.1.0_amd64.deb` 4.81 MiB). "Người dùng" = cần người dùng thử tay.

| AC | Kết quả | Bằng chứng |
|---|---|---|
| AC1 | đạt | test `config::` (seed, file hỏng giữ nguyên); app thật tạo `projects.json` 3 dự án (ảnh t10/00); lưu khi file hỏng bị chặn (`save_and_delete_blocked_when_config_error_set`) |
| AC2 | đạt | 10 test `config::validate`; lỗi đúng dòng form (`process_field_error_tracks_uid_after_removal`, review vòng 2) |
| AC3 | đạt một phần | liệt kê script từ `package.json` (t10 bước 6); hộp chọn thư mục gốc không điều khiển được bằng WebDriver: người dùng |
| AC4 | đạt | `runner::start…`; english-study chạy qua app, 5373 trả 200 (t10/01); mở từ icon: người dùng (AC19) |
| AC5 | đạt | `runner::stop_kills_group…`; dừng english-study, 4310/5373 trống trong 10 s (t10/02) |
| AC6 | đạt | `exit_three_sets_failed_and_unseen`; dự án `exit 3` sáng `#ffb000` (t10/07); thông báo desktop chỉ thử ở chế độ best-effort |
| AC7 | đạt | `port_busy_detected_by_watcher_and_blocks_start`; `http.server 5273` làm net-dojo hiện Cổng bị chiếm kèm PID (t10/05, fix-ui/1024); hộp xác nhận gốc: người dùng |
| AC8 | đạt | `runner::per_process…` |
| AC9 | đạt | `logs::`; log kube-dojo có màu, tab, tìm, lọc lỗi (t10/03-04); không đứng hình ở 5000 dòng (vòng 3) |
| AC10 | đạt | `ports::from_log` |
| AC11 | đạt | nhắc "chạy lại để áp dụng" (t10/08); chặn xóa khi chạy; chặn bỏ process đang chạy (`save_project_rejects_removing_running_process`) |
| AC12 | đạt một phần | menu khay có dự án lúc mở (`init_emits_seeded_projects_for_tray_and_ui`); tray đăng ký D-Bus (T8); ẩn khi đóng, mở lại, chạy/dừng từ khay: người dùng |
| AC13 | đạt một phần | mở lần hai thoát, một PID (T8); focus cửa sổ cũ: người dùng |
| AC14 | đạt | net-dojo nhận lại sau `kill -9`, dừng được (t10/09); kiểm boot id + giờ bắt đầu (review security vòng 2 PASS) |
| AC15 | đạt | lệnh mở web/thư mục trả về không lỗi (t10 bước 8) |
| AC16 | đạt | `commands::unknown_id…`; capabilities chỉ listen/unlisten; CSP không nguồn remote (review security PASS) |
| AC17 | đạt | review UI vòng 2 (`#ffb000` chỉ cho thay đổi chưa xem); `impeccable detect` không mức chặn; có `DESIGN.md` |
| AC18 | đạt | review UI vòng 2 + vòng 3 (chữ trạng thái trên thẻ, viền ô nhập ≥3:1, chữ chạy 4.80:1) |
| AC19 | đạt một phần | build `.deb` có `Apron.desktop` (Name=Apron, Icon=apron); cài bằng `sudo dpkg -i`, mở từ menu, english-study tìm thấy `node`: người dùng |
| AC20 | đạt | `git status` english-study, net-dojo sạch; kube-dojo chỉ `.gitignore` sửa ngày 2026-12-15 (trước phiên này); `apron.py` trả HTTP 200 trên 4999 |

Tồn đọng không chặn (theo dõi): group mồ côi có leader đã chết thì không nhận lại; không có lệnh nạp lại cấu hình sau khi sửa file hỏng; tên script bắt đầu bằng `-`; chưa có test cho nhánh kiểm danh tính lúc dừng.

### Task 14: Nghiệm thu và bàn giao (lead)
Type: review (lead)    Size: S
Covers: AC19, AC20, mọi AC
Description: Ghi kết quả từng AC kèm bằng chứng vào plan; `verify-receipt check full`; `git status` sạch ở 3 repo; `apron.py` vẫn chạy; người dùng cài `.deb` (`sudo dpkg -i`) và mở từ menu; hỏi người dùng có xóa `apron.py` không.
Acceptance: - [ ] mọi AC có bằng chứng hoặc ghi rõ chưa đạt
Verify: - [ ] `~/.agents/bin/verify-receipt check full --root ~/DEV/apron`
Depends on: 13 và các vòng sửa
Write scope (sole owner): plan này
Status: todo

## AC coverage
AC1 → 2 · AC2 → 2, 9 · AC3 → 2, 9, 10 · AC4 → 3, 7, 10 · AC5 → 3, 7 · AC6 → 3, 7 · AC7 → 4, 7, 10 · AC8 → 3, 7 · AC9 → 4, 6, 10 · AC10 → 4, 7 · AC11 → 7, 9, 10 · AC12 → 8 · AC13 → 8 · AC14 → 8 · AC15 → 7, 10 · AC16 → 1, 7, 13c · AC17 → 5, 6, 12 · AC18 → 5, 6, 9, 12, 13d · AC19 → 11, 14 · AC20 → 14
Không AC nào thiếu task; task nào cũng phủ ít nhất một AC.

## Chi phí và tài nguyên
- Khoảng 14 phiên worker (9 viết, 1 hoàn thiện UI, 4 review) cộng các vòng sửa. Chạy nhiều agent tốn nhiều token hơn hẳn một phiên (lần đo trước: khoảng 25 lần), đổi lại các wave chạy song song.
- Tối đa 5 worker build Rust cùng lúc; mỗi worktree một thư mục `target/` riêng (khoảng 3 GB). Máy có 158 GB trống, 22 lõi, 30 GB RAM.
- Cổng `trunk serve` chia riêng: T5 1431, T6 1432, T9 1433; chỉ T8 và T10 dùng `cargo tauri dev` (1420), và hai task này không chạy cùng wave.

## Risks and mitigations
| Risk | Impact | Mitigation |
|---|---|---|
| Hợp đồng ở T1 thiếu hoặc sai | Worker chặn nhau, gộp lỗi | Lead làm T1; worker hỏi qua `ask`; lead sửa trên `main` rồi báo worker liên quan |
| Hai worker UI dựng lệch phong cách | UI không thống nhất | Token chung khóa trong `tokens.css`; lead xem ở checkpoint wave 1; T12 hoàn thiện một lượt |
| Gộp nhánh xung đột | Mất thời gian | Phạm vi ghi tách rời theo file; chỉ lead gộp |
| Test của nhiều worker đụng cổng | Test chập chờn | Test dùng cổng ngẫu nhiên; chỉ T10 dùng cổng thật |
| Leptos gọi plugin Tauri (API chủ yếu JS) | Thêm lớp nối | Gọi plugin từ lệnh Rust ở backend |
| Process con tự `setsid` thoát khỏi group | Dừng không sạch | Sau SIGKILL kiểm tra cổng, còn bận thì hiện PID |

## Open questions
- Không còn. Người dùng đã duyệt plan lúc 2026-12-18 09:29; lead bắt đầu T1, worker chạy theo từng wave.

## Đợt làm lại giao diện (APRON-SPEC-002)
- 2026-12-18: người dùng chê UI thẻ lên máy bay; qua 4 lượt chọn hướng (`impeccable`), chọn "giao diện chuẩn, sạch". Spec `docs/specs/2026-12-18-apron-ui-clean.md` duyệt, bản phác `docs/design/ui-clean-sketch.html`.
- Worker antigravity `ctx_189b99934797` (nhánh `apron-ui-clean`, từ `1c023e9`) làm AC1-AC12, gộp `435da4c`. Review round: 2.
- Vòng 1: frontend PASS (không mất hành vi); UI BLOCK 1 lỗi (nhãn ô tổng bị cắt ở 1024×700). Lead sửa ở `a9e9ced` (nhãn xuống dòng, bỏ vạch mép trái, viền `#6a7183` ≥ 3.27:1, chữ phụ 12.5px, hiệu ứng log mới không lặp).
- Vòng 2: UI PASS. Theo dõi: nhãn cổng bị chiếm ở đầu trang và sidebar vẫn cắt chữ ở 1024×700 (đủ chữ ở bảng); viền nút Dừng chưa tính lại tương phản.
