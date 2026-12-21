# End-to-end tests (Playwright)

Browser tests for critical server-rendered and hydrated flows.

## Current coverage

- Server-rendered home page and member login
- Theme and language controls
- Admin access, member validation and CRUD, last-admin protections, sorting, and delete confirmation
- Wishlist flows for member, participant, and admin roles

## Run locally

For a full suite run, build a release binary first. Debug WASM hydrates more slowly.

```bash
# Terminal 1 — Postgres + release server
docker compose up -d db
cp -n .env.example .env
cargo leptos build --release --precompress
set -a && source .env && set +a
LEPTOS_SITE_ROOT=target/site LEPTOS_SITE_ADDR=127.0.0.1:3000 ./target/release/bandman
```

```bash
# Terminal 2 — Playwright
cd end2end
npm install
npx playwright install chromium webkit
npx playwright test
```

During development, `cargo leptos watch` is enough for focused runs.

Useful partial runs:

```bash
npm run test:changed
npm run test:failed
```

CI always runs the full suite.

## Adding tests

1. Prefer `data-testid` hooks over brittle CSS/text-only selectors when possible.
2. Use `gotoHydrated()` and `reloadHydrated()` from `tests/helpers.ts`.
3. Use the UI only for the behavior under test. Create and delete supporting songs through the API helpers in `tests/wishlist-fixtures.ts`.
4. Tag layout, navigation, and viewport checks with `@mobile`. The mobile project runs only those tests.
5. Keep wishlist data unique per role and process so tests can run in parallel.
6. Admin tests that change the member list use the `admin-members` lock.
