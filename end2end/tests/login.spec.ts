import { expect, test } from "@playwright/test";
import {
  ADMIN_FILE,
  ADMIN_PASSWORD,
  ADMIN_USERNAME,
  MEMBER_FILE,
  MEMBER_USERNAME,
  PARTICIPANT_FILE,
  gotoHydrated,
  setPassword,
} from "./helpers";

const USER_ICON = "user-icon";
const TOPBAR_NAVIGATION_CONTAINER = "topbar-navigation-container";

test.describe("No user logged in", () => {
  test.beforeEach(async ({ page }) => {
    await gotoHydrated(page, "/login");
  });

  test("Titlebar shows reduced information", async ({ page }) => {
    await expect(page.getByTestId(USER_ICON)).toBeHidden();
    await expect(page.getByTestId(TOPBAR_NAVIGATION_CONTAINER)).toBeHidden();
  });

  test(
    "Login form gets displayed in the center",
    { tag: "@mobile" },
    async ({ page }) => {
      await expect(page.getByTestId("login-form")).toBeVisible();
      await expect(page.getByTestId("login-name")).toBeVisible();
      await expect(page.getByTestId("login-password")).toBeVisible();
    },
  );

  test("requires a name and password", async ({ page }) => {
    await page.getByTestId("login-submit").click();
    await expect(page.getByTestId("login-error")).toBeVisible();
  });

  test("explains how to get a password", async ({ page }) => {
    await expect(page.getByTestId("login-help")).toHaveText(
      /admin.*link|link.*admin/i,
    );
  });

  test("the eye button shows and hides the password", async ({ page }) => {
    const password = page.getByTestId("login-password");
    const toggle = page.getByTestId("login-show-password");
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
    await expect(page).toHaveURL(/\/login$/);

    await toggle.click();
    await expect(password).toHaveAttribute("type", "password");
    await expect(toggle).toHaveAttribute("aria-pressed", "false");
  });

  test("a wrong password shows a generic error", async ({ page }) => {
    await page.getByTestId("login-name").fill(MEMBER_USERNAME);
    await page.getByTestId("login-password").fill("not-the-password");
    await page.getByTestId("login-show-password").click();
    await expect(page.getByTestId("login-password")).toHaveAttribute(
      "type",
      "text",
    );
    const response = page.waitForResponse(
      (result) =>
        result.url().includes("/api/login") &&
        result.request().method() === "POST",
    );
    await page.getByTestId("login-password").press("Enter");
    expect((await response).status()).toBe(401);
    await expect(page.getByTestId("login-error")).toHaveText(
      /incorrect|falsch/i,
    );
    await expect(page.getByTestId("login-error")).toHaveAttribute(
      "role",
      "alert",
    );
    await expect(page).toHaveURL(/\/login$/);
    await expect(page.getByTestId("login-password")).toHaveAttribute(
      "type",
      "password",
    );
    await expect(page.getByTestId("login-password")).toBeFocused();
    await expect(page.getByTestId("login-name")).toBeEnabled();
    await expect(page.getByTestId("login-password")).toBeEnabled();
  });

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
    await expect(page.getByTestId("login-submit")).toBeEnabled({
      timeout: 5_000,
    });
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
    const context = await browser.newContext();
    await context.request.post("/api/login", {
      form: { name: ADMIN_USERNAME, password: ADMIN_PASSWORD },
    });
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

    const admin = await browser.newContext();
    await admin.request.post("/api/login", {
      form: { name: ADMIN_USERNAME, password: ADMIN_PASSWORD },
    });
    await admin.request.post("/api/admin_delete_member", {
      form: { member_id: member.id },
    });
    await admin.close();
  });

  test("a member can change their password without being signed out", async ({
    page,
    browser,
  }) => {
    const name = `Password ${Date.now()}`;
    const admin = await browser.newContext();
    await admin.request.post("/api/login", {
      form: { name: ADMIN_USERNAME, password: ADMIN_PASSWORD },
    });
    const created = await admin.request.post("/api/admin_create_member", {
      form: { name, role: "member" },
    });
    expect(created.ok()).toBeTruthy();
    const member = await created.json();
    await setPassword(admin, name, "first-password-1");
    await admin.close();

    await gotoHydrated(page, "/login");
    await page.getByTestId("login-name").fill(name);
    await page.getByTestId("login-password").fill("first-password-1");
    await page.getByTestId("login-submit").click();
    await expect(page.getByTestId("user-icon")).toBeVisible();

    const other = await browser.newContext();
    const otherPage = await other.newPage();
    await gotoHydrated(otherPage, "/login");
    await otherPage.getByTestId("login-name").fill(name);
    await otherPage.getByTestId("login-password").fill("first-password-1");
    await otherPage.getByTestId("login-submit").click();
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
    for (let attempt = 0; attempt < 4; attempt++) {
      await page.getByTestId("account-password-submit").click();
      await expect(page.getByTestId("account-password-error")).toHaveText(
        /current password is incorrect|aktuelle Passwort ist falsch/i,
      );
    }
    await page.getByTestId("account-password-submit").click();
    await expect(page.getByTestId("account-password-error")).toHaveText(
      /too many attempts|zu viele Versuche/i,
    );
    await page.getByTestId("account-current").fill("first-password-1");
    await page.getByTestId("account-password-submit").click();
    await expect(page.getByTestId("account-password-error")).toHaveText(
      /too many attempts|zu viele Versuche/i,
    );
    await expect(page.getByTestId("account-password-success")).toHaveCount(0);
    await page.getByTestId("account-current").fill("first-password-1");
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
    const newPassword = await cleanup.request.post("/api/login", {
      form: { name, password: "second-password-1" },
    });
    expect(newPassword.ok()).toBeTruthy();
    const oldPassword = await cleanup.request.post("/api/login", {
      form: { name, password: "first-password-1" },
    });
    expect(oldPassword.ok()).toBeFalsy();
    await cleanup.request.post("/api/login", {
      form: { name: ADMIN_USERNAME, password: ADMIN_PASSWORD },
    });
    await cleanup.request.post("/api/admin_delete_member", {
      form: { member_id: member.id },
    });
    await cleanup.close();
  });
});

test("a failed logout keeps the session", async ({ page }) => {
  await gotoHydrated(page, "/login");
  await page.getByTestId("login-name").fill(ADMIN_USERNAME);
  await page.getByTestId("login-password").fill(ADMIN_PASSWORD);
  await page.getByTestId("login-submit").click();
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
  await gotoHydrated(page, "/login");
  await page.getByTestId("login-name").fill(ADMIN_USERNAME);
  await page.getByTestId("login-password").fill(ADMIN_PASSWORD);
  await page.getByTestId("login-submit").click();
  await expect(page.getByTestId(USER_ICON)).toBeVisible();
  await page.getByTestId("user-icon").click();
  await page.getByTestId("logout-button").click();
  await expect(page).toHaveURL(/\/login$/);
  await expect(page.getByTestId("login-form")).toBeVisible();
  await gotoHydrated(page, "/admin");
  await expect(page.getByTestId("admin-access-denied")).toBeVisible();
});

test("an inactive member cannot sign in", async ({ browser }) => {
  const name = `Inactive ${Date.now()}`;
  const admin = await browser.newContext();
  await admin.request.post("/api/login", {
    form: { name: ADMIN_USERNAME, password: ADMIN_PASSWORD },
  });
  const created = await admin.request.post("/api/admin_create_member", {
    form: { name, role: "member" },
  });
  expect(created.ok()).toBeTruthy();
  const member = await created.json();
  await setPassword(admin, name, "inactive-password-1");
  const activeLogin = await admin.request.post("/api/login", {
    form: { name, password: "inactive-password-1" },
  });
  expect(activeLogin.ok()).toBeTruthy();

  await admin.request.post("/api/login", {
    form: { name: ADMIN_USERNAME, password: ADMIN_PASSWORD },
  });
  const deactivated = await admin.request.post(
    "/api/admin_update_member_details",
    {
      form: { member_id: member.id, name, role: "member", active: false },
    },
  );
  expect(deactivated.ok()).toBeTruthy();
  const inactiveLogin = await admin.request.post("/api/login", {
    form: { name, password: "inactive-password-1" },
  });
  expect(inactiveLogin.ok()).toBeFalsy();

  await admin.request.post("/api/login", {
    form: { name: ADMIN_USERNAME, password: ADMIN_PASSWORD },
  });
  await admin.request.post("/api/admin_delete_member", {
    form: { member_id: member.id },
  });
  await admin.close();
});

test("a new setup link replaces the old password", async ({ browser }) => {
  const name = `Reset ${Date.now()}`;
  const admin = await browser.newContext();
  await admin.request.post("/api/login", {
    form: { name: ADMIN_USERNAME, password: ADMIN_PASSWORD },
  });
  const created = await admin.request.post("/api/admin_create_member", {
    form: { name, role: "member" },
  });
  expect(created.ok()).toBeTruthy();
  const member = await created.json();
  await setPassword(admin, name, "first-password-1");
  const oldLogin = await admin.request.post("/api/login", {
    form: { name, password: "first-password-1" },
  });
  expect(oldLogin.ok()).toBeTruthy();

  await admin.request.post("/api/login", {
    form: { name: ADMIN_USERNAME, password: ADMIN_PASSWORD },
  });
  await setPassword(admin, name, "second-password-1");
  const staleLogin = await admin.request.post("/api/login", {
    form: { name, password: "first-password-1" },
  });
  expect(staleLogin.ok()).toBeFalsy();
  const newLogin = await admin.request.post("/api/login", {
    form: { name, password: "second-password-1" },
  });
  expect(newLogin.ok()).toBeTruthy();

  await admin.request.post("/api/login", {
    form: { name: ADMIN_USERNAME, password: ADMIN_PASSWORD },
  });
  await admin.request.post("/api/admin_delete_member", {
    form: { member_id: member.id },
  });
  await admin.close();
});

test("a locked account shows the remaining wait after reload", async ({
  browser,
  page,
}) => {
  const name = `Lock ${Date.now()}`;
  const admin = await browser.newContext();
  await admin.request.post("/api/login", {
    form: { name: ADMIN_USERNAME, password: ADMIN_PASSWORD },
  });
  const created = await admin.request.post("/api/admin_create_member", {
    form: { name, role: "member" },
  });
  expect(created.ok()).toBeTruthy();
  const member = await created.json();
  await setPassword(admin, name, "lock-password-1");
  await admin.close();

  await gotoHydrated(page, "/login");
  await page.getByTestId("login-name").fill(name);
  await page.getByTestId("login-password").fill("not-the-password");
  for (let attempt = 0; attempt < 8; attempt++) {
    await expect(page.getByTestId("login-submit")).toBeEnabled({
      timeout: 20_000,
    });
    await page.getByTestId("login-submit").click();
    await expect(page.getByTestId("login-error")).toBeVisible();
  }
  await expect(page.getByTestId("login-submit")).toBeDisabled();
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

  const cleanup = await browser.newContext();
  await cleanup.request.post("/api/login", {
    form: { name: ADMIN_USERNAME, password: ADMIN_PASSWORD },
  });
  await cleanup.request.post("/api/admin_delete_member", {
    form: { member_id: member.id },
  });
  await cleanup.close();
});

test.describe("return after login", () => {
  test("opens the page that asked for a login", async ({ page }) => {
    await gotoHydrated(page, "/wishlist");
    await page.getByTestId("login-btn").click();
    await expect(page).toHaveURL(/\/login\?next=\/wishlist/);
    await page.getByTestId("login-name").fill(ADMIN_USERNAME);
    await page.getByTestId("login-password").fill(ADMIN_PASSWORD);
    await page.getByTestId("login-submit").click();
    await expect(page).toHaveURL(/\/wishlist$/);
    await expect(page.getByTestId(USER_ICON)).toBeVisible();
    await page.getByTestId("user-icon").click();
    await page.getByTestId("logout-button").click();
    await expect(page).toHaveURL(/\/login$/);
    await gotoHydrated(page, "/login?next=https://evil.example");
    await page.getByTestId("login-name").fill(ADMIN_USERNAME);
    await page.getByTestId("login-password").fill(ADMIN_PASSWORD);
    await page.getByTestId("login-submit").click();
    await expect(page).toHaveURL(/\/$/);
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

test.describe("Admin logged in", () => {
  test.use({ storageState: ADMIN_FILE });
  test.beforeEach(async ({ page }) => {
    await gotoHydrated(page, "/login");
  });

  test("redirects signed-in users home", async ({ page }) => {
    await expect(page).toHaveURL(/\/$/);
  });

  test("setup links need a confirmation and skip the own account", async ({
    page,
    browser,
  }) => {
    const name = `Confirm ${Date.now()}`;
    const admin = await browser.newContext();
    await admin.request.post("/api/login", {
      form: { name: ADMIN_USERNAME, password: ADMIN_PASSWORD },
    });
    const created = await admin.request.post("/api/admin_create_member", {
      form: { name, role: "member" },
    });
    expect(created.ok()).toBeTruthy();
    const member = await created.json();
    await admin.close();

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
    await page.getByTestId("admin-setup-confirm").click();
    await expect(page.getByTestId("admin-setup-hint")).toBeVisible();
    await expect(page.getByTestId("admin-setup-url")).toBeVisible();
    await expect(page.getByTestId("admin-setup-confirm")).toHaveCount(0);
    await expect(page.getByTestId("admin-setup-copy")).toBeVisible();
    await expect(page.getByTestId("admin-setup-close")).toHaveText(
      /close|schließen/i,
    );

    const cleanup = await browser.newContext();
    await cleanup.request.post("/api/login", {
      form: { name: ADMIN_USERNAME, password: ADMIN_PASSWORD },
    });
    await cleanup.request.post("/api/admin_delete_member", {
      form: { member_id: member.id },
    });
    await cleanup.close();
  });

  test("a failed setup link can be created again in the same dialog", async ({
    page,
    browser,
  }) => {
    const name = `Retry ${Date.now()}`;
    const admin = await browser.newContext();
    await admin.request.post("/api/login", {
      form: { name: ADMIN_USERNAME, password: ADMIN_PASSWORD },
    });
    const created = await admin.request.post("/api/admin_create_member", {
      form: { name, role: "member" },
    });
    expect(created.ok()).toBeTruthy();
    const member = await created.json();
    await admin.close();

    await gotoHydrated(page, "/admin");
    const row = page.locator(
      `[data-testid="admin-member-row"][data-member-name="${name}"]`,
    );
    await row.getByTestId("admin-setup-link").click();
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
    await expect(page.getByTestId("admin-setup-url")).toBeVisible();
    await expect(page.getByTestId("admin-setup-error")).toHaveCount(0);

    const cleanup = await browser.newContext();
    await cleanup.request.post("/api/login", {
      form: { name: ADMIN_USERNAME, password: ADMIN_PASSWORD },
    });
    await cleanup.request.post("/api/admin_delete_member", {
      form: { member_id: member.id },
    });
    await cleanup.close();
  });
});

test.describe("Participant logged in", () => {
  test.use({ storageState: PARTICIPANT_FILE });
  test.beforeEach(async ({ page }) => {
    await gotoHydrated(page, "/login");
  });

  test("redirects signed-in users home", async ({ page }) => {
    await expect(page).toHaveURL(/\/$/);
  });
});

test.describe("Member logged in", () => {
  test.use({ storageState: MEMBER_FILE });
  test.beforeEach(async ({ page }) => {
    await gotoHydrated(page, "/login");
  });

  test("redirects signed-in users home", async ({ page }) => {
    await expect(page).toHaveURL(/\/$/);
  });
});
