# Contributing to VietCalendar

## Commit Messages & Pull Request Titles

All new commits and pull request titles MUST follow [Conventional Commits](https://www.conventionalcommits.org/) in **English**:

```text
<type>(<optional-scope>): <short imperative description>
```

Allowed types:
- `feat` — new user-facing feature
- `fix` — bug fix
- `chore` — tooling, dependencies, maintenance
- `docs` — documentation only
- `refactor` — code change that neither fixes a bug nor adds a feature
- `test` — adding or updating tests
- `ci` — CI/CD workflow changes

Examples:
- `feat(lunar): add Can Chi almanac and contact birthdays`
- `fix(desktop): make egui widget IDs unique on overlapping event chips`
- `chore(dev): add review environment script`
- `docs(dev): add review environment guide`

## Merging Pull Requests

- Merge pull requests into `main` using **Squash and merge**, using the **PR title** (Conventional Commits format in English) as the squash commit message.
- Do not rewrite existing `main` history.

## Review Environment

To test all open PRs together locally before merging, see [`docs/review-env.md`](docs/review-env.md).
