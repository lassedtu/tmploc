"""The tmploc provider for calendars in iCalendar (.ics) files.

Empty query: the events of the next 14 days. Other text: the events of
the next 365 days with the text in the title, the location or the notes.

The calendar folders are, in this order:
  - TMPLOC_CALENDAR_DIRS (folders separated by ":"), or
  - the lines of the file "folders" next to this script, or
  - ~/.local/share/calendars, ~/.calendars and ~/.local/share/tmploc/calendars.

Limits: tmploc reads DAILY, WEEKLY, MONTHLY and YEARLY repeat rules with
INTERVAL, COUNT, UNTIL and BYDAY (WEEKLY only). It skips EXDATE dates and
uses RECURRENCE-ID changes. Other rule parts are ignored.
"""

import datetime as dt
import json
import os
import sys
from pathlib import Path
from zoneinfo import ZoneInfo, ZoneInfoNotFoundError

HERE = Path(__file__).resolve().parent
MAX_FILES = 5000
MAX_ITEMS = 30
WEEKDAYS = ["MO", "TU", "WE", "TH", "FR", "SA", "SU"]


def folders():
    env = os.environ.get("TMPLOC_CALENDAR_DIRS")
    if env:
        names = env.split(":")
    elif (HERE / "folders").is_file():
        names = (HERE / "folders").read_text().splitlines()
    else:
        names = ["~/.local/share/calendars", "~/.calendars", "~/.local/share/tmploc/calendars"]
    for name in names:
        name = name.strip()
        if name and not name.startswith("#"):
            yield Path(name).expanduser()


def ics_files():
    count = 0
    for folder in folders():
        if folder.is_file():
            yield folder
            continue
        if not folder.is_dir():
            continue
        for path in sorted(folder.rglob("*.ics")):
            count += 1
            if count > MAX_FILES:
                return
            yield path


def unfold(text):
    lines = []
    for line in text.splitlines():
        if line[:1] in (" ", "\t") and lines:
            lines[-1] += line[1:]
        else:
            lines.append(line)
    return lines


def unescape(value):
    out, i = [], 0
    while i < len(value):
        c = value[i]
        if c == "\\" and i + 1 < len(value):
            n = value[i + 1]
            out.append("\n" if n in "nN" else n)
            i += 2
        else:
            out.append(c)
            i += 1
    return "".join(out)


def split_line(line):
    """'DTSTART;TZID=Europe/Copenhagen:2026...' -> name, params, value."""
    head, _, value = line.partition(":")
    parts = head.split(";")
    params = {}
    for part in parts[1:]:
        key, _, val = part.partition("=")
        params[key.upper()] = val.strip('"')
    return parts[0].upper(), params, value


LOCAL = dt.datetime.now().astimezone().tzinfo


def parse_time(value, params):
    """A date (all day) or an aware datetime."""
    value = value.strip()
    if params.get("VALUE") == "DATE" or len(value) == 8:
        return dt.datetime.strptime(value[:8], "%Y%m%d").date()
    utc = value.endswith("Z")
    moment = dt.datetime.strptime(value.rstrip("Z")[:15], "%Y%m%dT%H%M%S")
    if utc:
        return moment.replace(tzinfo=dt.timezone.utc)
    tzid = params.get("TZID")
    if tzid:
        try:
            return moment.replace(tzinfo=ZoneInfo(tzid))
        except (ZoneInfoNotFoundError, ValueError):
            pass
    return moment.replace(tzinfo=LOCAL)


def events_in(path):
    try:
        lines = unfold(path.read_text(errors="replace"))
    except OSError:
        return
    event = None
    depth = 0
    for line in lines:
        name, params, value = split_line(line)
        if name == "BEGIN":
            if value.upper() == "VEVENT":
                event = {"exdates": set()}
            elif event is not None:
                depth += 1  # For example VALARM inside VEVENT.
            continue
        if name == "END":
            if event is not None and depth:
                depth -= 1
            elif event is not None and value.upper() == "VEVENT":
                if "start" in event:
                    yield event
                event = None
            continue
        if event is None or depth:
            continue
        try:
            if name == "DTSTART":
                event["start"] = parse_time(value, params)
            elif name == "DTEND":
                event["end"] = parse_time(value, params)
            elif name == "DURATION":
                event["duration"] = parse_duration(value)
            elif name == "RECURRENCE-ID":
                event["recurrence_id"] = parse_time(value, params)
            elif name == "EXDATE":
                for part in value.split(","):
                    event["exdates"].add(key(parse_time(part, params)))
            elif name == "RRULE":
                event["rrule"] = dict(p.split("=", 1) for p in value.split(";") if "=" in p)
            elif name in ("SUMMARY", "LOCATION", "DESCRIPTION", "URL", "UID", "STATUS"):
                event[name.lower()] = unescape(value)
        except ValueError:
            continue


def parse_duration(value):
    sign = -1 if value.startswith("-") else 1
    value = value.lstrip("+-").lstrip("P")
    days = seconds = 0
    number = ""
    in_time = False
    for c in value:
        if c == "T":
            in_time = True
        elif c.isdigit():
            number += c
        else:
            n = int(number or 0)
            number = ""
            if c == "W":
                days += 7 * n
            elif c == "D":
                days += n
            elif c == "H" and in_time:
                seconds += 3600 * n
            elif c == "M" and in_time:
                seconds += 60 * n
            elif c == "S" and in_time:
                seconds += n
    return sign * dt.timedelta(days=days, seconds=seconds)


def key(moment):
    """A value to compare start times of one event."""
    if isinstance(moment, dt.datetime):
        return moment.astimezone(dt.timezone.utc).replace(tzinfo=None)
    return moment


def as_local(moment):
    if isinstance(moment, dt.datetime):
        return moment.astimezone(LOCAL)
    return dt.datetime.combine(moment, dt.time(), LOCAL)


def add_months(moment, months):
    month = moment.month - 1 + months
    year = moment.year + month // 12
    month = month % 12 + 1
    try:
        return moment.replace(year=year, month=month)
    except ValueError:
        return None  # For example 31 February: the rule skips it.


def occurrences(event, window_end):
    """The start times of the event, until window_end."""
    start = event["start"]
    rule = event.get("rrule")
    if not rule:
        yield start
        return
    freq = rule.get("FREQ", "").upper()
    interval = max(1, int(rule.get("INTERVAL", "1") or 1))
    count = int(rule["COUNT"]) if rule.get("COUNT", "").isdigit() else None
    until = None
    if rule.get("UNTIL"):
        try:
            until = key(parse_time(rule["UNTIL"], {}))
        except ValueError:
            until = None
    byday = [d[-2:] for d in rule.get("BYDAY", "").split(",") if d[-2:] in WEEKDAYS]
    produced = 0
    step = 0
    while step < 10000:
        if freq == "DAILY":
            candidates = [start + dt.timedelta(days=step * interval)]
        elif freq == "WEEKLY":
            week = start + dt.timedelta(weeks=step * interval)
            if byday:
                monday = week - dt.timedelta(days=week.weekday())
                candidates = sorted(monday + dt.timedelta(days=WEEKDAYS.index(d)) for d in set(byday))
                candidates = [c for c in candidates if key(c) >= key(start)]
            else:
                candidates = [week]
        elif freq == "MONTHLY":
            candidates = [add_months(start, step * interval)]
        elif freq == "YEARLY":
            candidates = [add_months(start, 12 * step * interval)]
        else:
            yield start
            return
        step += 1
        for moment in candidates:
            if moment is None:
                continue
            if until is not None and key(moment) > until:
                return
            if as_local(moment) > window_end:
                return
            produced += 1
            if count is not None and produced > count:
                return
            yield moment


def format_when(start, end):
    if not isinstance(start, dt.datetime):
        day = start.strftime("%a %d %b")
        if isinstance(end, dt.date) and (end - start).days > 1:
            last = end - dt.timedelta(days=1)
            return f"{day} – {last.strftime('%a %d %b')} (all day)"
        return f"{day} (all day)"
    start = start.astimezone(LOCAL)
    text = start.strftime("%a %d %b %H:%M")
    if isinstance(end, dt.datetime):
        end = end.astimezone(LOCAL)
        text += "–" + (end.strftime("%H:%M") if end.date() == start.date() else end.strftime("%a %d %b %H:%M"))
    return text


def main():
    request = json.loads(sys.stdin.readline() or "{}")
    query = str(request.get("query", "")).strip().lower()
    now = dt.datetime.now(LOCAL)
    today_start = now.replace(hour=0, minute=0, second=0, microsecond=0)
    window_end = now + dt.timedelta(days=365 if query else 14)

    found = []
    overrides = {}
    events = []
    any_file = False
    for path in ics_files():
        any_file = True
        for event in events_in(path):
            if "recurrence_id" in event:
                overrides[(event.get("uid"), key(event["recurrence_id"]))] = event
            else:
                events.append(event)

    for event in events:
        if event.get("status", "").upper() == "CANCELLED":
            continue
        start = event["start"]
        if "end" in event:
            length = key(event["end"]) - key(start)
        elif "duration" in event:
            length = event["duration"]
        else:
            length = dt.timedelta(days=1) if not isinstance(start, dt.datetime) else dt.timedelta(0)
        for moment in occurrences(event, window_end):
            if key(moment) in event["exdates"]:
                continue
            shown = overrides.get((event.get("uid"), key(moment)), event)
            begin = shown["start"] if shown is not event else moment
            finish = shown.get("end") if shown is not event else None
            if finish is None:
                finish = begin + length if isinstance(begin, dt.datetime) or length.days else begin + dt.timedelta(days=1)
            if as_local(finish if isinstance(finish, dt.datetime) else finish) <= (now if isinstance(begin, dt.datetime) else today_start):
                continue
            text = " ".join(shown.get(k, "") for k in ("summary", "location", "description")).lower()
            if query and query not in text:
                continue
            found.append((as_local(begin), begin, finish, shown))

    found.sort(key=lambda f: f[0])
    items = []
    for when, begin, finish, event in found[:MAX_ITEMS]:
        title = event.get("summary") or "(No title)"
        subtitle = format_when(begin, finish)
        if event.get("location"):
            subtitle += " · " + event["location"].replace("\n", ", ")
        details = f"{title}\n{subtitle}"
        if event.get("description"):
            details += "\n\n" + event["description"]
        actions = [{"type": "copy", "title": "Copy Event", "text": details}]
        url = event.get("url", "")
        if url.startswith(("https://", "http://")):
            actions.insert(0, {"type": "open", "title": "Open Link", "target": url})
        items.append({
            "id": f"{event.get('uid', title)}@{when.isoformat()}",
            "title": title,
            "subtitle": subtitle,
            "icon": "x-office-calendar",
            "actions": actions,
        })

    response = {"items": items}
    if not any_file:
        response["message"] = "No calendar files. See the README of the calendar extension."
    elif not items:
        response["message"] = "No events match." if query else "No events in the next 14 days."
    json.dump(response, sys.stdout)


if __name__ == "__main__":
    main()
