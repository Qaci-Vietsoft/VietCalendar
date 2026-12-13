mod alarms;
mod availability;
mod db;
mod events;
mod feco;
mod holiday_source;
mod http;
mod ics;
mod invitations;
mod mail;
mod routes;
mod schedules;
#[cfg(test)]
mod sso_tests;
mod subscriptions;

use sqlx::postgres::PgPoolOptions;
use std::env;
use tokio::{signal, sync::watch};
use vietcal_core::{holidays, lunar, time};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let mail = (env::var("SMTP_DISABLED").as_deref() != Ok("1"))
        .then(mail::Mailer::from_env)
        .transpose()?;
    let database = env::var("DATABASE_URL").unwrap_or_else(|_| {
        "postgresql://vietcalendar:vietcalendar@127.0.0.1:5432/vietcalendar".into()
    });
    let pool = PgPoolOptions::new()
        .max_connections(20)
        .connect(&database)
        .await?;
    db::migrate(&pool, env::var("SEED_DEMO").as_deref() != Ok("0")).await?;
    let app = http::app(pool.clone())?;
    let host = env::var("HOST").unwrap_or_else(|_| "127.0.0.1".into());
    let port = env::var("PORT").unwrap_or_else(|_| "3000".into()).parse()?;
    let listener = tokio::net::TcpListener::bind((host.as_str(), port)).await?;
    eprintln!("Listening on {}", listener.local_addr()?);
    let (stop, stopping) = watch::channel(());
    let mailer = mail.map(|mail| tokio::spawn(mail.run(pool.clone(), stopping.clone())));
    let alarms = tokio::spawn(alarms::run(pool.clone(), stopping.clone()));
    let subs = tokio::spawn(subscriptions::run(pool.clone(), stopping.clone()));
    let holidays = tokio::spawn(holiday_source::run(stopping));
    let result = axum::serve(listener, app)
        .with_graceful_shutdown(shutdown())
        .await;
    let _ = stop.send(());
    let _ = tokio::join!(
        async {
            if let Some(mailer) = mailer {
                let _ = mailer.await;
            }
        },
        alarms,
        subs,
        holidays
    );
    pool.close().await;
    Ok(result?)
}

async fn shutdown() {
    #[cfg(unix)]
    {
        let mut terminate = signal::unix::signal(signal::unix::SignalKind::terminate())
            .expect("register SIGTERM handler");
        tokio::select! {
            _ = signal::ctrl_c() => {}
            _ = terminate.recv() => {}
        }
    }
    #[cfg(not(unix))]
    let _ = signal::ctrl_c().await;
}
