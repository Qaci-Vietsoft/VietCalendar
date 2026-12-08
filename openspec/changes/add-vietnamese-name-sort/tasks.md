## 1. Vietnamese collation and given-name sorting (`apps/api-rs`)

- [ ] 1.1 Implement Vietnamese given-name extraction and collation key in `apps/api-rs` (handling `A/Ă/Â`, `D/Đ`, `E/Ê`, `O/Ô/Ơ`, `U/Ư`, and tone order) and apply it to `GET /contacts` and `GET /directory/people`.
- [ ] 1.2 Add accent-insensitive search matching for contact and directory queries.
- [ ] 1.3 Add Rust tests verifying sorting of Vietnamese names (e.g., `Trần Văn An` before `Nguyễn Minh Bình`, `Lê Quốc Dũng` before `Phạm Thành Đạt`, `Vũ An` before `Vũ Ân`).

## 2. Frontend consistency (`packages/shared`, `apps/web`)

- [ ] 2.1 Add shared `compareVietnameseName` helper in `packages/shared` and apply it in `ContactsPage.tsx`, `GuestPicker.tsx`, and `PeopleSearch.tsx`.
- [ ] 2.2 Add TypeScript unit tests verifying parity with backend ordering.
