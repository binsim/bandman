# End-to-end tests (Playwright)

Browser tests for critical server-rendered and hydrated flows.

## Current coverage

- Server-rendered home page and member login
- Theme and language controls
- Admin access, member validation and CRUD, last-admin protections, sorting, and delete confirmation
- Finance access, GbR expenses, gigs, planned fees, member shares, payouts, carry-over, partial repayments, and private expenses
- Wishlist flows for member, participant, and admin roles
- Song and medley detail pages, including editing, labels, feedback, and medley membership
- Program rounds, moving songs from the wishlist, phone placement buttons, and detail links
- Plan sections, special wishes, notes, finishing entries, drag-and-drop removal, medley updates, and detail links for songs, medleys, and special wishes

## Run locally

`cargo leptos watch` is enough to run the app and the tests locally.

```bash
# Terminal 1 — Postgres + app
docker compose up -d db
cp -n .env.example .env
cargo leptos watch
```

```bash
# Terminal 2 — Playwright
cd end2end
npm install
npx playwright install chromium webkit
npx playwright test
```

A full suite run is faster against a release build, because debug WASM hydrates more slowly. CI uses that release build.

```bash
# Terminal 1 — Postgres + release server
docker compose up -d db
cp -n .env.example .env
cargo leptos build --release --precompress
set -a && source .env && set +a
LEPTOS_SITE_ROOT=target/site LEPTOS_SITE_ADDR=127.0.0.1:3000 ./target/release/bandman
```

Useful partial runs:

```bash
npm run test:changed
npm run test:failed
```

## Adding tests

1. Prefer `data-testid` hooks over brittle CSS/text-only selectors when possible.
2. Use `gotoHydrated()` and `reloadHydrated()` from `tests/helpers.ts`.
3. Use the UI only for the behavior under test. Create and delete supporting songs through the API helpers in `tests/wishlist-fixtures.ts`, and supporting finance entries through `tests/finance/fixtures.ts`.
4. Tag layout, navigation, and viewport checks with `@mobile`. The mobile project runs only those tests.
5. Keep wishlist data unique per role and test run (`testRunId`) so tests can run in parallel. All workers share one run ID.
6. Admin tests that change the member list use the `admin-members` lock.
7. GbR payout and carry-over tests share one ledger, so they use the `finance-books` lock. Access, form, expense, and unpaid gig tests can run in parallel and clean up by id.
