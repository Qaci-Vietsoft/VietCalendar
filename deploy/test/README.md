# VietCalendar MVP test deployment

- The Docker API runs on Render Free in Singapore. Render sleeps after 15 minutes without traffic. The keep-alive workflow requests `/healthz` every 10 minutes using the `RENDER_API_URL` repository variable. Delays in GitHub Actions can still allow the service to sleep.
- Postgres runs on Supabase Free. Set `DATABASE_URL` to the session-mode pooler connection with TLS and `PUBLIC_URL` to the Render API origin. The API applies migrations on startup. Set `SEED_DEMO=0` to disable demo data.
- Render Free blocks SMTP. Select Mailjet’s HTTPS Send API v3.1 with `MAIL_TRANSPORT` and set `MAILJET_API_KEY`, `MAILJET_SECRET_KEY`, and `SMTP_FROM`. The sender must be verified in Mailjet. Remove `SMTP_DISABLED` to enable the outbox worker. Mailjet sends the calendar as `invite.ics` with its iCalendar method.

## OAuth and desktop releases

- Google uses a Desktop OAuth client in Testing mode. Add testers to the consent screen’s test user list and enable Calendar read/write access.
- Microsoft Entra uses a public client with the `http://localhost` redirect URI. Enable personal and organizational accounts and grant `Calendars.ReadWrite`.
- The desktop release build reads the `VIETCALENDAR_SERVER_URL` repository variable and the `VIETCAL_GOOGLE_CLIENT_ID`, `VIETCAL_GOOGLE_CLIENT_SECRET`, and `VIETCAL_MS_CLIENT_ID` repository secrets.
- Pushing a `v*` tag publishes installers for Windows, macOS, and Linux, then deploys the tagged commit to the Render test server. Merges to `main` leave the published installers and test server at the current release.

## Run the API locally

In `deploy/test/`, use a private environment file outside the repo with `DATABASE_URL` and, if needed, `PUBLIC_URL`. Set `DEPLOY_ENV_FILE` to its absolute path.

```sh
docker compose --env-file "$DEPLOY_ENV_FILE" up -d --build --wait
curl --fail http://127.0.0.1:3400/healthz
docker compose --env-file "$DEPLOY_ENV_FILE" down
```

This Compose stack disables outbound mail. Tailscale Funnel was previously used for the hosted test endpoint and can still expose the local API if needed.
