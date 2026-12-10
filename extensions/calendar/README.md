# Calendar extension

This extension shows the events in iCalendar (`.ics`) files. It reads
only files on this computer, and it needs no account.

## Requirements

- Python 3.9 or newer.
- `.ics` files. To get the events of an online calendar, use a sync
  tool, for example vdirsyncer. You can also put exported `.ics` files
  in a folder.

## Installation

```sh
cp -r extensions/calendar ~/.config/tmploc/extensions/
tmploc reload
```

The extension reads the `.ics` files in these folders and their
subfolders:

- `~/.local/share/calendars`
- `~/.calendars`
- `~/.local/share/tmploc/calendars`

To use different folders, write one folder or file on each line of the
file `folders` in the extension folder:

```text
~/.local/share/vdirsyncer/calendars
~/Documents/holidays.ics
```

## Use

| Query      | Results                                                             |
| ---------- | ------------------------------------------------------------------- |
| `cal `     | The events of the next 14 days.                                     |
| `cal TEXT` | The events of the next 365 days with the text in the title, place or notes. |

Enter copies the event. If the event has a web link, Enter opens it.

## Limits

The extension reads repeated events with `FREQ=DAILY`, `WEEKLY`,
`MONTHLY` or `YEARLY`, and with `INTERVAL`, `COUNT`, `UNTIL` and
`BYDAY` (for weekly events). It skips the dates in `EXDATE` and uses
changed events (`RECURRENCE-ID`). It ignores other parts of a repeat
rule, for example "the second Tuesday of the month".
