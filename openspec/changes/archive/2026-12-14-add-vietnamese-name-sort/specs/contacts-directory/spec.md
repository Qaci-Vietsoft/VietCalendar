## ADDED Requirements

### Requirement: Vietnamese name sorting and accent-insensitive search
**Đợt:** MVP

Personal contacts (`GET /contacts`) and organization directory listings (`GET /directory/people`) SHALL sort people primarily by Vietnamese given name (last whitespace-delimited token) and secondarily by full name using Vietnamese alphabetical collation (`A < Ă < Â`, `D < Đ`, `E < Ê`, `O < Ô < Ơ`, `U < Ư`), and SHALL support accent-insensitive search queries.

#### Scenario: Sort by Vietnamese given name and diacritics

- **WHEN** a contact list contains `Nguyễn Minh Bình`, `Trần Văn An`, and `Phạm Thành Đạt`
- **THEN** `GET /contacts` returns them in the order `Trần Văn An`, `Nguyễn Minh Bình`, `Phạm Thành Đạt`.

#### Scenario: Accent-insensitive contact search

- **WHEN** a user searches contacts with query `dat`
- **THEN** `Phạm Thành Đạt` is included in the results.
