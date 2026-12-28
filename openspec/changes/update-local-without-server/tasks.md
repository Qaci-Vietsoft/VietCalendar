## 1. Server address

- [x] 1.1 Remove the built-in address and the implicit fallback; ignore the old default and retired host
- [x] 1.2 Skip all sign-in without a server and hide server controls
- [x] 1.3 Prove with a test that a fresh and a v0.1.3 profile make no request

## 2. Contacts and birthdays

- [x] 2.1 Move birthday rules to vietcal-core and use them in API and desktop
- [x] 2.2 Add the local contact table and source, tested from a v0.1.3 database
- [x] 2.3 Make Danh bạ reachable; show birthdays; guest autocomplete with directory search

## 3. Working hours

- [x] 3.1 Setting, shading and local suggestions with tests

## 4. Repository

- [x] 4.1 Remove keep-alive and deploy job; update READMEs
- [x] 4.2 Full tests, clippy, fmt and `npm run qa:openspec`
