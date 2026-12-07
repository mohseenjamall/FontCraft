# Feature Specification: FontCraft 1.5.0

**Feature Branch**: `release/1.5.0`
**Created**: 2026-12-07
**Status**: Draft
**Input**: Owner request; approved design `docs/plans/2026-12-07-v1.5-design.html`

## User Scenarios & Testing

### User Story 1 - Opens like a real app (Priority: P1)
The person installs FontCraft or runs the portable file, pins it to the taskbar, and it keeps
its icon and launches. Closing the window leaves it by the clock so it reopens instantly.

**Why this priority**: today the pinned icon is blank and does not launch.
**Independent Test**: pin, quit, click the pin; close with X, reopen from the clock.

1. **Given** the portable file, **When** it is pinned and clicked, **Then** FontCraft opens with its icon.
2. **Given** FontCraft is open, **When** X is pressed, **Then** the window hides and an icon stays by the clock.
3. **Given** it is hidden, **When** the person launches it again or clicks the icon, **Then** the same window appears.
4. **Given** the clock icon menu, **When** Quit is chosen, **Then** FontCraft exits.

### User Story 2 - Compressed fonts just work (Priority: P2)
The person drops a zip, rar or 7z on the window, or puts it in an added folder, and its fonts appear.

**Why this priority**: most downloaded fonts arrive compressed.
**Independent Test**: drop one archive of each type, including Arabic file names.

1. **Given** an archive with fonts, **When** dropped, **Then** its fonts are listed and the archive is unchanged.
2. **Given** an archive in an added folder, **When** FontCraft starts or is reopened from the clock, **Then** its fonts are listed.
3. **Given** a password-protected or damaged archive, **Then** a message names it and nothing else breaks.

### User Story 3 - Character map (Priority: P3)
In a family's details the person sees every character of the selected style and clicks to copy it.

**Independent Test**: open a font, click a character, paste it elsewhere.

1. **Given** the Characters tab, **Then** all characters of the selected style are shown.
2. **When** one is clicked, **Then** it is on the clipboard and its code (U+XXXX) is shown.

### User Story 4 - Support without leaving the app (Priority: P4)
The support button shows a card with an InstaPay QR, a copy-link button and Buy Me a Coffee.

**Independent Test**: scan the QR with a phone; it reaches the owner's InstaPay.

### User Story 5 - Bring my FontBase organisation (Priority: P5)
The person imports FontBase folders, collections and favorites.

**Independent Test**: import, compare counts with FontBase, import again.

1. **Given** FontBase data exists, **Then** an import button is offered; a summary is shown before anything changes.
2. **Given** a second import, **Then** nothing is duplicated.
3. **Given** the data cannot be read, **Then** a message says so and nothing changes.

### Edge Cases
- Archive holding no fonts, nested folders, two fonts with the same name, very large content.
- An update or uninstall while FontCraft is hidden by the clock.
- FontBase running during import; FontBase folders that no longer exist.
- A character that cannot be drawn or is invisible (space, control).

## Requirements

- **FR-001**: A pinned FontCraft (installed or portable) MUST show its icon and launch.
- **FR-002**: Closing MUST hide to a clock icon with Open and Quit (Windows).
- **FR-003**: Only one copy MUST run; a second launch shows the first.
- **FR-004**: "Start with Windows" MUST exist, off by default, and start hidden.
- **FR-005**: Update and uninstall MUST work while FontCraft is hidden.
- **FR-006**: zip, rar and 7z MUST be read, including non-Latin file names.
- **FR-007**: Only font files are extracted, into FontCraft's own folder, never outside it, with a
  size limit; the archive is unchanged and not extracted twice.
- **FR-008**: Reopening from the clock MUST pick up new files in added folders.
- **FR-009**: Characters tab with click-to-copy for the selected style.
- **FR-010**: Support card with InstaPay QR, copy link, Buy Me a Coffee.
- **FR-011**: FontBase import is read-only, confirmed first, and repeatable without duplicates.

## Success Criteria

- **SC-001**: A hidden FontCraft appears in under 0.5 s.
- **SC-002**: Sample zip, rar and 7z with Arabic names all list their fonts.
- **SC-003**: A character is copied in two clicks from the family list.
- **SC-004**: Imported counts match FontBase for folders, collections and favorites.
- **SC-005**: Start time and memory stay no worse than 1.4.1.

## Assumptions
- Tray, "Start with Windows" and FontBase import are Windows only.
- Password-protected archives are skipped, not prompted.
- The extra size from archive support is acceptable to the owner once measured.
