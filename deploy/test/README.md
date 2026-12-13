# VietCalendar test deployment

Use a dedicated Supabase Postgres project with the Data API disabled. Save
`DATABASE_URL` in a private env file outside this checkout with mode `600`.
Use the session-mode pooler URL on port 5432 with `sslmode=require`.

From this directory, set `DEPLOY_ENV_FILE` to the absolute path of that file
and run:

```sh
docker compose --env-file "$DEPLOY_ENV_FILE" up -d --build --wait
curl --fail http://127.0.0.1:3400/healthz
docker compose --env-file "$DEPLOY_ENV_FILE" down
```

The API applies migrations on startup and skips demo data. SMTP delivery is
disabled. Once a Funnel URL is available, set `PUBLIC_URL` in the private env
file and recreate the container.

## Desktop releases

Set the GitHub Actions variable `VIETCALENDAR_SERVER_URL` to the public HTTPS
API URL. Set repository secrets `VIETCAL_GOOGLE_CLIENT_ID`,
`VIETCAL_GOOGLE_CLIENT_SECRET`, and `VIETCAL_MS_CLIENT_ID` for the desktop OAuth
clients. The build embeds these values in the distributed binaries. Use Google's
installed-app client credentials, which are intended for distribution as part
of a native app. A `v*` tag publishes the desktop packages to GitHub Releases.
The packages use unsigned Windows and macOS builds for testers.
