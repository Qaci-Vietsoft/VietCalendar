## ADDED Requirements

### Requirement: Sectioned settings and mobile quick-create sheet

The UI SHALL organize Settings into navigable sections (`Chung`, `Lịch âm & ngày lễ`, `Giờ làm việc`, `Tổ chức`, `Tài khoản & Bảo mật`, `Thông báo`, `Liên thông lịch`), present the mobile `+` quick-create flow as a compact bottom sheet before expanding to the full editor, allow selecting active-organization rooms/equipment inside the guest picker with room icons and busy markers, and display user-facing API and `.ics` import errors in Vietnamese.

#### Scenario: Open settings section and mobile bottom sheet

- **WHEN** a user opens Settings on desktop or taps `+` on a phone viewport
- **THEN** Settings navigates cleanly between sections without one long scroll, and mobile `+` opens a compact bottom sheet with title, time, calendar and `Thêm chi tiết`.
