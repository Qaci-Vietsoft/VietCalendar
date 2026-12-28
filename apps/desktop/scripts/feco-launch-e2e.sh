#!/usr/bin/env bash
set -euo pipefail

# End-to-end verification of VietCalendar desktop launched the way F-Launcher launches it
# against the local F-Eco dev stack (Hydra 4444/4445, Kratos 4433, feco-server 8080) and
# VietCalendar dev server (3191).
#
# Checks:
#   1. Signed in via F-Eco SSO (launch code -> VietCalendar /api/v1/auth/feco/exchange)
#      with an explicitly configured VietCalendar server.
#   2. Calendars loaded (> 0).
#   3. A second launch hands off and exits without creating a second window/process.

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../../.." && pwd)"
FECO_DIR="${FECO_DIR:?Set FECO_DIR to your local F-Eco (f-ecosystem-software) checkout}"
FECO_SERVER="${FECO_SERVER_URL:-http://127.0.0.1:8080}"
HYDRA_PUBLIC="${FECO_ISSUER_URL:-http://127.0.0.1:4444}"
KRATOS_PUBLIC="${FECO_KRATOS_URL:-http://127.0.0.1:4433}"
ADMIN_EMAIL="${FECO_ADMIN_EMAIL:-admin@f-eco.local}"
ADMIN_PASS="${FECO_ADMIN_PASSWORD:-$(cat "$FECO_DIR/.dev/admin-password")}"
LAUNCHER_CID="${FECO_LAUNCHER_CLIENT_ID:-$(cat "$FECO_DIR/.dev/launcher-client-id")}"
VC_CID="${FECO_CLIENT_ID:-$(cat "$FECO_DIR/.dev/vietcalendar-client-id")}"
VIETCAL_URL="${VIETCALENDAR_SERVER_URL:-http://127.0.0.1:3191}"
VIETCAL_HEALTH="${VIETCAL_HEALTH_URL:-${VIETCAL_URL%/}/healthz}"

for url in "$FECO_SERVER/healthz" "$HYDRA_PUBLIC/health/ready" "$KRATOS_PUBLIC/health/ready" "$VIETCAL_HEALTH"; do
  if ! curl -sf -o /dev/null "$url"; then
    echo "ERROR: Required dev endpoint is not reachable: $url" >&2
    exit 1
  fi
done

BIN="${VIETCALENDAR_BIN:-$ROOT_DIR/target/debug/vietcalendar-desktop}"
if [[ ! -x "$BIN" ]]; then
  echo "==> Building vietcalendar-desktop..."
  cargo build --manifest-path "$ROOT_DIR/Cargo.toml" -p vietcalendar-desktop --locked
fi

TMP_DIR="$(mktemp -d)"
LOG_1="$TMP_DIR/instance1.log"
LOG_2="$TMP_DIR/instance2.log"
APP_DATA="$TMP_DIR/appdata"
mkdir -p "$APP_DATA"

PID_1=""
cleanup() {
  if [[ -n "$PID_1" ]] && kill -0 "$PID_1" 2>/dev/null; then
    kill "$PID_1" 2>/dev/null || true
    wait "$PID_1" 2>/dev/null || true
  fi
  rm -rf "$TMP_DIR"
}
trap cleanup EXIT

echo "==> Obtaining F-Launcher token and real launch codes for $ADMIN_EMAIL..."
CODES_JSON="$(python3 - "$FECO_SERVER" "$HYDRA_PUBLIC" "$KRATOS_PUBLIC" "$ADMIN_EMAIL" "$ADMIN_PASS" "$LAUNCHER_CID" "$VC_CID" <<'PY'
import base64, hashlib, http.cookiejar, json, os, re, secrets, sys, urllib.parse, urllib.request

feco_server, hydra, kratos, email, password, launcher_cid, vc_cid = sys.argv[1:8]

class NoRedirect(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, req, fp, code, msg, headers, newurl):
        return None

cj = http.cookiejar.CookieJar()
opener = urllib.request.build_opener(urllib.request.HTTPCookieProcessor(cj), NoRedirect())

def req_json(url, data=None, headers=None):
    h = dict(headers or {})
    body = None
    if data is not None:
        body = json.dumps(data).encode()
        h.setdefault("Content-Type", "application/json")
    r = urllib.request.Request(url, data=body, headers=h)
    with opener.open(r, timeout=10) as resp:
        return resp.status, json.loads(resp.read().decode())

def follow_to_prefix(url, stop_prefix):
    for _ in range(15):
        try:
            r = urllib.request.Request(url)
            with opener.open(r, timeout=10) as resp:
                return resp.status, resp.geturl(), resp.read().decode("utf-8", "ignore")
        except urllib.error.HTTPError as e:
            if e.code in (301, 302, 303, 307, 308):
                loc = e.headers.get("Location", "")
                if loc.startswith(stop_prefix):
                    return e.code, loc, ""
                if loc.startswith("/"):
                    p = urllib.parse.urlparse(url)
                    loc = f"{p.scheme}://{p.netloc}{loc}"
                url = loc
                continue
            raise
    raise RuntimeError(f"Too many redirects waiting for {stop_prefix}")

# 1. Kratos API login to establish session cookie in CookieJar
_, flow = req_json(f"{kratos}/self-service/login/api")
# Wait: browser flow sets session cookie for Hydra login challenge
req_k = urllib.request.Request(f"{kratos}/self-service/login/browser")
try:
    with opener.open(req_k, timeout=10) as r:
        login_html = r.read().decode("utf-8", "ignore")
        flow_url = r.geturl()
except urllib.error.HTTPError as e:
    loc = e.headers.get("Location", "")
    _, flow_url, login_html = follow_to_prefix(loc, "http://invalid-stop")

flow_id = urllib.parse.parse_qs(urllib.parse.urlparse(flow_url).query).get("flow", [""])[0]
if not flow_id:
    m = re.search(r'flow=([a-f0-9-]+)', login_html)
    flow_id = m.group(1) if m else ""

_, flow_obj = req_json(f"{kratos}/self-service/login/flows?id={flow_id}")
csrf = ""
for node in flow_obj.get("ui", {}).get("nodes", []):
    attrs = node.get("attributes", {})
    if attrs.get("name") == "csrf_token":
        csrf = attrs.get("value", "")

form = urllib.parse.urlencode({
    "method": "password",
    "identifier": email,
    "password": password,
    "csrf_token": csrf,
}).encode()
try:
    r = urllib.request.Request(flow_obj["ui"]["action"], data=form, headers={"Content-Type": "application/x-www-form-urlencoded"})
    with opener.open(r, timeout=10) as resp:
        pass
except urllib.error.HTTPError as e:
    if e.code not in (301, 302, 303):
        raise

def oauth_pkce(client_id, redirect_uri, scope):
    verifier = base64.urlsafe_b64encode(secrets.token_bytes(32)).rstrip(b"=").decode()
    challenge = base64.urlsafe_b64encode(hashlib.sha256(verifier.encode()).digest()).rstrip(b"=").decode()
    state = secrets.token_urlsafe(16)
    params = urllib.parse.urlencode({
        "client_id": client_id,
        "response_type": "code",
        "scope": scope,
        "redirect_uri": redirect_uri,
        "state": state,
        "code_challenge": challenge,
        "code_challenge_method": "S256",
    })
    _, loc, body = follow_to_prefix(f"{hydra}/oauth2/auth?{params}", redirect_uri)
    if not loc.startswith(redirect_uri):
        # Consent screen: submit accept
        m_action = re.search(r'<form[^>]+action=["\']([^"\']+)["\']', body)
        if not m_action:
            raise RuntimeError(f"Expected redirect or consent form, got {loc}")
        action = m_action.group(1)
        if action.startswith("/"):
            p = urllib.parse.urlparse(loc)
            action = f"{p.scheme}://{p.netloc}{action}"
        fields = re.findall(r'<input[^>]+name=["\']([^"\']+)["\'][^>]*value=["\']([^"\']*)["\']', body)
        checkboxes = [(name, "on") for name in re.findall(r'type=["\']checkbox["\'][^>]*name=["\']([^"\']+)["\']', body)]
        c_form = urllib.parse.urlencode(fields + checkboxes + [("action", "accept")]).encode()
        try:
            r = urllib.request.Request(action, data=c_form, headers={"Content-Type": "application/x-www-form-urlencoded"})
            with opener.open(r, timeout=10) as resp:
                loc = resp.geturl()
        except urllib.error.HTTPError as e:
            if e.code in (301, 302, 303):
                _, loc, _ = follow_to_prefix(e.headers["Location"], redirect_uri)
            else:
                raise
    qs = urllib.parse.parse_qs(urllib.parse.urlparse(loc).query)
    if "code" not in qs:
        raise RuntimeError(f"OAuth redirect missing code: {loc}")
    code = qs["code"][0]
    t_form = urllib.parse.urlencode({
        "grant_type": "authorization_code",
        "code": code,
        "redirect_uri": redirect_uri,
        "client_id": client_id,
        "code_verifier": verifier,
    }).encode()
    r = urllib.request.Request(f"{hydra}/oauth2/token", data=t_form, headers={"Content-Type": "application/x-www-form-urlencoded"})
    with opener.open(r, timeout=10) as resp:
        return json.loads(resp.read().decode())["access_token"]

# 2. Ensure user has consented to VietCalendar scopes (so headless launch-code works)
oauth_pkce(vc_cid, "http://127.0.0.1:47280/callback", "openid offline_access profile email")
# 3. Get F-Launcher token
launcher_token = oauth_pkce(launcher_cid, "http://127.0.0.1:47201/callback", "openid offline_access profile")

# 4. Mint two launch codes via POST /v1/launch-codes
codes = []
for _ in range(2):
    _, res = req_json(
        f"{feco_server}/v1/launch-codes",
        data={"client_id": vc_cid},
        headers={"Authorization": f"Bearer {launcher_token}"},
    )
    codes.append(res["code"])

print(json.dumps({"code1": codes[0], "code2": codes[1]}))
PY
)"

CODE_1="$(python3 -c 'import sys,json; print(json.loads(sys.argv[1])["code1"])' "$CODES_JSON")"
CODE_2="$(python3 -c 'import sys,json; print(json.loads(sys.argv[1])["code2"])' "$CODES_JSON")"

echo "==> Launching primary vietcalendar-desktop (with VIETCALENDAR_SERVER_URL)..."
env VIETCALENDAR_SERVER_URL="$VIETCAL_URL" \
  FECO_APP_DATA_DIR="$APP_DATA" \
  FECO_SERVER_URL="$FECO_SERVER/" \
  FECO_ISSUER_URL="$HYDRA_PUBLIC/" \
  FECO_CLIENT_ID="$VC_CID" \
  FECO_LAUNCH_CODE="$CODE_1" \
  "$BIN" >"$LOG_1" 2>&1 &
PID_1=$!

signed_in=0
cals_loaded=0
for _ in $(seq 1 40); do
  if ! kill -0 "$PID_1" 2>/dev/null; then
    echo "ERROR: Primary vietcalendar-desktop exited prematurely:" >&2
    cat "$LOG_1" >&2
    exit 1
  fi
  if grep -q '\[vietcalendar\] auth=signed_in' "$LOG_1"; then
    signed_in=1
  fi
  if grep -qE '\[vietcalendar\] calendars_loaded=[1-9][0-9]*' "$LOG_1"; then
    cals_loaded=1
  fi
  if [[ "$signed_in" -eq 1 && "$cals_loaded" -eq 1 ]]; then
    break
  fi
  sleep 0.5
done

if [[ "$signed_in" -ne 1 ]]; then
  echo "ERROR: Did not sign in via SSO within timeout. Log:" >&2
  cat "$LOG_1" >&2
  exit 1
fi
if [[ "$cals_loaded" -ne 1 ]]; then
  echo "ERROR: Calendars were not loaded within timeout. Log:" >&2
  cat "$LOG_1" >&2
  exit 1
fi

echo "==> Launching second vietcalendar-desktop (must hand off and exit without opening a 2nd window)..."
set +e
env VIETCALENDAR_SERVER_URL="$VIETCAL_URL" \
  FECO_APP_DATA_DIR="$APP_DATA" \
  FECO_SERVER_URL="$FECO_SERVER/" \
  FECO_ISSUER_URL="$HYDRA_PUBLIC/" \
  FECO_CLIENT_ID="$VC_CID" \
  FECO_LAUNCH_CODE="$CODE_2" \
  timeout 5 "$BIN" >"$LOG_2" 2>&1
rc2=$?
set -e

if [[ "$rc2" -ne 0 ]]; then
  echo "ERROR: Second launch exited with status $rc2 (expected 0 handoff). Log:" >&2
  cat "$LOG_2" >&2
  exit 1
fi

if ! kill -0 "$PID_1" 2>/dev/null; then
  echo "ERROR: Primary instance died after second launch." >&2
  exit 1
fi

echo "PASS: F-Eco launch E2E succeeded (SSO signed in, calendars loaded, single-instance handoff verified)."
