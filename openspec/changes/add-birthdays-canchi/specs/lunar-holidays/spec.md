## ADDED Requirements

### Requirement: Thông tin Can Chi và độ chính xác theo dữ liệu đối chiếu 2026–2030
**Đợt:** MVP

Dịch vụ lịch âm SHALL trả về nhãn Can Chi tiếng Việt (`canChiYear`, `canChiMonth`, `canChiDay`) cho ngày được hỗ trợ (1900–2099), và bộ đổi âm lịch UTC+7 MUST khớp 100% bộ dữ liệu âm lịch Việt Nam 2026–2030 đã xác minh trong kiểm thử tự động.

#### Scenario: Lấy Can Chi theo ngày

- **WHEN** client gọi `/almanac` cho một ngày trong giai đoạn 1900–2099
- **THEN** phản hồi có chuỗi `canChiYear`, `canChiMonth` và `canChiDay` tiếng Việt chính xác cùng ngày âm.

### Requirement: Quy tắc lặp khi tháng âm thiếu
**Đợt:** MVP

Quy tắc lặp âm lịch SHALL hỗ trợ `shortMonth` (`clamp_last_day` hoặc `skip`) bên cạnh `leapMonth` (`regular`, `leap`, `both`) để sự kiện vào ngày 30 âm có thể chuyển sang ngày 29 khi tháng chỉ có 29 ngày hoặc bỏ qua tháng đó.

#### Scenario: Ngày 30 âm với clamp_last_day trong tháng 29 ngày

- **WHEN** sự kiện lặp hằng năm vào ngày 30 âm dùng `shortMonth: "clamp_last_day"` và tháng âm ở năm đích chỉ có 29 ngày
- **THEN** lần diễn ra được khai triển vào ngày 29 âm của tháng đó.
