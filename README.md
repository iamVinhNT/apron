# Apron

Apron là app desktop trên Linux để chạy, dừng và theo dõi các dự án dev local bằng một click. Mỗi dự án có thể có nhiều process (ví dụ api và web); mỗi process có lệnh, cổng, log riêng.

Tên lấy từ "apron", sân đỗ máy bay: nơi dự án chờ trước khi cất cánh.

## Trạng thái

Đang phát triển bản Rust + Tauri 2 + Leptos. Thiết kế và spec:

- `PRODUCT.md`: mô tả sản phẩm.
- `docs/specs/2026-12-18-apron-design.md`: thiết kế hệ thống (đã duyệt).
- `docs/specs/2026-12-18-apron-tauri.md`: spec và acceptance criteria.
- `docs/design/gate-sketch.html`: bản vẽ giao diện đã chọn.

## Bản prototype Python

`apron.py` là bản chạy được hiện tại, chỉ cần Python 3 (không cần cài thêm gì):

```sh
python3 apron.py   # mở http://127.0.0.1:4999
```

Danh sách dự án nằm trong khối `PROJECTS` ở đầu file.
