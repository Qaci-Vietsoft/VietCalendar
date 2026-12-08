FROM node:22-bookworm-slim AS web
WORKDIR /app
RUN corepack enable
COPY package.json pnpm-lock.yaml pnpm-workspace.yaml ./
COPY apps/web/package.json apps/web/package.json
COPY packages/shared/package.json packages/shared/package.json
RUN pnpm install --frozen-lockfile
COPY tsconfig.base.json ./
COPY apps/web apps/web
COPY packages/shared packages/shared
RUN pnpm --filter @vietcalendar/web... build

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
COPY --from=web /app/apps/web/dist /app/web
ENV HOST=0.0.0.0 PORT=3000 WEB_ROOT=/app/web
USER 65534:65534
EXPOSE 3000
CMD ["vietcalendar-api"]
