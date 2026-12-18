# Apron: thiết kế hệ thống

Doc: APRON-DESIGN-001    Version: v3    Updated: 2026-12-18 09:15
Status: approved    Type: design    Owner: Claude (lead)    Approved by: người dùng, 2026-12-18

## Ý định

Apron là app desktop (Linux) để chạy, dừng, chạy lại và theo dõi các dự án dev local bằng một click. Người dùng là một lập trình viên mỗi ngày chạy song song nhiều dự án (hiện tại: english-study, kube-dojo, net-dojo). Bản Python `apron.py` đã chứng minh nhu cầu, nhưng là trang web có danh sách dự án cố định trong code, log không màu, không báo khi dự án chết, và không biết process nào đang chiếm cổng.

Tên "Apron" là sân đỗ máy bay: nơi dự án chờ trước khi "cất cánh".

## Mục tiêu

- Thêm, sửa, xóa dự án ngay trong app.
- Cấu hình từng process: lệnh, thư mục, cổng, biến môi trường.
- Chạy, dừng, chạy lại theo dự án hoặc theo từng process; mở web; xem log.
- Một màn hình quản lý: danh sách dự án + chi tiết dự án đang chọn.
- Thao tác chỉ bằng icon, không có chữ trên nút.

## Không làm (non-goals)

- Windows, macOS.
- Tự restart khi crash, thứ tự phụ thuộc giữa dự án, quản lý Docker.
- Auto-update, ký gói, AppImage.
- Đo CPU/RAM của process.

## Thất bại dù chạy được (anti-goals)

- Trông như giao diện AI làm sẵn (nền xám zinc + nút xanh `#3b82f6`).
- Bấm Dừng mà process con vẫn giữ cổng.
- Phải sửa file trong repo của dự án để Apron chạy được.
- Nút chỉ có icon nhưng không có tooltip, nhãn cho trình đọc màn hình, hoặc không dùng được bằng bàn phím.

## Ràng buộc

- Rust stable 1.96, Tauri 2, UI bằng Leptos (CSR, build bằng `trunk`).
- Linux GNOME; node cài qua nvm, nên lệnh dự án phải chạy với PATH của login shell, kể cả khi mở app từ icon.
- Không ghi gì vào repo dự án. Cấu hình ở `~/.config/apron/projects.json`.
- english-study web chạy cổng 5373, vì kube-dojo đã giữ 5173 với `strictPort`.

## Các phương án đã cân nhắc

| Quyết định | Phương án | Chọn | Lý do |
|---|---|---|---|
| Mô hình dự án | A: 1 dự án = 1 lệnh. B: 1 dự án = nhiều process | **B** (người dùng chọn) | english-study cần api + web chạy song song, log tách riêng, restart riêng |
| Bố cục | A: bảng. B: thẻ. C: danh sách + chi tiết | **C** (người dùng chọn) | Chỗ cho nút từng process và log luôn hiện |
| Stack UI | TS thuần, React + Tailwind, Leptos | **Leptos** (người dùng chọn) | Cả app một ngôn ngữ, dùng chung kiểu dữ liệu giữa backend và UI |
| Thế giới hình ảnh | 3 vòng bốc thăm impeccable (9 hướng có bản vẽ) | **Thẻ lên máy bay + bảng cửa ra** (người dùng chọn) | Thay đổi trạng thái sáng lên cho tới khi được xem; thẻ chia ô đọc nhanh |
| Tên | Cổng, Gateboard, Apron... | **Apron** (người dùng chọn) | Hợp thế giới sân bay; crates.io còn trống |

Bản vẽ được chọn: `.impeccable/mocks/decision/r2-gate.html`. Ảnh chuẩn độ hoàn thiện: `.impeccable/mocks/decision/ref/board.png`, `hero.png`.

## Mô hình dữ liệu (đã chốt)

```
Project  { id, name, root_dir, color, web_url?, processes: [Process] }
Process  { id, name, command, cwd? (mặc định root_dir), ports: [u16] (có thể rỗng),
           env: {KEY: VALUE}, start_with_project: bool }
```

- Cổng để trống: app tự bắt cổng từ log (dòng dạng `http://127.0.0.1:5373`).
- `start_with_project = false`: process chỉ chạy khi bấm riêng (ví dụ `seed`, `test:e2e`).
- Lần đầu chạy, app tạo file cấu hình với 3 dự án hiện có. english-study tách thành 2 process: `api` (`npm run dev:server`, cổng 4310) và `web` (`npm run dev:web -- --port 5373 --strictPort`, cổng 5373). kube-dojo và net-dojo mỗi dự án 1 process `dev` (`npm run dev`), cổng 4000·5173 và 4100·5273, vì repo của chúng tự chạy api + web bằng `concurrently`. *(Quyết định của Claude.)*
- Cổng không có vai trò. Thẻ lên máy bay hiện cổng theo từng process (ví dụ "api 4310", "web 5373"). Nút Mở web dùng `web_url`; nếu trống thì dùng cổng cuối của process đầu tiên. *(Quyết định của Claude.)*
- `color` là chấm màu nhỏ cạnh tên dự án ở sidebar và trên thẻ, để nhận ra dự án nhanh. Đây không phải màu nhấn; màu nhấn duy nhất vẫn là `#ffb000`. *(Quyết định của Claude.)*

Trạng thái process: Đã dừng, Đang khởi động, Đang chạy, Hoàn tất, Lỗi (kèm mã thoát), Cổng bị chiếm (kèm PID và tên process ngoài). Trạng thái dự án gộp từ các process, ví dụ "1/2". *(Các quy tắc dưới đây là quyết định của Claude.)*

- **Đang khởi động → Đang chạy:** khi mọi cổng khai báo đã nghe. Process không khai báo cổng: khi bắt được cổng từ log, hoặc sau 3 giây vẫn sống.
- **Hoàn tất:** thoát mã 0 (ví dụ `seed`). Không báo lỗi.
- **Lỗi:** thoát mã khác 0 mà không phải do người dùng bấm Dừng. Dừng bởi người dùng (SIGTERM/SIGKILL) thì về Đã dừng.
- **Cổng bị chiếm:** app kiểm tra cổng của dự án đang dừng mỗi 2 giây, như bản Python. Khi cổng vừa bị process ngoài chiếm, dòng sáng `#ffb000`, nhưng không bắn thông báo desktop. Thông báo desktop chỉ dành cho process chết.

## Giao diện

### Thế giới hình ảnh: thẻ lên máy bay + bảng cửa ra

- **Màu:** nền bảng `#141414`, panel `#1c1c1c` / `#262626`, chữ `#f2f2f2`, thẻ sáng `#f2f2f2` chữ `#141414`. Một màu cảnh báo duy nhất `#ffb000`, chỉ dùng cho thay đổi chưa xem. Màu trạng thái chạy: xanh lá dịu, chỉ đi kèm icon.
- **Chữ:** font hệ thống cho giao diện; số (cổng, PID, uptime) dùng tabular; nhãn nhỏ viết hoa, giãn chữ; lệnh và log dùng mono.
- **Nét đặc trưng:** khi trạng thái một process đổi mà người dùng chưa nhìn thấy, dòng dự án ở sidebar và dòng process trên bảng sáng nền `#ffb000`. Màu này giữ nguyên tới khi người dùng mở dự án đó. Dòng không biến mất hay nhảy chỗ; nó đổi tại chỗ.

### Bố cục (theo bản vẽ đã chọn)

- **Sidebar trái:** "Apron", nút chạy tất cả / dừng tất cả. Danh sách dự án: tên, số process đang chạy, trạng thái (icon + chữ). Dưới cùng là nút thêm dự án.
- **Thẻ lên máy bay (đầu khung phải):** tên dự án + icon trạng thái. Các ô: cổng web, cổng api, số process, uptime, thư mục. Cuống vé bên phải: lệnh khởi chạy (khối mono) và các nút dừng, chạy lại, mở web, mở thư mục, sửa.
- **Bảng process:** cột giờ chạy, process, lệnh, cổng, PID, trạng thái, nút dừng/chạy lại. Xếp theo giờ chạy.
- **Log:** tab Tất cả | từng process. Màu ANSI, tìm kiếm (Ctrl+F), lọc chỉ lỗi, tạm dừng cuộn, copy, xóa. Giữ tối đa 5000 dòng mỗi process.

### Icon và khả năng tiếp cận

Bộ icon: chạy, dừng, chạy lại, mở web, thư mục, sửa, thêm, xóa, log; trạng thái: đang chạy, lỗi, đã dừng, cảnh báo. Mọi nút icon có tooltip và `aria-label`, focus nhìn thấy được, dùng được bằng bàn phím. Trạng thái luôn có icon + chữ. Tương phản đạt WCAG AA.

## Luồng chính

- **Thêm dự án:** chọn thư mục. Nếu có `package.json`, app liệt kê script để tick thành process. Nhập cổng (tùy chọn). Nếu cổng trùng dự án khác, form cảnh báo ngay. Lưu bị chặn khi thư mục không tồn tại, tên trùng, không có process, hoặc cổng ngoài 1–65535.
- **Chạy:** trước khi chạy, kiểm tra cổng. Nếu cổng bị process ngoài chiếm, hiện PID + tên và hỏi có dừng process đó không.
- **Dừng:** SIGTERM cả process group; sau 8 giây còn sống thì SIGKILL.
- **Process chết:** trạng thái Lỗi kèm mã thoát, giữ log cuối, bắn thông báo desktop một lần, dòng sáng `#ffb000` tới khi được xem.
- **Khay hệ thống:** đóng cửa sổ thì ẩn xuống khay (máy đã bật extension `ubuntu-appindicators`; nếu không tạo được icon khay, đóng cửa sổ sẽ thoát app sau khi dừng mọi process, để không mất cửa sổ). Menu: mở Apron, chạy/dừng từng dự án, chạy/dừng tất cả, thoát. Thoát thì dừng mọi process trước. Chỉ một instance; mở lần hai thì focus cửa sổ đang có.
- **Sửa dự án:** sửa được khi đang chạy; thay đổi áp dụng ở lần chạy lại kế tiếp, và app hiện nhắc "chạy lại để áp dụng". **Xóa dự án:** phải dừng trước, và có hỏi xác nhận. *(Quyết định của Claude.)*
- **Process mồ côi:** app ghi PID group đang chạy vào `~/.config/apron/state.json`. Nếu Apron bị tắt đột ngột, lần mở sau sẽ nhận lại các group còn sống, hiện là Đang chạy kèm ghi chú "từ phiên trước, không có log", và vẫn Dừng được. *(Quyết định của Claude.)*

## Kiến trúc (hướng dẫn cho người dựng)

- **Backend Rust:**
  - `config`: đọc, ghi, kiểm tra hợp lệ file JSON, tạo dữ liệu mẫu lần đầu.
  - `runner`: spawn process trong process group riêng, dừng cả group, theo dõi mã thoát.
  - `logs`: ring buffer theo process, đẩy lên UI qua Tauri Channel.
  - `ports`: kiểm tra cổng bận, tìm PID đang chiếm, bắt cổng từ log.
  - `shell_env`: lấy PATH từ login shell một lần lúc khởi động.
  - `commands`: lệnh Tauri; nhận id dự án/process, không bao giờ nhận lệnh shell từ UI.
  - Tray, single-instance, notification, opener, dialog: plugin Tauri chính thức.
- **Frontend Leptos:** sidebar, thẻ, bảng, log viewer, form thêm/sửa. Dùng chung struct với backend qua một crate `shared`.

## Bàn giao

- Gói `.deb` (`npm run tauri build -- --bundles deb`); cài vào thì có icon Apron trong menu ứng dụng.
- `apron.py` giữ nguyên tới khi bản Tauri đạt hết acceptance criteria; chỉ xóa khi người dùng đồng ý. Không chuyển log hay cấu hình từ bản Python.

## Để người dựng tự quyết

Tên crate và module cụ thể; cách vẽ icon (SVG inline); thư viện parse ANSI (hoặc tự viết); cách đọc PID chiếm cổng (`/proc/net/tcp` hoặc gọi `ss`); bố cục khi cửa sổ hẹp.

## Câu hỏi còn mở

- Tự chạy app khi đăng nhập: mặc định không.
