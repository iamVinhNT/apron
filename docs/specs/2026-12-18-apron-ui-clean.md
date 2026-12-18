# Spec: Làm lại giao diện Apron theo hướng chuẩn, sạch
Doc: APRON-SPEC-002    Version: v1    Updated: 2026-12-18 15:10
Status: approved    Type: spec    Owner: Claude (lead)    Approved by: người dùng, 2026-12-18

Bản phác đã duyệt hướng: `docs/design/ui-clean-sketch.html` (bản phác tĩnh rộng cố định 1440px; bản làm thật phải co giãn tới 1024×700). Spec gốc của app: `docs/specs/2026-12-18-apron-tauri.md` (APRON-SPEC-001); mọi hành vi trong đó giữ nguyên.

## Problem
Người dùng chê giao diện hiện tại (thẻ lên máy bay trắng trên nền đen) là xấu: chữ và icon nhỏ, nhạt; bố cục rời rạc; thẻ trắng lạc tông; thiếu màu. Qua 4 lượt chọn hướng, người dùng chọn "giao diện chuẩn, sạch": app desktop tối kiểu Linear, Raycast, Docker Desktop, làm chỉn chu, liếc là thấy trạng thái mọi dự án.

## Outcomes
- Liếc sidebar là biết dự án nào chạy, dừng, lỗi hay cổng bị chiếm, và có bao nhiêu dự án cần xem.
- Chữ to và rõ hơn, màu dự án làm điểm nhấn, chuyển động nhẹ cho thứ đang chạy.
- Không đổi hành vi nào của app.

## Non-goals
Đổi backend, lệnh Tauri hay kiểu dữ liệu dùng chung; thêm số liệu mới (CPU, RAM, đếm dòng log); giao diện sáng; đổi bố cục sang dạng khác ngoài sidebar + vùng chi tiết.

## Constraints
- Chỉ sửa `ui/` và `DESIGN.md`. `src-tauri/`, `crates/shared/` giữ nguyên.
- Font Geist và Geist Mono (giấy phép OFL) tự chứa trong `ui/`; CSP giữ `font-src 'self'`, app không tải gì từ mạng.
- Giữ các quy tắc hiện có: trạng thái luôn có chữ kèm biểu tượng, nút chỉ có icon qua `IconButton` (có `aria-label`, `title`), số dùng `tabular-nums`.

## Acceptance criteria
- AC1: Bảng màu mới thay `ui/style/tokens.css`: nền tối lạnh (`#0e0f13`, sidebar `#121318`, panel `#16181e`, đường kẻ `#23262e`), chữ `#eceef3` / phụ `#9aa0ad`. Màu dự án (`project.color`) là điểm nhấn của dự án. Xanh lá chỉ cho đang chạy, đỏ chỉ cho lỗi và nút Dừng, vàng hổ phách chỉ cho cổng bị chiếm và thay đổi chưa xem. Thẻ lên máy bay trắng bị bỏ. — verify: chụp app thật ở 1440×900 và 1024×700, so với bản phác.
- AC2: Sidebar có ô tổng: số dự án đang chạy, đã dừng, cần xem (tính từ snapshot). Mỗi dòng dự án có dải màu dự án, tên 15px, số process chạy (`2/2`), dòng trạng thái gồm chấm và chữ. Dòng đang chọn có nền nổi; dự án có thay đổi chưa xem vẫn sáng cho tới khi được mở. — verify: test view cho hàm đếm; ảnh chụp.
- AC3: Đầu vùng chi tiết: ô vuông màu dự án có chữ cái đầu, tên dự án 28px, nhãn trạng thái dạng viên thuốc, đường dẫn rút gọn `~/...`. Nút có chữ và icon: Mở web, Thư mục, Chạy lại, Dừng (hoặc Chạy khi đang dừng), Sửa. Nhắc "chạy lại để áp dụng" vẫn hiện khi cần. — verify: ảnh chụp ở cả hai cỡ; ở 1024×700 các nút không xuống dòng, không đè chữ.
- AC4: Hàng số liệu gồm 4 ô: Process, Cổng, Uptime, Thư mục. Không có số liệu mới. — verify: ảnh chụp.
- AC5: Bảng process giữ đủ cột (Process, Lệnh, Cổng, PID, Đã chạy, Trạng thái) và nút chạy/dừng/chạy lại từng dòng; chữ trạng thái dài (cổng bị chiếm) xuống dòng trong cột, không đè nút. — verify: ảnh chụp trạng thái cổng bị chiếm ở cả hai cỡ.
- AC6: Khung log giữ nguyên hành vi (tab theo process, Chỉ lỗi, tìm, Ctrl+F, cuộn theo, sao chép, xóa, 5000 dòng mỗi process, màu ANSI); chỉ đổi giao diện. — verify: `cargo test -p apron-ui` qua; thử trên app thật.
- AC7: Chuyển động: chấm "đang chạy" có nhịp lan tỏa nhẹ; dòng log mới có nền sáng mờ rồi tắt trong khoảng 1 s. Khi bật `prefers-reduced-motion` thì tắt cả hai. — verify: đọc CSS; thử với giả lập reduced-motion.
- AC8: Cỡ chữ: thân tối thiểu 14px, tên dự án ở sidebar 15px, tên ở đầu trang 28px, log 13.5px. Font Geist và Geist Mono nạp từ file trong `ui/`, không có request ra mạng. — verify: devtools hoặc WebDriver không thấy request ngoài; ảnh chụp.
- AC9: Truy cập: chữ đạt tương phản ≥ 4.5:1, viền ô nhập và nút ≥ 3:1; có vòng focus thấy rõ; dùng được bằng bàn phím như trước. — verify: tính tương phản từ token; review UI.
- AC10: Form thêm/sửa dự án dùng cùng bảng màu và cỡ chữ mới; hành vi form không đổi. — verify: test form hiện có qua; ảnh chụp form.
- AC11: Không đổi hành vi: `scripts/verify.sh full` qua; `git diff` không chạm `src-tauri/` và `crates/`. — verify: `verify-receipt run full`, `git diff --stat`.
- AC12: `DESIGN.md` viết lại cho hệ mới (màu, chữ, thành phần, quy tắc trạng thái), khớp `tokens.css`. — verify: đọc đối chiếu; `impeccable detect` không có lỗi mức chặn.

## Commands
```sh
scripts/verify.sh fast|changed|full
cd ui && trunk build --release
cargo tauri dev
```

## Touch points
`ui/style/*.css`, `ui/src/{sidebar,pass,board,log_view,form,app,icons}.rs` (có thể đổi tên hoặc bỏ `pass.rs` nếu phần đầu trang chuyển vào component khác), `ui/index.html`, file font mới trong `ui/`, `DESIGN.md`.

## Plan làm
Một worker antigravity (`gemini-4-hydrogen`, effort medium) làm toàn bộ trong một worktree; lead gộp, chạy `verify.sh full`; review bởi subagent `reviewer` của Claude: một lượt frontend correctness, một lượt UI (`impeccable` critique + audit, rồi `ui-ux-checklist`). Tối đa 2 vòng sửa.

## Boundaries
- Always: giữ mọi hành vi; chụp ảnh app thật khi xong.
- Ask first: đổi backend hay kiểu dữ liệu dùng chung; thêm thư viện Rust mới.
- Never: tải font hay tài nguyên từ mạng lúc chạy; dùng màu chỉ để báo trạng thái mà không có chữ.
