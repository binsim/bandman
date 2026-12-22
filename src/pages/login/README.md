# Login page

**Status:** Implemented

## Purpose

Members sign in with their name and a password. There is no public registration.

## Behaviour

1. The form asks for name and password.
2. The server counts the attempt first, then checks the Argon2id hash. Unknown names,
   wrong passwords, and locked accounts show the same message.
3. The first four failures do not lock the account. From the fifth failure the delay
   grows: 1s, 2s, 4s, up to 5 minutes. The form waits for the same times, including
   after a reload. A locked account returns the remaining wait with the same error.
4. A successful login stores a random session token in an HTTP-only cookie. The
   database keeps the session for 30 days and extends it at most once a day while it
   is used. The cookie itself lasts 400 days.
5. The cookie is `Secure` unless `COOKIE_SECURE=false` (local HTTP).
6. After login, the app returns to the page in `next` when that value is a local path.
7. Logout deletes the session and clears the cookie.

## First admin

Set `ADMIN_NAME` and `ADMIN_PASSWORD` before the first start. The app sets them on the
seeded admin once, while no active admin has a password. Later changes to those
variables are ignored. Remove `ADMIN_PASSWORD` from the environment after that.

## Other members

An admin creates the member, then creates a setup link for that member. Creating a
link needs a confirmation, signs the member out everywhere, and makes the old password
invalid. The link is `/setup/<token>`, works once, expires after 48 hours, and signs
the member in after they choose a password. An admin cannot create a setup link for
their own account.

Members change their password at `/account/password`. That signs out their other sessions.
New passwords show a strength meter: red until 10 characters, yellow when the length
is valid, green from 15 characters with at least 8 different characters.

## Related files

- [`mod.rs`](mod.rs) — login form
- [`../setup/mod.rs`](../setup/mod.rs) — setup link
- [`../account/password.rs`](../account/password.rs) — change password
- [`../../auth/mod.rs`](../../auth/mod.rs) — server functions
