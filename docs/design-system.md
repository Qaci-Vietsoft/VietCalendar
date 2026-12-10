# VietSoft Design System — Ánh xạ cho VietCalendar Desktop (egui)

Tài liệu này ghi ngắn gọn cách các token và thành phần của **VietSoft Design System** (`VietSoft.zip` + `V-Launcher — layout desktop.html`) được ánh xạ vào ứng dụng desktop `apps/desktop` (Rust + `egui` 0.37), cũng như những điểm `egui` không hỗ trợ trực tiếp và cách đã xử lý.

## 1. Bảng ánh xạ Token

### Màu sắc (`apps/desktop/src/theme.rs`)

| VietSoft token | Sáng | Tối | Trường Rust (`ThemeTokens`) | Nơi áp dụng |
| --- | --- | --- | --- | --- |
| `--vs-bg` | `#f5f5f7` | `#000000` | `tokens.bg` | Nền trang (`CentralPanel`, màn đăng nhập), nền ô nhập (`TextEdit`), khung con trong danh sách |
| `--vs-card` | `#ffffff` | `#1c1c1e` | `tokens.card` | Thẻ lịch chính, thanh trên cùng (Topbar), thanh bên (Sidebar), hộp thoại, menu thả |
| `--vs-heading` | `#1d1d1f` | `#f5f5f7` | `tokens.heading` | Tiêu đề thương hiệu, tiêu đề tháng/kỳ, tên mục đang chọn (chế độ tối), chữ nút phụ |
| `--vs-fg` | `#3a3a3c` | `#d1d1d6` | `tokens.fg` | Chữ thân mặc định, nhãn mục menu, chữ trên nền `vs-card`/`vs-bg` |
| `--vs-muted` | `#efeff2` | `#2c2c2e` | `tokens.muted_bg` | Nền nút phụ (`Secondary`), nền hover nút icon và mục menu |
| `--vs-muted-fg` | `#626267` | `#a1a1a6` | `tokens.muted_fg` | Chữ phụ, gợi ý, ngày âm lịch, nhãn bảng, icon trung tính |
| `--vs-border` | `#e0e0e5` | `#38383a` | `tokens.border` | Viền 1px của thẻ, ô nhập, Topbar, Sidebar, lưới lịch |
| `--vs-primary-strong` / `--vs-cta` | `#4338ca` | `#5e5ce6` | `tokens.primary_strong`, `tokens.cta` | Nút CTA chính (`+ Tạo`, `Lưu`, `Đăng nhập bằng F-Eco`), chip đang chọn, vòng tròn ngày hôm nay |
| `--vs-cta-hover` | `#3730a3` | `#4b49d1` | `tokens.cta_hover` | Trạng thái hover của nút CTA |
| `--vs-on-primary` / `--vs-on-cta` | `#ffffff` | `#ffffff` | `tokens.on_primary`, `tokens.on_cta` | Chữ và icon trên nền chàm `vs-primary-strong` / `vs-cta` |
| `--vs-primary` | `#5b5bd6` | `#8e8cf5` | `tokens.primary` | Viền hover/focus của ô nhập, nút chọn chế độ xem |
| `--vs-secondary` | `#6366f1` | `#a5a4f7` | `tokens.secondary` | Viền hover ô nhập; màu link và vạch mục đang chọn ở chế độ tối (`tokens.link_color()`, `tokens.active_nav_indicator()`) |
| `--vs-ring` | `#4338ca` | `#a5a4f7` | `tokens.ring` | Vòng focus bàn phím trên nút và ô chọn |
| `--vs-danger` / `--vs-danger-fg` | `#dc2626` / `#b91c1c` | `#dc2626` / `#fca5a5` | `tokens.danger`, `tokens.danger_fg` | Chấm chưa đọc trên chuông, vạch giờ hiện tại, nút `Xóa` / `Đăng xuất`, chữ lỗi |
| `--vs-ok-bg` / `--vs-ok-fg` | `#e8f5ec` / `#166534` | `#163a24` / `#bbf7d0` | `tokens.ok_bg`, `tokens.ok_fg` | `vs_badge(Ok)`, `vs_message(Ok)` (ví dụ trạng thái xuất/nhập `.ics` thành công) |
| `--vs-wait-bg` / `--vs-wait-fg` + `--warn-line` | `#fdf3dc` / `#8a4b08` / `#f59e0b` | `#3d2a06` / `#fde68a` / `#f59e0b` | `tokens.wait_bg`, `tokens.wait_fg`, `tokens.warn_line` | `vs_message(Warn)` (ngoại tuyến, chờ đồng bộ, cảnh báo trùng phòng) |
| `--vs-bad-bg` / `--vs-bad-fg` | `#fdecec` / `#991b1b` | `#3f1010` / `#fecaca` | `tokens.bad_bg`, `tokens.bad_fg` | `vs_badge(Error)` (`Đang bận`), `vs_message(Error)` (lỗi kết nối, xung đột 409) |
| `--vs-info-bg` / `--vs-info-fg` | `#ececfb` / `#3730a3` | `#25244a` / `#d6d5fb` | `tokens.info_bg`, `tokens.info_fg` | `vs_message(Info)` (đang tải lịch), avatar người dùng, ngày đang chọn ở lịch nhỏ |

> **Màu lịch người dùng** (`cal_jade`, `cal_indigo`, `cal_terracotta`, `cal_plum`, `cal_ocean`, `cal_olive`) được giữ nguyên theo quy ước riêng của VietCalendar.

### Chữ, khoảng cách, bo góc, bố cục, chuyển động (`apps/desktop/src/fonts.rs`, `theme.rs`)

- **Font**: Nhúng trực tiếp **Be Vietnam Pro** (SIL OFL 1.1, kèm tệp giấy phép `apps/desktop/assets/fonts/OFL-be-vietnam-pro.txt`) với 4 độ đậm `400` (`Regular`), `500` (`Medium`), `700` (`Bold`), `800` (`ExtraBold`), hỗ trợ đầy đủ dấu tiếng Việt.
- **Bo góc (`ds::*`)**: `R_SM = 8`, `R = 12`, `R_LG = 20`, `R_XL = 28`, `R_PILL = 255`.
- **Khoảng cách**: `PAD = 32`, `GAP = 16`, `PAD_COMPACT = 20`, `GAP_COMPACT = 10`.
- **Kích thước tương tác**: vùng bấm tối thiểu `TAP_TARGET = 44px` trên Topbar; nút CTA & nút biểu mẫu `CONTROL_HEIGHT = 48px`; chip lọc `CHIP_HEIGHT = 40px` (hoặc bản gọn `32px` trong popover).
- **Chuyển động**: `DUR_FAST = 150ms`, `DUR = 220ms`, `DUR_SLOW = 400ms`.
- **Icon & Logo**: `apps/desktop/src/icons.rs` vẽ icon nét `2px` khung `24×24` theo chuẩn Lucide; logo `VietCalendar.svg` của design system dùng cho icon cửa sổ/gói F-Eco (`vietcalendar-icon.svg`, `vietcalendar-icon-128.png`) và vẽ vector trực tiếp (`paint_vietcalendar_logo`) ở Topbar (36×36) và màn đăng nhập.
- **Thành phần dùng chung (`apps/desktop/src/widgets/vs.rs`)**: `vs_button`, `vs_chip`, `vs_badge`, `vs_message`, `vs_dialog_frame`, `vs_menu_frame`.

## 2. Những điểm design system web chưa áp trực tiếp được cho egui và cách xử lý

1. **Tệp font `.woff2` tách `unicode-range`**: `egui` (`ab_glyph`) chỉ đọc trực tiếp `.ttf`/`.otf`, không giải mã `.woff2` và không hỗ trợ `unicode-range`. **Cách xử lý**: nhúng 4 tệp `.ttf` đầy đủ (Latin + Latin-ext + Vietnamese) của Be Vietnam Pro bản chính thức (SIL OFL 1.1) kèm giấy phép trong `apps/desktop/assets/fonts/`.
2. **`prefers-reduced-motion` của hệ điều hành**: `egui` 0.37 chưa tự đọc cài đặt giảm chuyển động từ OS. **Cách xử lý**: dùng hàm `anim_duration(ctx, ds::DUR_FAST)` đọc biến môi trường `VIETCALENDAR_REDUCE_MOTION=1` để đặt `style.animation_time = 0.0` và tắt toàn bộ animation cục bộ.
3. **`backdrop-filter: blur(...)` trên Topbar và bóng đa lớp (`--vs-shadow`)**: `egui` không hỗ trợ làm mờ nền phía sau panel và chỉ hỗ trợ một lớp `egui::Shadow` đơn. **Cách xử lý**: Topbar dùng nền đặc `vs-card` kèm viền đáy `1px vs-border` (giống layout desktop trong `V-Launcher — layout desktop.html`); menu thả/hộp thoại dùng một lớp bóng `--menu-shadow` ở chế độ Sáng và `Shadow::NONE` ở chế độ Tối.
4. **Đường cong `cubic-bezier` (`--ease`, `--ease-back`), `letter-spacing` âm và `text-wrap: balance`**: `egui` dùng nội suy tuyến tính/mượt mặc định và chưa hỗ trợ giãn chữ âm hay cân dòng tự động. **Cách xử lý**: giữ đúng thời lượng `150ms`/`220ms`, dùng đúng độ đậm `700`/`800` của Be Vietnam Pro để tạo phân cấp tiêu đề rõ ràng.
5. **Chiều cao Topbar trên cửa sổ desktop `1280×800`**: `--topbar-height` bản web Store là `76px`; trên ứng dụng lịch desktop, dùng `64px` (vẫn đủ chỗ cho logo `36px` và nút icon vùng bấm `44×44px`) để giữ tối đa diện tích hiển thị lưới giờ theo chiều dọc, đồng bộ với mật độ gọn của `V-Launcher — layout desktop.html`.
