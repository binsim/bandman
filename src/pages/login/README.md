# Login page

**Status:** Implemented

## Purpose

Members sign in with their name and a password. There is no public registration.

## Behaviour

1. The form asks for name and password.
2. The server checks the Argon2id hash. Every failure shows the same message.
3. Wrong passwords for a known name add a growing delay, capped at 5 minutes.
4. A successful login stores a random session token in an HTTP-only cookie for 30 days.
   The database stores only the SHA-256 hash of that token.
5. The cookie is `Secure` unless `COOKIE_SECURE=false` (local HTTP).
6. A signed-in member who opens `/login` is sent home.
7. Logout deletes the session and clears the cookie.

## First admin

Set `ADMIN_NAME` and `ADMIN_PASSWORD` before the first start. The app sets them on the
seeded admin once, while no active admin has a password. Later changes to those
variables are ignored. Remove `ADMIN_PASSWORD` from the environment after that.

## Other members

An admin creates the member, then creates a setup link for that member. The link is
`/setup/<token>`, works once, expires after 48 hours, and signs the member in after they
choose a password. Creating a link signs that member out everywhere.

Members change their password at `/account/password`. That signs out their other sessions.

## Related files

- [`mod.rs`](mod.rs) — login form
- [`../setup/mod.rs`](../setup/mod.rs) — setup link
- [`../account/password.rs`](../account/password.rs) — change password
- [`../../auth/mod.rs`](../../auth/mod.rs) — server functions
