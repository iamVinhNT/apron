---
name: Apron
description: Thế giới hình ảnh thẻ lên máy bay và bảng cửa ra cho trình quản lý dự án dev local.
colors:
  board-bg: "#141414"
  deep-surface: "#0d0d0d"
  panel: "#1c1c1c"
  panel-raised: "#262626"
  line: "#2a2a2a"
  line-strong: "#222"
  field-line: "#6a6a6a"
  text-primary: "#f2f2f2"
  text-dim: "#a0a0a0"
  text-mute: "#8a8a8a"
  pass-bg: "#f2f2f2"
  pass-text: "#141414"
  pass-mute: "#6a6a6a"
  pass-btn: "#e0e0e0"
  pass-perf: "#b8b8b8"
  alert-amber: "#ffb000"
  alert-text: "#141414"
  status-run: "#7dd99a"
  status-run-pass: "#1a7a42"
  status-err: "#ff8a80"
  log-text: "#d6d6d6"
typography:
  display:
    fontFamily: "system-ui, \"Segoe UI\", sans-serif"
    fontSize: "26px"
    fontWeight: 700
    lineHeight: 1.1
    letterSpacing: "-0.3px"
  headline:
    fontFamily: "system-ui, \"Segoe UI\", sans-serif"
    fontSize: "18px"
    fontWeight: 700
    lineHeight: 1.45
  title:
    fontFamily: "system-ui, \"Segoe UI\", sans-serif"
    fontSize: "15px"
    fontWeight: 650
    lineHeight: 1.45
  body:
    fontFamily: "system-ui, \"Segoe UI\", sans-serif"
    fontSize: "14px"
    fontWeight: 400
    lineHeight: 1.45
  label:
    fontFamily: "system-ui, \"Segoe UI\", sans-serif"
    fontSize: "10.5px"
    fontWeight: 400
    letterSpacing: "0.1em"
  mono:
    fontFamily: "ui-monospace, \"JetBrains Mono\", \"DejaVu Sans Mono\", monospace"
    fontSize: "12.5px"
    lineHeight: "22px"
rounded:
  sm: "4px"
  md: "8px"
  lg: "10px"
spacing:
  xs: "6px"
  sm: "8px"
  md: "14px"
  lg: "20px"
components:
  icon-button:
    backgroundColor: "{colors.panel-raised}"
    textColor: "{colors.text-primary}"
    rounded: "{rounded.sm}"
    size: "34px"
  icon-button-primary:
    backgroundColor: "{colors.text-primary}"
    textColor: "{colors.board-bg}"
    rounded: "{rounded.sm}"
    size: "34px"
  boarding-pass:
    backgroundColor: "{colors.pass-bg}"
    textColor: "{colors.pass-text}"
    rounded: "{rounded.lg}"
    padding: "16px 20px"
  board-table:
    backgroundColor: "{colors.panel}"
    textColor: "{colors.text-primary}"
    rounded: "{rounded.md}"
    padding: "9px 16px"
  log-viewer:
    backgroundColor: "{colors.deep-surface}"
    textColor: "{colors.log-text}"
    rounded: "{rounded.md}"
    padding: "10px 16px"
---

# Design System: Apron

## Overview

**Creative North Star: "Thẻ lên máy bay + bảng cửa ra"**

Apron lấy cảm hứng từ bảng điện tử cửa ra sân bay và tấm thẻ lên máy bay bằng giấy sáng. Phần lớn màn hình là nền tối của bảng thông tin chuyến bay (`board-bg`), nơi danh sách process và dòng log chạy liên tục ở mật độ cao để lập trình viên liếc qua là nắm được trạng thái ngay lập tức. Ở trên cùng khung chi tiết, thẻ dự án đang chọn nổi bật trên nền sáng (`pass-bg`) với đường rạch đục lỗ chia phần thân thẻ và phần cuống vé bên phải.

Hệ thống từ chối dứt khoát phong cách dashboard xám zinc kèm nút xanh `#3b82f6` thường thấy ở giao diện mẫu. Mọi thành phần đều phục vụ thao tác một chạm: hành động chính dùng icon kèm tooltip và `aria-label`, trạng thái luôn có cả icon lẫn chữ, và chỉ duy nhất một màu nhấn hổ phách được giữ cho thay đổi chưa xem.

**Key Characteristics:**
- Tương phản rõ giữa nền tối bảng thông tin và thẻ lên máy bay nền sáng.
- Số liệu kỹ thuật (cổng, PID, uptime, giờ chạy) luôn dùng `tabular-nums`.
- Màu nhấn `#ffb000` (`alert-amber`) chỉ xuất hiện khi có thay đổi trạng thái chưa xem.
- Thao tác nhanh bằng các nút icon vuông `34px × 34px` có focus ring rõ ràng.

## Colors

Bảng màu tối độ tương phản cao kết hợp một bề mặt thẻ sáng và một màu cảnh báo duy nhất.

### Primary
- **Amber Signal** (`alert-amber`): Màu nhấn duy nhất của toàn app. Chỉ dùng làm nền cho dòng dự án ở sidebar và dòng process trên bảng khi có lỗi mới hoặc cổng vừa bị chiếm mà người dùng chưa mở dự án đó.

### Neutral
- **Board Charcoal** (`board-bg`): Nền chính của khung chi tiết bên phải và nền khối lệnh trên cuống thẻ.
- **Tarmac Deep** (`deep-surface`): Nền cho sidebar bên trái, vùng cuộn log, và các ô nhập liệu trong form.
- **Panel Slate** (`panel`): Nền bảng process (`.board`) và hộp thoại form.
- **Panel Raised** (`panel-raised`): Nền hàng tiêu đề bảng, nút icon mặc định, tab chưa chọn, và dòng dự án đang chọn ở sidebar.
- **Paper Pass** (`pass-bg`): Nền thẻ lên máy bay và nền nút hành động chính (`Chạy`, `Mở web`, `Lưu`).
- **Ink Text** (`text-primary`, `pass-text`, `alert-text`): Chữ chính trên nền tối (`text-primary`) và chữ tối trên nền thẻ sáng / nền hổ phách.
- **Dim & Mute** (`text-dim`, `text-mute`, `pass-mute`): Nhãn phụ, dòng lệnh, tiêu đề cột bảng (`text-dim` trên `panel-raised` đạt 5.81:1 WCAG AA), và nhãn viết hoa trên thẻ sáng (`pass-mute` đạt 4.87:1).

### Semantic
- **Run Green** (`status-run` trên nền tối, `status-run-pass` trên nền thẻ sáng): Trạng thái `Đang chạy` và `Đang khởi động`, luôn đi kèm icon `Running`.
- **Error Coral** (`status-err`): Trạng thái `Lỗi`, viền cảnh báo lỗi, và nút bật bộ lọc `Chỉ lỗi`.

### Named Rules
**The One-Accent Rule.** Màu `alert-amber` (`#ffb000`) chỉ được dùng cho trạng thái chưa xem (`.alert`). Không dùng màu này cho nút bấm thông thường, tiêu đề, cảnh báo đã xem, hay trang trí.

**The Color-Plus-Icon Rule.** Không bao giờ truyền đạt trạng thái chỉ bằng màu sắc: mọi nhãn trạng thái đều đi kèm `Icon` và chữ tiếng Việt rõ ràng.

## Typography

**Display & UI Font:** `system-ui, "Segoe UI", sans-serif`
**Mono Font:** `ui-monospace, "JetBrains Mono", "DejaVu Sans Mono", monospace`

**Character:** Chữ giao diện hệ thống rõ nét, gọn gàng cho nhãn và tiêu đề; font monospace dành riêng cho lệnh khởi chạy, đường dẫn thư mục, biến môi trường và log.

### Hierarchy
- **Display** (700, `26px`, line-height `1.1`, tracking `-0.3px`): Tên dự án trên thẻ lên máy bay và các ô số lớn (cổng, số process, uptime).
- **Headline** (700, `18px`, line-height `1.45`): Tiêu đề "Apron" trên sidebar và tiêu đề hộp thoại form.
- **Title** (650, `15px`, line-height `1.45`): Tên dự án trong danh sách sidebar.
- **Body** (400, `14px`, line-height `1.45`): Văn bản chung và trạng thái trên bảng.
- **Label** (400, `10.5px`, tracking `0.1em`, `uppercase`): Nhãn cột bảng (`.bh.lb`) và nhãn ô dữ liệu trên thẻ lên máy bay (`.lb`).
- **Mono** (400, `11px`–`12.5px`, line-height `1.35`–`22px`): Khối lệnh khởi chạy trên cuống thẻ (`11px`), cột lệnh trên bảng (`12.5px`), và từng dòng trong log viewer (`12.5px`, cao cố định `22px` để virtualize).

### Named Rules
**The Tabular Numbers Rule.** Mọi cột số gồm cổng, PID, uptime, giờ chạy và số process (`1/2`) đều gắn class `.n` (`font-variant-numeric: tabular-nums`) để không bị rung khi cập nhật từng giây.

## Layout

Bố cục chia hai cột toàn màn hình (`100vw × 100vh`, `overflow: hidden`):
- **Sidebar trái:** Rộng cố định `300px` (`250px` khi màn hình `<= 1120px`), chứa tiêu đề + nút `Chạy tất cả` / `Dừng tất cả`, danh sách dự án cuộn dọc, và nút `+` thêm dự án ghim ở đáy.
- **Khung chi tiết phải (`.detail`):** Chiếm phần còn lại (`flex: 1; min-width: 0`), xếp dọc với `gap: 14px`, padding `20px 26px` (`14px 18px` khi `<= 1120px`):
  1. Thẻ lên máy bay (`.pass`) ở trên cùng (`flex-shrink: 0`), gồm phần thân linh hoạt và cuống vé bên phải rộng `260px` (`234px` khi `<= 1120px`).
  2. Bảng process (`.board`) ở giữa (`flex-shrink: 0`), dùng grid cố định 7 cột (`76px 88px minmax(120px, 1fr) 116px 72px 156px 76px`, thu gọn còn `70px 76px minmax(90px, 1fr) 108px 64px 136px 74px` khi `<= 1120px`) để tiêu đề `.bh` và từng hàng `.br` khớp từng pixel.
  3. Log viewer (`.log-wrap`) chiếm toàn bộ chiều cao còn lại (`flex: 1; min-height: 0`).

## Elevation & Depth

Giao diện sử dụng **phân lớp bề mặt phẳng (tonal layering)** thay vì đổ bóng, trừ hai thành phần nổi:
- Hộp thoại form modal (`.form-dialog`) dùng `box-shadow: 0 20px 50px rgba(0, 0, 0, 0.65)` trên nền tối mờ `rgba(0, 0, 0, 0.72)`.
- Nút nổi `Cuộn tới cuối` (`.scroll-end-btn`) dùng `box-shadow: 0 4px 12px rgba(0, 0, 0, 0.45)` để tách khỏi dòng log đang chạy bên dưới.

Vạch phân cách dùng đường mảnh `1px solid` (`line`, `line-strong`). Viền ô nhập liệu (`.log-search`, input, textarea, select) dùng `field-line` (`#6a6a6a`, đạt ≥ 3:1 trên `panel` `#1c1c1c` và `board-bg` `#141414` theo WCAG 1.4.11). Cuống thẻ lên máy bay tách khỏi thân thẻ bằng đường cắt đục lỗ `2px dashed` (`pass-perf`).

## Shapes

- **Bo góc nhỏ (`4px`, `rounded.sm`):** Nút icon `.ib`, tab log `.tab`, ô nhập tìm kiếm, ô nhập form, khối lệnh trên cuống thẻ.
- **Bo góc vừa (`8px`, `rounded.md`):** Bảng process `.board`, khung log `.log`, khung danh sách process trong form.
- **Bo góc lớn (`10px`, `rounded.lg`):** Thẻ lên máy bay `.pass` và hộp thoại `.form-dialog`.
- **Hình tròn (`50%`):** Chấm màu nhận diện dự án (`8px`) và nút chọn màu trong form (`24px`).

## Components

### Buttons (`IconButton`)
- **Shape:** Vuông `34px × 34px`, bo góc `4px` (`rounded.sm`).
- **Default:** Nền `panel-raised`, icon `18px × 18px` màu `text-primary`.
- **Primary (`.ib.go`):** Nền sáng `text-primary` chữ tối `board-bg` (hoặc nền tối `board-bg` chữ sáng trên thẻ lên máy bay).
- **Focus:** `outline: 2px solid` (`focus` trên nền tối, `alert-text` trên thẻ sáng và dòng `.alert`), `outline-offset: 2px`.
- **Accessibility:** Bắt buộc có cả `aria-label` và `title` (kèm phím tắt nếu có).

### Boarding Pass (`.pass`)
- **Container:** Nền sáng `pass-bg`, chữ tối `pass-text`, bo góc `10px`.
- **Cells:** Mỗi process có cổng hiện một ô riêng (`Cổng api`, `Cổng web`), đi kèm `Process`, `Uptime`, `Thư mục`.
- **Stub (`.pass-stub`):** Khối `Lệnh khởi chạy` liệt kê mỗi process một dòng có nhãn tên (`api: ...`, `web: ...`), bên dưới là hàng nút hành động giữ trên một hàng duy nhất kể cả ở `1024×700`.

### Departures Board (`.board`)
- **Rows:** Xếp process đang chạy lên trước theo giờ chạy, process dừng ở dưới. Khi process không chạy, cột `Giờ chạy` hiện `—`.
- **Port Cell:** `white-space: nowrap` để nhiều cổng (`4000 · 5173`) luôn nằm trên một dòng.
- **Alert Row (`.br.alert`):** Đổi nền sang `alert-amber` tại chỗ mà không nhảy vị trí hàng.

### Log Viewer (`.log-wrap`)
- **Tabs:** `role="tablist"` hỗ trợ phím mũi tên trái/phải, `Home`, `End`.
- **Toolbar:** Ô tìm kiếm (`Ctrl+F`, `Escape` để xóa), nút bật `Chỉ lỗi` (`aria-pressed`, lọc `stderr` và từ khóa lỗi thật, bỏ qua chuỗi kiểu `Found 0 errors`), nút sao chép và xóa log.
- **Viewport:** Virtualized theo chiều cao dòng `22px`, có `tabindex="0"` để cuộn bằng bàn phím, và tự dừng cuộn khi người dùng cuộn lên.

### Project Form (`.form-dialog`)
- **Modal:** `role="dialog"`, `aria-modal="true"`, giữ vòng `Tab` bên trong, `Escape` để đóng, tự trả focus về phần tử mở form khi đóng.
- **Validation:** Báo lỗi trực tiếp dưới từng trường (`aria-invalid`, `aria-describedby`); cảnh báo trùng cổng hiện ngay dưới ô cổng mà vẫn cho lưu.

## Do's and Don'ts

### Do:
- **Do** dùng biến CSS từ `tokens.css` cho mọi màu sắc, font, và bo góc.
- **Do** truyền mọi nút chỉ có icon qua component `IconButton` để đảm bảo có `aria-label`, `title` và kích thước `34px`.
- **Do** giữ mọi nút hành động trong `.pass-acts` trên một dòng và cột cổng trên bảng không xuống dòng ở `1024×700`.

### Don't:
- **Don't** dùng `#ffb000` (`alert-amber`) cho bất kỳ mục đích nào khác ngoài thay đổi chưa xem.
- **Don't** gộp lệnh của nhiều process bằng ` & ` khiến người dùng hiểu nhầm Apron chạy một lệnh shell chung.
- **Don't** dùng `auto` cho các cột grid tách biệt giữa `.bh` và `.br` gây lệch tiêu đề bảng.
- **Don't** biến giao diện thành nền xám zinc với nút nhấn xanh `#3b82f6`.
