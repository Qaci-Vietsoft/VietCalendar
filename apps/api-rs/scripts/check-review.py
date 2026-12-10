"""Verify backend review regressions against a disposable Compose project."""
import json
import os
import re
import subprocess
import time
from datetime import datetime, timedelta, timezone
from http.cookiejar import CookieJar
from urllib.error import HTTPError
from urllib.parse import urlencode
from urllib.request import HTTPCookieProcessor, Request, build_opener, urlopen
from unicodedata import normalize
from uuid import uuid4

BASE = os.getenv("E2E_BASE_URL", "http://127.0.0.1:3000") + "/api/v1"
MAIL = os.getenv("MAILPIT_URL", "http://127.0.0.1:8025") + "/api/v1"
RUN = uuid4().hex
PASSWORD = "VietCalendarDemo"


class Client:
    def __init__(self):
        self.opener = build_opener(HTTPCookieProcessor(CookieJar()))

    def request(self, method, path, body=None, status=200, media="application/json", timeout=10):
        data = None if body is None else (json.dumps(body) if media == "application/json" else body).encode()
        headers = {"Content-Type": media} if data is not None else {}
        try:
            response = self.opener.open(Request(BASE + path, data, headers, method=method), timeout=timeout)
        except HTTPError as error:
            response = error
        with response:
            text = response.read().decode()
            assert response.code == status, (method, path, status, response.code, text)
            return json.loads(text) if text and response.headers.get_content_type() == "application/json" else text


def account(label, email=None):
    client = Client()
    user = client.request("POST", "/auth/register", {
        "name": label, "email": email or f"{label}-{RUN}@example.test", "password": PASSWORD,
    })
    return client, user


def sql():
    return ["docker", "compose", "exec", "-T", "postgres", "psql", "-XAtq",
            "-v", "ON_ERROR_STOP=1", "-U", "vietcalendar", "-d", "vietcalendar"]


def stamp(at):
    return at.isoformat(timespec="milliseconds").replace("+00:00", "Z")


def calendar(client, label):
    return client.request("POST", "/calendars", {"name": label, "color": "#123456", "orgDefault": "none"})["id"]


def event(cal, title, start="2026-03-07T14:00:00.000Z", end="2026-03-07T15:00:00.000Z", **changes):
    return {
        "calendarId": cal, "title": f"{title}-{RUN}", "kind": "event", "busy": True,
        "when": {"start": start, "end": end, "timezone": "America/New_York"},
        "guests": [], "resourceIds": [], "reminders": [], **changes,
    }


def occurrence(client, cal, start="2026-03-07T00:00:00Z", end="2026-03-15T00:00:00Z"):
    query = urlencode({"calendarIds": cal, "start": start, "end": end})
    return client.request("GET", "/occurrences?" + query)


def scoped(path, scope, key):
    return path + "?" + urlencode({"scope": scope, "instanceKey": key})


def ical(*components):
    return "\r\n".join(("BEGIN:VCALENDAR", "VERSION:2.0", *components, "END:VCALENDAR", ""))


def mail_for(recipient, subject, method=None, sequence=None):
    deadline = time.monotonic() + 25
    while time.monotonic() < deadline:
        query = urlencode({"query": f"to:{recipient}"})
        with urlopen(MAIL + "/search?" + query, timeout=5) as response:
            messages = json.load(response)["messages"] or []
        for row in messages:
            if row["Subject"] != subject:
                continue
            with urlopen(MAIL + "/message/" + row["ID"], timeout=5) as response:
                message = json.load(response)
            if method is None:
                return message["Text"], ""
            from email import policy
            from email.parser import BytesParser
            with urlopen(MAIL + "/message/" + row["ID"] + "/raw", timeout=5) as response:
                mime = BytesParser(policy=policy.default).parsebytes(response.read())
            for part in mime.walk():
                if part.get_content_type() == "text/calendar":
                    attachment = part.get_payload(decode=True).decode().replace("\r\n ", "")
                    if f"METHOD:{method}" in attachment and (
                        sequence is None or f"SEQUENCE:{sequence}" in attachment.splitlines()
                    ):
                        return message["Text"], attachment
        time.sleep(0.2)
    raise AssertionError(f"Missing email {subject} to {recipient} ({method}, {sequence})")


def invite_path(recipient, subject):
    text, _ = mail_for(recipient, subject, "REQUEST")
    return re.search(r"/api/v1(/invites/[a-f0-9]{64})", text).group(1)


owner, owner_user = account("owner")
guest, guest_user = account("guest")
public = Client()
cal = calendar(owner, "Review")
reminders = [{"channel": "inApp", "minutesBefore": 40321}]
owner.request("POST", "/events", event(cal, "Oversized", reminders=reminders), 400)
reminders[0]["minutesBefore"] = 10.0
owner.request("POST", "/events", event(cal, "Decimal", reminders=reminders), 422)
bad_ics = ical("BEGIN:VEVENT", f"UID:{RUN}-large", "DTSTART:20260307T140000Z",
               "BEGIN:VALARM", "ACTION:DISPLAY", "TRIGGER:-P5W", "END:VALARM", "END:VEVENT")
owner.request("POST", f"/calendars/{cal}/import", bad_ics, 422, "text/calendar")
now = datetime.now(timezone.utc)
alarm = owner.request("POST", "/events", event(cal, "Alarm", stamp(now + timedelta(minutes=2)),
                                              stamp(now + timedelta(minutes=32)), reminders=[
                                                  {"channel": "inApp", "minutesBefore": 10}]))
bad = guest.request("POST", "/events", event(calendar(guest, "Legacy"), "Legacy"))
subprocess.run(sql(), check=True, input=(
    "UPDATE event SET body=jsonb_set(body,'{reminders}',"
    "'[{\"channel\":\"inApp\",\"minutesBefore\":2147483648}]') "
    f"WHERE id='{bad['id']}';"
), text=True)
suggest = {"userIds": [], "resourceIds": ["room-sen"], "range": {
    "start": "2026-03-07T00:00:00Z", "end": "2026-03-08T00:00:00Z"}}
owner.request("POST", "/suggestions", {**suggest, "durationMinutes": 1441}, 400)
assert len(owner.request("POST", "/suggestions", {**suggest, "durationMinutes": 1440})) <= 1

# Authentication and rejected import preparation complete while another transaction holds the write lock.
many_ics = ical(*(f"BEGIN:VEVENT\r\nUID:{RUN}-{i}\r\nDTSTART:20260307T140000Z\r\nEND:VEVENT" for i in range(501)))
with subprocess.Popen(sql(), stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True) as lock:
    try:
        lock.stdin.write("SELECT pg_advisory_lock(1341614676);\nSELECT 'locked';\n")
        lock.stdin.flush()
        assert lock.stdout.readline().strip() == ""
        assert lock.stdout.readline().strip() == "locked"
        assert Client().request("POST", "/auth/login", {
            "email": owner_user["email"], "password": PASSWORD}, timeout=3)["id"] == owner_user["id"]
        owner.request("POST", f"/calendars/{cal}/import", many_ics, 422, "text/calendar", timeout=3)
    finally:
        lock.stdin.close()

# OpenSpec Scenario (invitations-rsvp): Thành viên đáng tin cậy và tài khoản tự đăng ký
external = f"invite-{RUN}@example.test"
invited = owner.request("POST", "/events", event(cal, "Private invitation", guests=[{"email": external}]))
path = "/events/" + invited["id"]
claimant, claimant_user = account("claimant", external)
primary = next(c["id"] for c in claimant.request("GET", "/calendars") if c["ownerId"] == claimant_user["id"])
claimant.request("GET", path, status=404)
reply = {"answer": "yes", "note": "Read the received link"}
claimant.request("PUT", path + "/rsvp", reply, 404)
assert not occurrence(claimant, primary)
link = invite_path(external, invited["title"])
# OpenSpec Scenario (invitations-rsvp): Tài khoản đăng nhập khác dùng liên kết riêng
# A different signed-in account may use the bearer link but does not gain in-app access.
guest.request("PUT", link + "/rsvp", reply)
guest.request("GET", path, status=404)
claimant.request("PUT", link + "/rsvp", reply)
assert claimant.request("GET", path)["title"] == invited["title"]
assert occurrence(claimant, primary)[0]["answer"] == "yes"

# OpenSpec Scenario (calendar-events): Tìm bằng tiếng Việt không dấu
searchable = owner.request("POST", "/events", event(
    cal, "Họp giao ban", description=normalize("NFD", "Điều phối"), location="Đà Nẵng",
))
for term in ("hop giao ban", "DIEU PHOI", "da nang", "HỌP GIAO BAN"):
    query = urlencode({"calendarIds": cal, "start": "2026-03-07T00:00:00Z",
                       "end": "2026-03-08T00:00:00Z", "search": term})
    assert [row["eventId"] for row in owner.request("GET", "/occurrences?" + query)] == [searchable["id"]]

subprocess.run(sql(), check=True, input=(
    f"UPDATE app_user SET department_id='operations' WHERE id='{guest_user['id']}';"
), text=True)
internal = owner.request("POST", "/events", event(cal, "Directory invitation", guests=[{"email": guest_user["email"]}]))
assert guest.request("GET", "/events/" + internal["id"])["title"] == internal["title"]
assert guest.request("GET", "/events/" + internal["id"] + "/rsvp")["answer"] == "pending"

series_cal = calendar(owner, "Series")
repeat = {"rrule": "FREQ=DAILY;COUNT=5"}
series = event(series_cal, "Series", repeat=repeat)
series_path = "/events/" + owner.request("POST", "/events", series)["id"]
# OpenSpec Scenario (calendar-events): Đổi giờ một lần ngoại lệ
# OpenSpec Scenario (calendar-events): Tách chuỗi lặp
keys = [o["instanceKey"] for o in occurrence(owner, series_cal)]
owner.request("PUT", scoped(series_path, "this", keys[1]), {
    **series, "when": {**series["when"], "start": "2026-03-08T16:00:00Z", "end": "2026-03-08T17:00:00Z"}})
series["guests"] = [{"email": guest_user["email"]}]
owner.request("PUT", series_path + "?scope=all", series)
_, attachment = mail_for(guest_user["email"], series["title"], "REQUEST", 3)
assert "DTSTART;TZID=America/New_York:20260307T090000" in attachment
assert "RECURRENCE-ID;TZID=America/New_York:20260308T090000" in attachment
assert "DTSTART;TZID=America/New_York:20260308T120000" in attachment
owner.request("DELETE", scoped(series_path, "this", keys[1]), status=204)
owner.request("DELETE", scoped(series_path, "following", keys[3]), status=204)
shifted = {**series, "when": {**series["when"], "start": keys[3], "end": "2026-03-10T18:00:00Z"}}
owner.request("PUT", series_path + "?scope=all", shifted, 422)
owner.request("PUT", scoped(series_path, "following", keys[2]), shifted, 422)
assert [o["instanceKey"] for o in occurrence(owner, series_cal)] == [keys[0], keys[2]]
owner.request("DELETE", scoped(series_path, "following", keys[0]), status=204)
export = owner.request("GET", f"/calendars/{series_cal}/export")
assert "COUNT=0" not in export and "BEGIN:VEVENT" not in export

admin = Client()
admin.request("POST", "/auth/login", {"email": "admin@vietcalendar.local", "password": PASSWORD})
admin.request("DELETE", "/calendars/room-sen-calendar", status=403)
owner.request("GET", f"/almanac?start=1800-01-01&end=1800-01-02", status=422)
old_series = event(series_cal, "Old series", "1800-01-01T12:00:00Z", "1800-01-01T13:00:00Z", repeat=repeat)
owner.request("POST", "/events", old_series, 422)
outside_query = urlencode({"calendarIds": series_cal, "start": "2100-01-01T00:00:00Z", "end": "2100-01-02T00:00:00Z"})
owner.request("GET", "/occurrences?" + outside_query, status=422)

host_cal = calendar(owner, "Booking calendar")
room_id = f"review-room-{RUN}"
room_cal = calendar(owner, "Booking regression room")
subprocess.run(sql(), check=True, input=(
    "INSERT INTO resource(id,calendar_id,name,kind,capacity,floor) "
    f"VALUES ('{room_id}','{room_cal}','Review room','room',4,'1');"
), text=True)
acl = f"/calendars/{host_cal}/acl"
owner.request("PUT", acl, [{"principalType": "user", "principalId": guest_user["id"], "role": "edit"}], 204)
schedule = guest.request("POST", "/schedules", {
    "calendarId": host_cal, "slug": f"review-{RUN}", "title": f"Review booking {RUN}",
    "timezone": "UTC", "windows": [{"weekday": d, "start": "08:00", "end": "18:00"} for d in range(1, 8)],
    "durationMinutes": 30, "bufferBefore": 0, "bufferAfter": 0, "maxPerDay": 12, "enabled": True,
})
public_path = "/public/" + schedule["slug"]
slot_range = {"start": stamp(now + timedelta(days=1)), "end": stamp(now + timedelta(days=14))}
slots_path = public_path + "/slots?" + urlencode(slot_range)
slots = public.request("GET", slots_path)
visitor = f"visitor-{RUN}@example.test"
booking_input = {"start": slots[0]["start"], "name": "Visitor", "email": visitor}
booked = public.request("POST", public_path + "/bookings", booking_input)
manage = re.search(r"/api/v1(/bookings/[a-f0-9]{64})$", booked["manageUrl"])[1]
mail_for(visitor, schedule["title"], "REQUEST", 0)
# OpenSpec Scenario (booking-pages): Hủy khi chủ lịch mất quyền hoặc lịch hẹn bị tắt
owner.request("PUT", acl, [], 204)
public.request("POST", public_path + "/bookings", {**booking_input, "start": slots[5]["start"]}, 404)
public.request("PUT", manage, {"start": slots[5]["start"]}, 404)
owner.request("PUT", acl, [{"principalType": "user", "principalId": guest_user["id"], "role": "edit"}], 204)
# OpenSpec Scenario (booking-pages): Chủ lịch sửa hoặc hủy sự kiện liên kết hay xóa lịch
linked = occurrence(owner, host_cal, **slot_range)[0]
linked_path = "/events/" + linked["eventId"]
linked_body = owner.request("GET", linked_path)
linked_body.pop("id")
linked_body["when"].update(slots[5])
linked_body["resourceIds"] = [room_id]
linked_body["guests"] = [{"email": external}]
owner.request("PUT", linked_path + "?scope=all", linked_body)
assert public.request("GET", manage)["when"]["start"] == slots[5]["start"]
public.request("PUT", manage, {"start": slots[10]["start"]})
assert owner.request("GET", linked_path)["when"]["start"] == slots[10]["start"]
room = owner.request("POST", "/availability", {"userIds": [], "resourceIds": [room_id], "range": slot_range,
                                               "durationMinutes": 30})
assert slots[10] in room[0]["intervals"] and slots[5] not in room[0]["intervals"]
mail_for(external, linked_body["title"], "REQUEST", 2)
owner.request("DELETE", linked_path + "?scope=all", status=204)
assert public.request("GET", manage)["status"] == "cancelled"
mail_for(visitor, schedule["title"], "CANCEL", 3)
assert slots[10] in public.request("GET", slots_path)

next_visitor = f"calendar-delete-{RUN}@example.test"
public.request("POST", public_path + "/bookings", {**booking_input, "email": next_visitor})
delete_invite = owner.request("POST", "/events", event(host_cal, "Delete calendar", guests=[{"email": external}]))
mail_for(external, delete_invite["title"], "REQUEST")
owner.request("DELETE", f"/calendars/{host_cal}", status=204)
mail_for(external, delete_invite["title"], "CANCEL")
mail_for(next_visitor, schedule["title"], "CANCEL")
deadline = time.monotonic() + 25
while time.monotonic() < deadline:
    if any(alarm["title"] in n["message"] for n in owner.request("GET", "/notifications")):
        break
    time.sleep(0.2)
else:
    raise AssertionError("An invalid legacy reminder prevented delivery of a valid reminder")
print("Backend review regressions passed")
