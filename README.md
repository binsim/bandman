# Bandman

[![CI](https://github.com/binsim/bandman/actions/workflows/ci.yml/badge.svg)](https://github.com/binsim/bandman/actions/workflows/ci.yml)
[![Rust](https://img.shields.io/badge/rust-stable-orange.svg)](https://www.rust-lang.org/)
[![Leptos](https://img.shields.io/badge/leptos-0.8-blue.svg)](https://leptos.dev/)
[![License](https://img.shields.io/badge/License-MIT-yellow.svg)](#license)

## Quick start (local)

### Prerequisites

- Rust (stable), `wasm32-unknown-unknown` target
- [`cargo-leptos`](https://github.com/leptos-rs/cargo-leptos)
- Dart Sass (`sass` on `PATH`) — used by cargo-leptos for SCSS
- Docker (for Postgres)

```bash
npm install --global sass@1.105.0
rustup target add wasm32-unknown-unknown
cargo install cargo-leptos --locked
```

### Database

```bash
cp .env.example .env
docker compose up -d db
```

For an optional database GUI, start only the database and pgAdmin with
`docker compose --profile dev up -d db pgadmin`.
Open [http://127.0.0.1:5050](http://127.0.0.1:5050) and sign in with
`admin@bandman.dev` / `bandman`. The `bandman` database is pre-registered and connects
automatically using the development database credentials.

### Run the app

```bash
cargo leptos watch
```

The app server-renders each page and hydrates it in the browser, so forms and controls
remain interactive. Open [http://127.0.0.1:3000](http://127.0.0.1:3000) and sign in with
`ADMIN_NAME` and `ADMIN_PASSWORD` from `.env`. The app applies those values once, on the
first start, while no admin has a password. After that, remove `ADMIN_PASSWORD` from `.env`.
Do not use the example password from `.env.example` in production, and do not set
`COOKIE_SECURE=false` there.

### Publish with Docker Compose

```bash
docker compose up -d
```

Before publishing, replace the development database credentials in `.env`. Set
`ADMIN_NAME` and `ADMIN_PASSWORD` for the first start, then remove `ADMIN_PASSWORD`.
Do not keep the example values from `.env.example`. Leave `COOKIE_SECURE` unset or set
it to `true` so the session cookie is only sent over HTTPS. The app, PostgreSQL, and
pgAdmin bind to localhost. nginx on the same host is the public entry point.

### Deployment behind nginx

The app throttles password guesses per member name. nginx should add a limit per IP
address in front of the login endpoint. In the `http` block:

```nginx
limit_req_zone $binary_remote_addr zone=bandman_login:10m rate=10r/m;
```

nginx allows only 1 MB per request by default. File uploads for discussion
attachments and finance receipts need a higher limit:

```nginx
client_max_body_size 55m;
```

A backup must include both the database and the `uploads/` directory.

In the `server` block that proxies Bandman:

```nginx
location = /api/login {
    limit_req zone=bandman_login burst=5 nodelay;
    limit_req_status 429;
    proxy_pass http://127.0.0.1:3000;
}
```

After deploying this login, existing sessions stop working and members have no password
yet. Sign in as the admin from `.env`, create a setup link for each member on the admin
page, and send each link to that member personally. Creating a link signs that member
out and makes the old password invalid. A link belongs to one member, works once, and
expires after 48 hours. Then remove `ADMIN_PASSWORD` from the environment.

## TODO

- [ ] Program page: live sync of the current song. When a member switches the current
  song, all connected members switch too (WebSocket).
- [ ] Program page: PDF upload per member and song.
