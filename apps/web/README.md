# VietCalendar web

Commands, layout and gotchas: [`docs/handoff/frontend.md`](../../docs/handoff/frontend.md).

## How the calendar is used

- **Tạo** (sidebar): event, task, appointment schedule, out of office, focus time.
- Click or drag an empty slot for the quick popover; Enter saves, **Thêm tùy chọn** opens the full editor.
- Click an event for its popover: details, lunar date, one-click RSVP, edit, delete.
- Delete, move and resize show **Hoàn tác** for 6 seconds.
- Ctrl/Cmd+Enter saves in the editor.

| Key                 | Action                         |
| ------------------- | ------------------------------ |
| `c`                 | New event                      |
| `t`                 | Today                          |
| `j` `n` / `k` `p`   | Next / previous period         |
| `d` `w` `m` `y` `a` | Day, week, month, year, agenda |
| `/`                 | Search                         |
| `v` `b`             | Tasks, notifications           |
| `z`                 | Undo                           |
| `?`                 | Shortcut help                  |
| `Esc`               | Close                          |

## Screenshots

`screenshots/` is rebuilt by `pnpm --filter @vietcalendar/web screenshots` against a running stack with a fresh database. The `create-menu`, `quick-create`, `popover` and `undo` images show the new interactions.
