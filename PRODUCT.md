# Product

Doc: APRON-PRODUCT-001    Version: v2    Updated: 2026-12-18 09:13

<!-- impeccable:product-schema 1 -->

## Platform

web

(App desktop Tauri 2 trên Linux/GNOME; UI chạy trong webview nên thiết kế theo nền web.)

## Stack

Rust + Tauri 2 cho backend, Leptos (Rust biên dịch ra WASM) cho UI. Người dùng chọn ngày 2026-12-18.

## Users

Một lập trình viên (chính chủ máy) mỗi ngày chạy song song nhiều dự án dev local: hiện là english-study, kube-dojo, net-dojo, và sẽ thêm dự án khác. App nằm cạnh editor và terminal. Người dùng chủ yếu liếc xem trạng thái, bấm chạy/dừng, rồi đọc log khi có lỗi.

## Product Purpose

Chạy, dừng, chạy lại và theo dõi các dự án dev local bằng một click, không cần mở terminal và nhớ lệnh. Thành công là: mở app, bấm một nút, dự án lên; có lỗi thì thấy ngay process nào lỗi và log của nó.

## Positioning

Điều khiển tới từng process của mỗi dự án (api, web...), có log riêng, cổng riêng, và phát hiện xung đột cổng, mà không phải sửa gì trong repo dự án.

## Operating Context

- Linux (Ubuntu, GNOME), node cài qua nvm; app có thể mở từ icon trong menu ứng dụng.
- Có dự án cần nhiều process chạy song song (english-study: api 4310 + web 5373). Có dự án trùng cổng mặc định (5173).
- App thường mở cạnh editor, đôi khi chỉ còn icon ở khay hệ thống.

## Capabilities and Constraints

- Mỗi dự án gồm nhiều process. Mỗi process có tên, lệnh, thư mục chạy, cổng (để trống thì app tự bắt cổng từ log), biến môi trường, và cờ "chạy cùng dự án".
- Thêm dự án bằng cách chọn thư mục; app gợi ý các script trong `package.json`.
- Cấu hình lưu ở `~/.config/apron/projects.json`. Không ghi file nào vào repo dự án.
- Bố cục chọn: sidebar danh sách dự án, khung chi tiết process và log luôn hiện (phương án C).
- Hành động chỉ dùng icon, không chữ trên nút. Bắt buộc có tooltip và nhãn cho trình đọc màn hình.
- Chưa quyết: tự chạy app khi đăng nhập (mặc định: không).

## Brand Commitments

- Không được trông như giao diện AI làm sẵn. Người dùng đã loại bỏ cụ thể kiểu nền xám zinc + xanh `#3b82f6`.

## Evidence on Hand

- Ba dự án thật cùng lệnh và cổng của chúng; bản Python `apron.py` (trước đây là `devdash.py`) đang chạy được.
- Tên sản phẩm: **Apron** (sân đỗ máy bay, nơi dự án chờ trước khi chạy). Người dùng chọn ngày 2026-12-18, thay tên cũ "devdash". Chưa có logo.

## Product Principles

1. Một click là chạy: hành động thường dùng nhất không bao giờ cách quá một lần bấm.
2. Trạng thái đọc được trong một cái liếc, và không bao giờ chỉ dựa vào màu.
3. Dừng là dừng hết: không để process con giữ cổng.
4. Không đụng vào repo của dự án.

## Accessibility & Inclusion

Nút chỉ có icon nên bắt buộc có tooltip, `aria-label`, focus nhìn thấy được và dùng được bằng bàn phím. Tương phản đạt WCAG AA ở cả theme sáng và tối.
