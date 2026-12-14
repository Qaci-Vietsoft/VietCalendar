## ADDED Requirements

### Requirement: Identity and personal space
VietCalendar SHALL authenticate with F-Eco SSO or email and password and give each server user one private personal space. V-Launcher auto-login SHALL use the same identity resolution as interactive SSO. Future VietMail and VietMeet integrations MAY reuse that identity.

#### Scenario: First sign-in
- **WHEN** a new identity signs in, including one whose verified email matches a workspace domain
- **THEN** its personal organization and primary calendar are available and it has zero company memberships

### Requirement: Workspace membership by invitation
An authenticated user SHALL be able to create WORKSPACE_NAME with a name and optional domain and become its first admin. An admin SHALL be able to invite members by email through Mailjet. Redemption SHALL require the invited verified email, an unexpired single-use link or code and explicit acceptance.

#### Scenario: Invitee signs in after opening an invitation
- **WHEN** the matching user signs in and confirms the displayed workspace
- **THEN** the server creates one member role and the client opens the joined workspace

#### Scenario: Wrong identity or expired credential
- **WHEN** another identity presents the invite or the invite has expired
- **THEN** the user sees a sign-in or request-new-invitation action and membership stays unchanged

### Requirement: Workspace administration
Members SHALL be able to list members and leave. Admins SHALL be able to invite, change admin/member roles, remove members, manage workspace rooms and manage workspace-owned shared calendars. The server SHALL retain at least one admin even during concurrent changes.

#### Scenario: Last admin attempts to leave or demote themselves
- **WHEN** the operation would remove the final admin
- **THEN** the server rejects it and the client asks them to promote another member first

#### Scenario: Access ends
- **WHEN** a member leaves or is removed
- **THEN** their next workspace request is denied and the client returns to personal space while retaining their personal calendars

### Requirement: Sidebar space navigation
The desktop SHALL retain the mini calendar, + Thêm lịch and Tìm người, and use its bottom sign-in entry for the account name and current space. Its menu SHALL offer Tạo không gian, Mời thành viên, Thành viên, Chuyển không gian and Đăng xuất according to role and context.

#### Scenario: Search from personal space
- **WHEN** the user opens Tìm người in personal space
- **THEN** the VietCalendar result group explains “Tạo không gian hoặc nhập mã mời để tìm đồng nghiệp” and offers both actions while linked provider results remain available

#### Scenario: Switch spaces
- **WHEN** a member selects their personal space or another joined workspace
- **THEN** the name and server-backed directory, rooms and calendars refresh together and outstanding responses from the previous selection are discarded
