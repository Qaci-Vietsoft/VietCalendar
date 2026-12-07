## ADDED Requirements

### Requirement: Service Worker push handling

The PWA Service Worker SHALL handle incoming `push` events by displaying a Vietnamese system notification and handle `notificationclick` by focusing or opening the app to the referenced event or task, while logout SHALL detach the current browser's push subscription from the signed-out account.

#### Scenario: Open event from push notification

- **WHEN** the user taps a delivered Web Push reminder notification while the app is closed or backgrounded
- **THEN** the Service Worker opens or focuses the VietCalendar window at the referenced event or task.
