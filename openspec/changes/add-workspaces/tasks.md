## 1. Server
- [ ] 1.1 Migrate personal and company data, verify IDs, grants and demo fixtures on a copy of the legacy database.
- [ ] 1.2 Implement scoped authorization, membership routes and Mailjet invitation delivery. Test concurrent demotions, replay, expiry, mismatched recipients and cross-space resource requests.

## 2. Client and desktop
- [ ] 2.1 Add typed client DTOs and Store operations, per-space selection and cache isolation.
- [ ] 2.2 Implement account menu, create, join by link/code, invite, roster, leave and switch. Cover interrupted sign-in and partially failed multi-address invitations.

## 3. Acceptance
- [ ] 3.1 Exercise SSO and password sign-in, create and join with two identities, promote/remove, and verify last-admin protection.
- [ ] 3.2 Verify test-server room booking and calendar detail/busy/private behavior before and after switching and removal.
