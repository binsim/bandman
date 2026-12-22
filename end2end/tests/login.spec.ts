import {
  expect,
  test,
  type APIRequestContext,
  type Browser,
} from "@playwright/test";
import {
  ADMIN_FILE,
  ADMIN_PASSWORD,
  ADMIN_USERNAME,
  MEMBER_USERNAME,
  expireSetupLink,
  gotoHydrated,
  setPassword,
} from "./helpers";

const USER_ICON = "user-icon";

async function signIn(
  request: APIRequestContext,
  name: string,
  password: string,
) {
  const response = await request.post("/api/login", {
    form: { name, password },
  });
  expect(response.ok()).toBeTruthy();
}

async function rejectLogin(
  request: APIRequestContext,
  name: string,
  password: string,
) {
  const response = await request.post("/api/login", {
    form: { name, password },
  });
  expect(response.ok()).toBeFalsy();
}

async function deleteMember(request: APIRequestContext, memberId: string) {
  const deleted = await request.post("/api/admin_delete_member", {
    form: { member_id: memberId },
  });
  expect(deleted.ok()).toBeTruthy();
}

async function setMemberPassword(
  browser: Browser,
  name: string,
  password: string,
) {
  const admin = await browser.newContext({ storageState: ADMIN_FILE });
  await setPassword(admin, name, password);
  await admin.close();
}

test.describe("No user logged in", () => {
  test.beforeEach(async ({ page }) => {
    await gotoHydrated(page, "/login");
  });

  test("requires a name and password", async ({ page }) => {
    await expect(page.getByTestId("login-help")).toHaveText(
      /admin.*link|link.*admin/i,
    );
    await page.getByTestId("login-submit").click();
    await expect(page.getByTestId("login-error")).toBeVisible();
  });

  test(
    "a wrong password shows a generic error",
    { tag: "@mobile" },
    async ({ page }) => {
      const password = page.getByTestId("login-password");
      const toggle = page.getByTestId("login-show-password");
      await expect(page.getByTestId("login-form")).toBeVisible();
      await page.getByTestId("login-name").fill(MEMBER_USERNAME);
      await password.fill("not-the-password");
      await expect(password).toHaveAttribute("type", "password");
      await expect(toggle).toHaveAttribute("aria-pressed", "false");
      await expect(toggle).toHaveAttribute(
        "aria-label",
        /show password|passwort anzeigen/i,
      );
      await toggle.click();
      await expect(password).toHaveAttribute("type", "text");
      await expect(password).toHaveValue("not-the-password");
      await expect(toggle).toHaveAttribute("aria-pressed", "true");
      await toggle.click();
      await expect(password).toHaveAttribute("type", "password");
      await toggle.click();

      const response = page.waitForResponse(
        (result) =>
          result.url().includes("/api/login") &&
          result.request().method() === "POST",
      );
      await password.press("Enter");
      expect((await response).status()).toBe(401);
      await expect(page.getByTestId("login-error")).toHaveText(
        /incorrect|falsch/i,
      );
      await expect(page.getByTestId("login-error")).toHaveAttribute(
        "role",
        "alert",
      );
      await expect(page).toHaveURL(/\/login$/);
      await expect(password).toHaveAttribute("type", "password");
      await expect(password).toBeFocused();
      await expect(page.getByTestId("login-name")).toBeEnabled();
      await expect(password).toBeEnabled();
    },
  );

  test("a server error does not look like a wrong password", async ({
    page,
  }) => {
    await page.route("**/api/login**", (route) =>
      route.fulfill({ status: 500, body: "unavailable" }),
    );
    await page.getByTestId("login-name").fill(MEMBER_USERNAME);
    await page.getByTestId("login-password").fill("not-the-password");
    await page.getByTestId("login-submit").click();
    await expect(page.getByTestId("login-error")).toHaveText(
      /not available|nicht möglich/i,
    );
  });

  test("the fifth failure starts a countdown", async ({ page }) => {
    await page.getByTestId("login-name").fill(`missing-${Date.now()}`);
    await page.getByTestId("login-password").fill("not-the-password");
    for (let attempt = 0; attempt < 5; attempt++) {
      await page.getByTestId("login-submit").click();
      await expect(page.getByTestId("login-error")).toBeVisible();
    }
    await expect(page.getByTestId("login-submit")).toBeDisabled();
    await expect(page.getByTestId("login-submit")).toHaveText(
      /try again|erneut versuchen/i,
    );
    await expect(page.getByTestId("login-name")).toBeEnabled();
    await expect(page.getByTestId("login-password")).toBeEnabled();
    await page.reload();
    await page.locator("body[data-hydrated='true']").waitFor();
    await expect(page.getByTestId("login-submit")).toBeDisabled();
    await expect(page.getByTestId("login-submit")).toHaveText(
      /try again|erneut versuchen/i,
    );
  });

  test("logging in opens the home page", async ({ page }) => {
    await page.getByTestId("login-name").fill(ADMIN_USERNAME);
    await page.getByTestId("login-password").fill(ADMIN_PASSWORD);
    await page.getByTestId("login-submit").click();
    await expect(page).toHaveURL(/\/$/);
    await expect(page.getByTestId(USER_ICON)).toBeVisible();
  });

  test("sends security headers", async ({ request }) => {
    const response = await request.get("/login");
    expect(response.headers()["x-frame-options"]).toBe("DENY");
    expect(response.headers()["x-content-type-options"]).toBe("nosniff");
    expect(response.headers()["content-security-policy"]).toContain(
      "frame-ancestors 'none'",
    );
    expect(response.headers()["referrer-policy"]).toBe(
      "strict-origin-when-cross-origin",
    );
    expect(response.headers()["strict-transport-security"]).toBeUndefined();
  });
});

test.describe("setup link", () => {
  test("can be used once and leaves the token out of the address bar", async ({
    browser,
    page,
  }) => {
    const context = await browser.newContext({ storageState: ADMIN_FILE });
    const name = `Setup ${Date.now()}`;
    const created = await context.request.post("/api/admin_create_member", {
      form: { name, role: "member" },
    });
    expect(created.ok()).toBeTruthy();
    const member = await created.json();
    const link = await context.request.post("/api/admin_create_setup_link", {
      form: { member_id: member.id },
    });
    expect(link.ok()).toBeTruthy();
    const path = (await link.json()) as string;
    await context.close();

    await gotoHydrated(page, path);
    await expect(page).toHaveURL(/\/setup$/);
    await expect(page.getByTestId("setup-greeting")).toContainText(name);
    const headers = await page.request.get(path);
    expect(headers.headers()["referrer-policy"]).toBe("no-referrer");
    expect(headers.headers()["cache-control"]).toBe("no-store");

    await expect(page.getByTestId("password-strength")).toHaveAttribute(
      "data-level",
      "weak",
    );
    await page.getByTestId("setup-password").fill("short");
    await page.getByTestId("setup-submit").click();
    await expect(page.getByTestId("setup-error")).toBeVisible();
    await page.getByTestId("setup-password").fill("setup-password-1");
    await page.getByTestId("setup-confirm").fill("setup-password-2");
    await page.getByTestId("setup-submit").click();
    await expect(page.getByTestId("setup-error")).toHaveText(
      /do not match|stimmen nicht/i,
    );
    await page.getByTestId("setup-password").fill("setup-pass");
    await expect(page.getByTestId("password-strength")).toHaveAttribute(
      "data-level",
      "fair",
    );
    await page.getByTestId("setup-password").fill("setup-password-1");
    await expect(page.getByTestId("password-strength")).toHaveAttribute(
      "data-level",
      "strong",
    );
    await page.getByTestId("setup-confirm").fill("setup-password-1");
    await page.getByTestId("setup-submit").click();
    await expect(page).toHaveURL(/\/$/);
    await expect(page.getByTestId(USER_ICON)).toBeVisible();

    await gotoHydrated(page, path);
    await expect(page.getByTestId("setup-error")).toBeVisible();

    const admin = await browser.newContext({ storageState: ADMIN_FILE });
    await deleteMember(admin.request, member.id);
    await admin.close();
  });

  test("an expired link shows the invalid-link message", async ({
    browser,
    page,
  }) => {
    const context = await browser.newContext({ storageState: ADMIN_FILE });
    const name = `Expired ${Date.now()}`;
    const created = await context.request.post("/api/admin_create_member", {
      form: { name, role: "member" },
    });
    expect(created.ok()).toBeTruthy();
    const member = await created.json();
    const link = await context.request.post("/api/admin_create_setup_link", {
      form: { member_id: member.id },
    });
    expect(link.ok()).toBeTruthy();
    const path = (await link.json()) as string;
    await context.close();

    expireSetupLink(member.id);
    await gotoHydrated(page, path);
    await expect(page.getByTestId("setup-title")).toBeVisible();
    await expect(page.getByTestId("setup-error")).toHaveText(
      /invalid or has expired|ungültig oder abgelaufen/i,
    );
    await expect(page.getByTestId("setup-form")).toHaveCount(0);

    const admin = await browser.newContext({ storageState: ADMIN_FILE });
    await deleteMember(admin.request, member.id);
    await admin.close();
  });

  test("a member can change their password without being signed out", async ({
    page,
    browser,
    request,
  }) => {
    const name = `Password ${Date.now()}`;
    const admin = await browser.newContext({ storageState: ADMIN_FILE });
    const created = await admin.request.post("/api/admin_create_member", {
      form: { name, role: "member" },
    });
    expect(created.ok()).toBeTruthy();
    const member = await created.json();
    await setPassword(admin, name, "first-password-1");
    await admin.close();

    await signIn(page.request, name, "first-password-1");
    await gotoHydrated(page, "/");
    await expect(page.getByTestId("user-icon")).toBeVisible();

    const other = await browser.newContext();
    await signIn(other.request, name, "first-password-1");
    const otherPage = await other.newPage();
    await gotoHydrated(otherPage, "/");
    await expect(otherPage.getByTestId("user-icon")).toBeVisible();

    await page.getByTestId("user-icon").click();
    await page.getByTestId("change-password-link").click();
    await page.getByTestId("account-password-title").waitFor();
    await expect(page.getByTestId("password-strength")).toHaveAttribute(
      "data-level",
      "weak",
    );
    await page.getByTestId("account-current").fill("wrong-password");
    await page.getByTestId("account-new").fill("second-password-1");
    await page.getByTestId("account-confirm").fill("second-password-1");
    await page.getByTestId("account-password-submit").click();
    await expect(page.getByTestId("account-password-error")).toHaveText(
      /current password is incorrect|aktuelle Passwort ist falsch/i,
    );
    for (let attempt = 0; attempt < 4; attempt++) {
      await rejectLogin(request, name, "wrong-password");
    }
    await page.getByTestId("account-current").fill("first-password-1");
    await page.getByTestId("account-password-submit").click();
    await expect(page.getByTestId("account-password-error")).toHaveText(
      /too many attempts|zu viele Versuche/i,
    );
    await expect(page.getByTestId("account-password-success")).toHaveCount(0);
    await page.getByTestId("account-new").fill("second-password-1");
    await page.getByTestId("account-confirm").fill("second-password-2");
    await page.getByTestId("account-password-submit").click();
    await expect(page.getByTestId("account-password-error")).toHaveText(
      /do not match|stimmen nicht/i,
    );
    await page.getByTestId("account-confirm").fill("second-password-1");
    await expect(async () => {
      if ((await page.getByTestId("account-password-success").count()) === 0) {
        await page.getByTestId("account-password-submit").click();
      }
      await expect(page.getByTestId("account-password-success")).toBeVisible({
        timeout: 1_000,
      });
    }).toPass({ timeout: 10_000 });
    await expect(page.getByTestId("user-icon")).toBeVisible();
    await gotoHydrated(otherPage, "/");
    await expect(otherPage.getByTestId("login-btn")).toBeVisible();
    await other.close();

    const cleanup = await browser.newContext();
    await signIn(cleanup.request, name, "second-password-1");
    await rejectLogin(cleanup.request, name, "first-password-1");
    await cleanup.close();
    const adminCleanup = await browser.newContext({ storageState: ADMIN_FILE });
    await deleteMember(adminCleanup.request, member.id);
    await adminCleanup.close();
  });
});

test.describe("Admin session", () => {
  test("a failed logout keeps the session", async ({ page }) => {
    await signIn(page.request, ADMIN_USERNAME, ADMIN_PASSWORD);
    await gotoHydrated(page, "/");
    await expect(page.getByTestId(USER_ICON)).toBeVisible();

    await page.route("**/api/logout**", (route) =>
      route.fulfill({ status: 500, body: "unavailable" }),
    );
    await page.getByTestId("user-icon").click();
    const failed = page.waitForResponse((result) =>
      result.url().includes("/api/logout"),
    );
    await page.getByTestId("logout-button").click();
    expect((await failed).status()).toBe(500);
    await expect(page.getByTestId(USER_ICON)).toBeVisible();
    await expect(page).not.toHaveURL(/\/login/);

    await page.unroute("**/api/logout**");
    await page.getByTestId("logout-button").click();
    await expect(page).toHaveURL(/\/login$/);
    await expect(page.getByTestId("login-form")).toBeVisible();
  });

  test("logout ends the session", async ({ page }) => {
    await signIn(page.request, ADMIN_USERNAME, ADMIN_PASSWORD);
    await gotoHydrated(page, "/");
    await page.getByTestId("user-icon").click();
    await page.getByTestId("logout-button").click();
    await expect(page).toHaveURL(/\/login$/);
    await expect(page.getByTestId("login-form")).toBeVisible();
    await gotoHydrated(page, "/admin");
    await expect(page.getByTestId("admin-access-denied")).toBeVisible();
  });

  test("redirects signed-in users home", async ({ browser }) => {
    const context = await browser.newContext({ storageState: ADMIN_FILE });
    const page = await context.newPage();
    await gotoHydrated(page, "/login");
    await expect(page).toHaveURL(/\/$/);
    await context.close();
  });

  test("setup links need a confirmation and skip the own account", async ({
    browser,
  }) => {
    const context = await browser.newContext({ storageState: ADMIN_FILE });
    const page = await context.newPage();
    const name = `Confirm ${Date.now()}`;
    const created = await context.request.post("/api/admin_create_member", {
      form: { name, role: "member" },
    });
    expect(created.ok()).toBeTruthy();
    const member = await created.json();

    await gotoHydrated(page, "/admin");
    const ownRow = page.locator(
      `[data-testid="admin-member-row"][data-member-name="${ADMIN_USERNAME}"]`,
    );
    await expect(ownRow.getByTestId("admin-setup-link")).toBeDisabled();

    const row = page.locator(
      `[data-testid="admin-member-row"][data-member-name="${name}"]`,
    );
    await row.getByTestId("admin-setup-link").click();
    await expect(page.getByTestId("admin-setup-hint")).toBeVisible();
    await expect(page.getByTestId("admin-setup-url")).toHaveCount(0);
    await expect(page.getByTestId("admin-setup-close")).toHaveText(
      /cancel|abbrechen/i,
    );
    await page.route("**/api/admin_create_setup_link**", (route) =>
      route.fulfill({ status: 500, body: "unavailable" }),
    );
    await page.getByTestId("admin-setup-confirm").click();
    await expect(page.getByTestId("admin-setup-error")).toBeVisible();
    await expect(page.getByTestId("admin-setup-hint")).toBeVisible();
    await expect(page.getByTestId("admin-setup-confirm")).toBeEnabled();
    await expect(page.getByTestId("admin-setup-url")).toHaveCount(0);

    await page.unroute("**/api/admin_create_setup_link**");
    await page.getByTestId("admin-setup-confirm").click();
    await expect(page.getByTestId("admin-setup-hint")).toBeVisible();
    await expect(page.getByTestId("admin-setup-url")).toBeVisible();
    await expect(page.getByTestId("admin-setup-error")).toHaveCount(0);
    await expect(page.getByTestId("admin-setup-confirm")).toHaveCount(0);
    await expect(page.getByTestId("admin-setup-copy")).toBeVisible();
    await expect(page.getByTestId("admin-setup-close")).toHaveText(
      /close|schließen/i,
    );

    await deleteMember(context.request, member.id);
    await context.close();
  });
});

test("an inactive member cannot sign in", async ({ browser }) => {
  const name = `Inactive ${Date.now()}`;
  const admin = await browser.newContext({ storageState: ADMIN_FILE });
  const created = await admin.request.post("/api/admin_create_member", {
    form: { name, role: "member" },
  });
  expect(created.ok()).toBeTruthy();
  const member = await created.json();
  await setMemberPassword(browser, name, "inactive-password-1");
  const memberSession = await browser.newContext();
  await signIn(memberSession.request, name, "inactive-password-1");
  await memberSession.close();

  const deactivated = await admin.request.post(
    "/api/admin_update_member_details",
    {
      form: { member_id: member.id, name, role: "member", active: false },
    },
  );
  expect(deactivated.ok()).toBeTruthy();
  await rejectLogin(admin.request, name, "inactive-password-1");

  await deleteMember(admin.request, member.id);
  await admin.close();
});

test("a new setup link replaces the old password", async ({ browser }) => {
  const name = `Reset ${Date.now()}`;
  const admin = await browser.newContext({ storageState: ADMIN_FILE });
  const created = await admin.request.post("/api/admin_create_member", {
    form: { name, role: "member" },
  });
  expect(created.ok()).toBeTruthy();
  const member = await created.json();
  await setMemberPassword(browser, name, "first-password-1");
  const memberSession = await browser.newContext();
  await signIn(memberSession.request, name, "first-password-1");

  await setMemberPassword(browser, name, "second-password-1");
  await rejectLogin(memberSession.request, name, "first-password-1");
  await signIn(memberSession.request, name, "second-password-1");

  await deleteMember(admin.request, member.id);
  await memberSession.close();
  await admin.close();
});

test("a locked account shows the remaining wait after reload", async ({
  browser,
  page,
  request,
}) => {
  const name = `Lock ${Date.now()}`;
  const admin = await browser.newContext({ storageState: ADMIN_FILE });
  const created = await admin.request.post("/api/admin_create_member", {
    form: { name, role: "member" },
  });
  expect(created.ok()).toBeTruthy();
  const member = await created.json();
  await setPassword(admin, name, "lock-password-1");
  await admin.close();

  for (let attempt = 0; attempt < 5; attempt++) {
    await rejectLogin(request, name, "not-the-password");
  }

  await gotoHydrated(page, "/login");
  await page.evaluate(() => localStorage.removeItem("bandman-login-wait"));
  await page.getByTestId("login-name").fill(name);
  await page.getByTestId("login-password").fill("not-the-password");
  await page.getByTestId("login-submit").click();
  await expect(page.getByTestId("login-error")).toBeVisible();
  await expect(page.getByTestId("login-submit")).toBeDisabled();
  await expect(page.getByTestId("login-submit")).toHaveText(
    /try again|erneut versuchen/i,
  );

  await page.evaluate(() => localStorage.removeItem("bandman-login-wait"));
  await page.reload();
  await page.locator("body[data-hydrated='true']").waitFor();
  await page.getByTestId("login-name").fill(name);
  await page.getByTestId("login-password").fill("not-the-password");
  await page.getByTestId("login-submit").click();
  await expect(page.getByTestId("login-error")).toBeVisible();
  await expect(page.getByTestId("login-submit")).toBeDisabled();
  await expect(page.getByTestId("login-submit")).toHaveText(
    /try again|erneut versuchen/i,
  );

  const cleanup = await browser.newContext({ storageState: ADMIN_FILE });
  await deleteMember(cleanup.request, member.id);
  await cleanup.close();
});

test.describe("return after login", () => {
  test("opens the page that asked for a login", async ({ page, browser }) => {
    await gotoHydrated(page, "/wishlist");
    await page.getByTestId("login-btn").click();
    await expect(page).toHaveURL(/\/login\?next=\/wishlist/);
    await page.getByTestId("login-name").fill(ADMIN_USERNAME);
    await page.getByTestId("login-password").fill(ADMIN_PASSWORD);
    await page.getByTestId("login-submit").click();
    await expect(page).toHaveURL(/\/wishlist$/);
    await expect(page.getByTestId(USER_ICON)).toBeVisible();

    const signedIn = await browser.newContext({ storageState: ADMIN_FILE });
    const signedInPage = await signedIn.newPage();
    await gotoHydrated(signedInPage, "/login?next=https://evil.example");
    await expect(signedInPage).toHaveURL(/\/$/);
    await signedIn.close();
  });
});

test("pages do not load custom font files", async ({ page }) => {
  const fontRequests: string[] = [];
  page.on("request", (request) => {
    if (
      /fonts\.(googleapis|gstatic)\.com|\.woff2?(?:$|\?)/.test(request.url())
    ) {
      fontRequests.push(request.url());
    }
  });
  await gotoHydrated(page, "/login");
  expect(fontRequests).toEqual([]);
});
