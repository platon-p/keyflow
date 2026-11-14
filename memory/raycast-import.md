# Import from Raycast

Status: merged

## Requirements

- «Давай добавим команду import from Raycast она будет принимать .rayconf файл».
- Ask for a password, optionally; report an error when the file cannot be read.
- First version imports quicklinks and notes. Skip repeated and unsupported records and warn when
  this happens. Notes may lose formatting when only their plain text can be transferred.

## Behavior

- Select a Raycast export and optionally provide its password; import locally.
- Do not overwrite previously imported records on a repeated import. Report imported and skipped
  records, including unsupported quicklink arguments and any formatting limitations.
- Dropping one file onto the File field fills its path; the field is outlined while a file is over it.

## Implementation

- `src-tauri/src/raycast_import.rs` decrypts and reads the export locally and imports records into
  quicklinks and notes using stable source-derived identifiers. Notes are saved as plain text.
- `src/raycast/RaycastImport.tsx` provides file and optional password fields and displays the result.

## Decisions

- Clipboard history, snippets, settings and other data are outside this first version.
- Links with arguments, disabled links and links with a selected application are skipped with a
  warning; the chosen application cannot currently be transferred safely.

## Open

- Verify file selection, correct and incorrect passwords, import results and repeat import using a
  Raycast export. Check the imported notes and warning about formatting.
- The user reported that the file chooser opened behind keyflow. The launcher window is temporarily
  lowered while the chooser is open, then its original level and focus are restored; verify manually.
- Verify file drop and the field outline manually.
- The user reported that ⌘O works only when the File field has focus; the cause has not been diagnosed.
