"""Exercise the invitation lifecycle against the Compose API and Mailpit."""
import json
import re
import time
from email import policy
from email.parser import BytesParser
from http.cookiejar import CookieJar
from urllib.request import Request, build_opener, HTTPCookieProcessor, urlopen

api = build_opener(HTTPCookieProcessor(CookieJar()))
base = "http://127.0.0.1:3000/api/v1"
mail = "http://127.0.0.1:8025/api/v1"


def request(method, path, body=None):
    data = json.dumps(body).encode() if body is not None else None
    headers = {"Content-Type": "application/json"} if data is not None else {}
    with api.open(Request(base + path, data, headers, method=method)) as response:
        return json.loads(response.read() or "null")


def capture(subject, sequence, method):
    for _ in range(100):
        for row in json.load(urlopen(mail + "/messages"))["messages"]:
            if row["Subject"] != subject:
                continue
            msg = BytesParser(policy=policy.default).parsebytes(urlopen(mail + "/message/" + row["ID"] + "/raw").read())
            for part in msg.walk():
                if part.get_content_type() != "text/calendar":
                    continue
                ics = part.get_payload(decode=True).decode()
                if f"SEQUENCE:{sequence}" in ics.splitlines():
                    assert "METHOD:" + method in ics
                    return re.search(r"UID:([^\r\n]+)", ics)[1], msg.get_body(preferencelist=("plain",)).get_content()
        time.sleep(0.2)
    raise AssertionError(f"Missing calendar mail {sequence}")


request("POST", "/auth/login", {"email": "admin@vietcalendar.local", "password": "VietCalendarDemo"})
event = {"calendarId": "admin-personal", "title": f"Compose invitation {time.time_ns()}", "kind": "event", "busy": True,
         "guests": [{"email": "external@example.test"}], "resourceIds": [], "reminders": [],
         "when": {"startDate": "2026-03-01", "endDate": "2026-03-02", "timezone": "Asia/Ho_Chi_Minh"}}
path = "/events/" + request("POST", "/events", event)["id"]
uid, text = capture(event["title"], 1, "REQUEST")
link = re.search(r"/invites/[a-f0-9]{64}", text)[0]
assert request("PUT", link + "/rsvp", {"answer": "maybe", "note": "From Mailpit"})["answer"] == "maybe"
assert request("GET", path + "/attendees")[0]["note"] == "From Mailpit"
event["location"] = "Meeting room"
request("PUT", path + "?scope=all", event)
assert capture(event["title"], 2, "REQUEST")[0] == uid
request("DELETE", path + "?scope=all")
assert capture(event["title"], 3, "CANCEL")[0] == uid

# Public booking on the seeded schedule: confirmation and cancellation carry the private link.
now = time.time()
window = time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime(now + 3600)), time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime(now + 21 * 86400))
slots = request("GET", f"/public/tu-van/slots?start={window[0]}&end={window[1]}")
assert slots, "Seeded schedule has no open slots"
booking = request("POST", "/public/tu-van/bookings", {"start": slots[0]["start"], "name": "Khách Mailpit", "email": "visitor@example.test"})
manage = "/bookings/" + booking["manageUrl"].split("/bookings/")[1]
uid, text = capture("Tư vấn 30 phút", 0, "REQUEST")
assert booking["manageUrl"] in text
request("DELETE", manage)
assert capture("Tư vấn 30 phút", 1, "CANCEL")[0] == uid
assert request("GET", manage)["status"] == "cancelled"
