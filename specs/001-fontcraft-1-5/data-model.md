# Data model

| Item | Where | Rules |
|---|---|---|
| Extracted archive | `%LOCALAPPDATA%\FontCraft\extracted\<hash>\` (per-OS equivalent elsewhere) | hash of archive path, size and modified time (`sha2`); presence of the folder means "already extracted"; written to a temp folder then renamed; file names are the base name only, numbered on collision |
| Archive limits | constants in `src/archive.rs` | at most 2000 font entries and 500 MB unpacked |
| Dropped archive | `files.txt` | its extracted fonts are added as single files |
| Archive in an added folder | not stored | its extracted fonts are listed under that folder's source |
| Start with Windows | HKCU `...\CurrentVersion\Run`, value `FontCraft` | `"<exe>" --hidden`; the registry is the only state |
| Imported folders | `folders.txt` | skip ones already listed or missing |
| Imported collections, Favorites | `collections.tsv` | merge by name (case-insensitive); members are a set, so re-import adds nothing |
