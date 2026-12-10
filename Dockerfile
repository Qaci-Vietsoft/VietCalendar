FROM rust:1.95-bookworm AS backend
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY crates crates
COPY apps/desktop apps/desktop
COPY apps/api-rs apps/api-rs
COPY docs/api-contract.yaml docs/api-contract.yaml
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/src/target \
    cargo build --locked --release --manifest-path apps/api-rs/Cargo.toml \
    && cp target/release/vietcalendar-api /usr/local/bin/

FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y --no-install-recommends curl && rm -rf /var/lib/apt/lists/*
COPY --from=backend /usr/local/bin/vietcalendar-api /usr/local/bin/
ENV HOST=0.0.0.0 PORT=3000
USER 65534:65534
EXPOSE 3000
CMD ["vietcalendar-api"]
