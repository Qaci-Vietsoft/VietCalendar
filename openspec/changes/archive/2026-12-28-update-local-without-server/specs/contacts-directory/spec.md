## ADDED Requirements

### Requirement: Contacts on the device
**Đợt:** MVP

The desktop SHALL let the user add, edit and delete contacts on the Danh bạ screen, SHALL keep them in the local database without any server, and SHALL list them by Vietnamese given name and then full name.

#### Scenario: Survive restart

- **WHEN** the user adds a contact and restarts the app
- **THEN** the contact is listed and can be edited and deleted.

#### Scenario: Vietnamese order

- **GIVEN** contacts with given names Đức, Bình, Ân, Dũng, Ánh and An
- **WHEN** the screen lists them
- **THEN** the order is An, Ánh, Ân, Bình, Dũng, Đức.

#### Scenario: Duplicate email

- **GIVEN** a contact with an email address
- **WHEN** the user adds another contact with the same address in any letter case
- **THEN** nothing is added and an error is shown.

#### Scenario: Invalid email

- **WHEN** the user saves a contact with a missing email user or domain
- **THEN** the contact is rejected and the dialog identifies the email field as invalid.

#### Scenario: Upgrade keeps data

- **GIVEN** a database written by v0.1.3
- **WHEN** this version opens it
- **THEN** its calendars and events are unchanged and contacts can be added.

### Requirement: Birthdays from device contacts
**Đợt:** MVP

The desktop SHALL show solar and lunar birthdays of device contacts every year on the Sinh nhật layer, with the same day rules and titles as the server.

#### Scenario: Lunar birthday

- **GIVEN** a contact born 15/8 âm lịch
- **WHEN** the user views the matching solar day of any supported year
- **THEN** an all-day entry titled with the contact name and `15/8 âm lịch` is shown.

#### Scenario: Short month

- **GIVEN** a solar birthday on 29 February
- **WHEN** the year is not a leap year
- **THEN** the entry is shown on 28 February.

### Requirement: Guest autocomplete from contacts and directory
**Đợt:** MVP

The event editor SHALL suggest guests from device contacts, matching with or without Vietnamese accents, and from the linked company directory search.

#### Scenario: Search without accents

- **GIVEN** a contact `Phạm Thành Đạt`
- **WHEN** the user types `dat` in Thêm khách on a calendar that can invite guests
- **THEN** that contact is suggested.

#### Scenario: Directory result

- **GIVEN** a linked work account whose directory returns a colleague
- **WHEN** the user types their name in Thêm khách
- **THEN** the colleague is suggested once, also if also saved as a contact.

#### Scenario: Independent directory results

- **GIVEN** results for a search in the sidebar
- **WHEN** the user searches for a different colleague in the event editor
- **THEN** the sidebar keeps its own results and the editor shows results for its guest query.
