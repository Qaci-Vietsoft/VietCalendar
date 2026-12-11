# Design: Offline Vietnamese quick-create

The Rust parser normalizes accents and case for rule matching while preserving original title and location text. Its inputs are the phrase and the local reference date and time. Its output is a typed draft with date, optional time range, optional location, and optional recurrence. Parsing is pure and works offline.

Vietnamese dates use day/month order. A weekday without an explicit week denotes its next occurrence, including today when the start time has not passed. “Tuần sau” means the next Monday-based week. Use a one-hour duration when only a start time is entered. A date without a time produces an all-day event. A list of weekdays produces a weekly recurrence starting on the first applicable day. Numeric lunar dates without a year use the next matching regular lunar month and prefill a yearly lunar recurrence. “Mùng 1” and “rằm” choose the next matching day in a regular lunar month.

Quick Create's phrase action opens the existing event editor with the parsed values, using the same validation and save path as manual editing. A parse failure keeps the original input visible and shows a Vietnamese message so the user can revise the phrase.
