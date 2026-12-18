---
name: Apron
description: Giao diện desktop tối chuẩn mực, sạch và sắc nét cho trình quản lý dự án dev local.
colors:
  bg: "#0e0f13"
  side: "#121318"
  panel: "#16181e"
  panel-2: "#1d2029"
  panel-btn: "#1a1c23"
  log-bg: "#0a0b0e"
  line: "#23262e"
  line-strong: "#2c303b"
  field-line: "#6a7183"
  text: "#eceef3"
  text-dim: "#9aa0ad"
  text-mute: "#828998"
  cmd-text: "#c3c8d3"
  run: "#34d399"
  err: "#f87171"
  danger-bg: "#2a1517"
  danger-line: "#a84e55"
  danger-text: "#fca5a5"
  warn: "#fbbf24"
  warn-line: "#8c6a14"
  dot-off: "#4b505c"
  log-text: "#c3c8d3"
  log-time: "#7c8392"
typography:
  display:
    fontFamily: "\"Geist\", system-ui, \"Segoe UI\", sans-serif"
    fontSize: "28px"
    fontWeight: 700
    lineHeight: 1.12
    letterSpacing: "-0.02em"
  headline:
    fontFamily: "\"Geist\", system-ui, \"Segoe UI\", sans-serif"
    fontSize: "17px"
    fontWeight: 700
    lineHeight: 1.3
  title:
    fontFamily: "\"Geist\", system-ui, \"Segoe UI\", sans-serif"
    fontSize: "15px"
    fontWeight: 600
    lineHeight: 1.3
  body:
    fontFamily: "\"Geist\", system-ui, \"Segoe UI\", sans-serif"
    fontSize: "14px"
    fontWeight: 400
    lineHeight: 1.5
  mono:
    fontFamily: "\"Geist Mono\", ui-monospace, \"JetBrains Mono\", monospace"
    fontSize: "13.5px"
    lineHeight: "22px"
rounded:
  sm: "8px"
  md: "10px"
  lg: "12px"
spacing:
  xs: "6px"
  sm: "8px"
  md: "12px"
  lg: "16px"
components:
  icon-button:
    backgroundColor: "{colors.panel-btn}"
    borderColor: "{colors.field-line}"
    textColor: "{colors.text-dim}"
    rounded: "{rounded.sm}"
    size: "32px"
  button:
    backgroundColor: "{colors.panel-btn}"
    borderColor: "{colors.field-line}"
    textColor: "{colors.text}"
    rounded: "9px"
    height: "36px"
  stat-card:
    backgroundColor: "{colors.panel}"
    borderColor: "{colors.line}"
    rounded: "{rounded.lg}"
    padding: "11px 16px"
  board-table:
    backgroundColor: "{colors.panel}"
    borderColor: "{colors.line}"
    rounded: "{rounded.lg}"
    padding: "10px 16px"
  log-viewer:
    backgroundColor: "{colors.log-bg}"
    borderColor: "{colors.line}"
    textColor: "{colors.log-text}"
    rounded: "{rounded.lg}"
    padding: "10px 16px"
---

# Design System: Apron

## Overview

**Creative North Star: "App desktop tối chuẩn, sạch và sắc nét"**

Apron lấy cảm hứng từ các công cụ lập trình hiện đại như Linear, Raycast và Docker Desktop: nền tối lạnh đồng nhất, phân cấp bề mặt tinh tế bằng sắc độ và đường kẻ mảnh `1px`, màu dự án (`project.color`) làm điểm nhấn nhận diện duy nhất cho từng dự án, còn các màu ngữ nghĩa chỉ xuất hiện đúng chỗ cần thiết để người dùng liếc qua sidebar là biết ngay dự án nào đang chạy, dừng, lỗi hay bị chiếm cổng.

**Key Characteristics:**
- Bảng màu tối lạnh đồng bộ (`#0e0f13` → `#121318` → `#16181e`), không dùng thẻ sáng lạc tông.
- Font tự chứa `Geist` và `Geist Mono` (giấy phép OFL) hỗ trợ đầy đủ dấu tiếng Việt, không tải tài nguyên từ mạng.
- Số liệu kỹ thuật (cổng, PID, uptime, giờ chạy, số đếm) luôn dùng `tabular-nums` (`.n`).
- Trạng thái luôn có cả biểu tượng/chấm màu lẫn chữ tiếng Việt rõ ràng; mọi chữ đạt tương phản `>= 4.5:1` và mọi viền nút/ô nhập đạt `>= 3:1`.
- Chuyển động tiết chế: nhịp lan tỏa cho chấm đang chạy và nền sáng mờ tắt dần cho dòng log mới, tự tắt dưới `prefers-reduced-motion: reduce`.

## Colors

### Neutral Surfaces & Text
- **Canvas (`bg`, `#0e0f13`):** Nền chính của vùng chi tiết bên phải.
- **Sidebar (`side`, `#121318`):** Nền sidebar bên trái và nền ô nhập liệu trong form/thanh tìm kiếm.
- **Panel (`panel`, `#16181e`):** Nền 4 ô số liệu, bảng process và hộp thoại form.
- **Panel Raised (`panel-2`, `#1d2029`):** Nền dòng dự án đang chọn ở sidebar, tab log đang bật và trạng thái hover.
- **Log Deep (`log-bg`, `#0a0b0e`):** Nền vùng cuộn log để tăng độ tách bạch cho chữ monospace và bảng màu ANSI 16 màu.
- **Hairlines (`line` `#23262e`, `line-strong` `#2c303b`):** Đường kẻ phân tách khu vực và viền thẻ.
- **Control Borders (`field-line`, `#6a7183`):** Viền ô nhập liệu và nút bấm, đạt tương phản `>= 3.2:1` trên mọi bề mặt tối, kể cả dòng đang chọn và dòng cần xem.
- **Ink Text (`text` `#eceef3`, `text-dim` `#9aa0ad`, `text-mute` `#828998`, `cmd-text` `#c3c8d3`):** Phân cấp rõ ràng, mọi cặp chữ đều đạt `>= 4.5:1` WCAG AA.

### Semantic Status
- **Run Green (`run`, `#34d399`):** Chỉ dùng cho trạng thái `Đang chạy`, `Đang khởi động` và số đếm dự án đang chạy.
- **Error Coral (`err` `#f87171`, `danger-bg` `#2a1517`, `danger-line` `#a84e55`, `danger-text` `#fca5a5`):** Chỉ dùng cho trạng thái `Lỗi`, nút `Dừng` và bộ lọc `Chỉ lỗi`.
- **Warn Amber (`warn` `#fbbf24`, `warn-line` `#8c6a14`):** Chỉ dùng cho trạng thái `Cổng … bị chiếm`, thay đổi chưa xem (`.alert`) và số đếm `cần xem`.

### Named Rules
**The Semantic Color Rule.** Xanh lá chỉ cho đang chạy, đỏ chỉ cho lỗi và nút Dừng, vàng hổ phách chỉ cho cổng bị chiếm và thay đổi chưa xem. Điểm nhấn thương hiệu của từng dự án đến từ `project.color`.

**The Color-Plus-Icon Rule.** Không bao giờ truyền đạt trạng thái chỉ bằng màu sắc: mọi nhãn trạng thái đều đi kèm chấm/biểu tượng và chữ tiếng Việt rõ ràng.

## Typography

- **UI Font:** `"Geist", system-ui, "Segoe UI", sans-serif` (weights 400, 500, 600, 700, tự chứa trong `ui/fonts/`).
- **Mono Font:** `"Geist Mono", ui-monospace, "JetBrains Mono", monospace` (weights 400, 500, tự chứa trong `ui/fonts/`).

### Hierarchy
- **Display (`28px`, 700, tracking `-0.02em`):** Tên dự án ở đầu vùng chi tiết.
- **Sidebar Brand (`17px`, 700):** Tiêu đề `Apron` cạnh biểu tượng logo.
- **Sidebar Project Name (`15px`, 600):** Tên dự án trong danh sách sidebar.
- **Body (`14px`, 400–500, line-height `1.5`):** Văn bản chung, nút bấm, trường nhập liệu.
- **Mono (`13.5px`, line-height `22px`):** Cột lệnh trong bảng process và từng dòng log (cao cố định `22px` để virtualize).

### Named Rules
**The Tabular Numbers Rule.** Mọi cột số (cổng, PID, uptime, giờ chạy, số process `2/2`, ô tổng) đều gắn class `.n` (`font-variant-numeric: tabular-nums`).

## Layout

Bố cục hai cột toàn màn hình (`100vw × 100vh`, `overflow: hidden`):
- **Sidebar trái (`288px`, thu gọn còn `248px` khi `<= 1180px`):**
  1. Thanh tiêu đề `Apron` + nút `Chạy tất cả` / `Dừng tất cả`.
  2. Ô tổng 3 cột (`.sum`): `đang chạy`, `đã dừng`, `cần xem`.
  3. Danh sách dự án (`.proj-list`) cuộn dọc khi nhiều dự án.
  4. Nút `+ Thêm dự án` (`.sidebar-add`) ghim ở đáy.
- **Vùng chi tiết phải (`.detail`):**
  1. Đầu trang (`.head`): ô vuông màu dự án (`48px × 48px`) có chữ cái đầu tương phản tự động, tên `28px`, viên thuốc trạng thái, đường dẫn rút gọn `~/...`, và hàng nút chữ + icon (`Mở web`, `Thư mục`, `Chạy lại`, `Dừng`/`Chạy`, `Sửa`) giữ trên một hàng kể cả ở `1024×700`.
  2. Hàng số liệu (`.stats`): 4 ô `Process`, `Cổng`, `Uptime`, `Thư mục`.
  3. Bảng process (`.board`): grid 7 cột khớp giữa `.bh` và `.br` (`82px 92px minmax(120px, 1fr) 96px 76px minmax(170px, 1.1fr) 76px`, thu gọn ở `<= 1180px`), chữ trạng thái dài xuống dòng gọn trong cột mà không đè nút.
  4. Khung log (`.log-wrap`): chiếm toàn bộ chiều cao còn lại (`flex: 1; min-height: 0`).

## Components

### Buttons (`IconButton` & `.btn`)
- **IconButton (`.ib`):** Vuông `32px × 32px`, bo góc `8px`, viền `field-line`, dùng cho mọi nút chỉ có icon (`aria-label` và `title` bắt buộc). Biến thể `.go` (nền sáng `text`, chữ `bg`) cho hành động chạy chính, `.danger` cho nút dừng.
- **Action Button (`.btn`):** Cao `36px` (`34px` ở `<= 1180px`), bo góc `9px`, chứa icon + chữ, dùng ở đầu vùng chi tiết và trong form.
- **Focus:** `outline: 2px solid var(--focus)`, `outline-offset: 2px`.

### Motion
- **Running Dot (`.dot.d-run`):** Nhịp lan tỏa `pulse` 2 giây.
- **New Log Line (`.log-line.new`):** Nền sáng mờ `log-fade` tắt dần trong 1.2 giây cho dòng log mới đến.
- **Reduced Motion:** Cả hai animation tắt hoàn toàn khi `@media (prefers-reduced-motion: reduce)`.

## Do's and Don'ts

### Do:
- **Do** dùng biến CSS từ `tokens.css` cho mọi màu sắc, font và bo góc.
- **Do** dùng `IconButton` cho mọi nút chỉ có icon.
- **Do** kiểm tra hiển thị ở cả `1440×900` và `1024×700` để đảm bảo hàng nút đầu trang không xuống dòng và cột trạng thái không đè nút hành động.

### Don't:
- **Don't** tải font hoặc tài nguyên từ mạng khi chạy; giữ CSP `font-src 'self'`.
- **Don't** truyền đạt trạng thái chỉ bằng màu mà thiếu chữ hoặc biểu tượng.
- **Don't** dùng `auto` tách biệt cho cột của `.bh` và `.br` gây lệch tiêu đề bảng.
