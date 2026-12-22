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

  test("a wrong password shows a generic error", async ({ page }) => {
    await page.getByTestId("login-name").fill(MEMBER_USERNAME);
    await page.getByTestId("login-password").fill("not-the-password");
    const response = page.waitForResponse(
      (result) =>
        result.url().includes("/api/login") &&
        result.request().method() === "POST",
    );
    await page.getByTestId("login-submit").click();
    expect((await response).status()).toBe(401);
    await expect(page.getByTestId("login-error")).toHaveText(
      /incorrect|falsch/i,
    );
    await expect(page.getByTestId("login-error")).toHaveAttribute(
      "role",
      "alert",
    );
    await expect(page).toHaveURL(/\/login$/);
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

    await page.getByTestId("user-icon").click();
    await page.getByTestId("change-password-link").click();
    await page.getByTestId("account-password-title").waitFor();
    await page.getByTestId("account-current").fill("first-password-1");
    await page.getByTestId("account-new").fill("second-password-1");
    await page.getByTestId("account-confirm").fill("second-password-1");
    await page.getByTestId("account-password-submit").click();
    await expect(page.getByTestId("account-password-success")).toBeVisible();
    await expect(page.getByTestId("user-icon")).toBeVisible();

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
  });
});

test("pages do not load custom font files", async ({ page }) => {
  const fontRequests: string[] = [];
  page.on("request", (request) => {
    if (/fonts\.(googleapis|gstatic)\.com|\.woff2?(?:$|\?)/.test(request.url())) {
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
    await expect(page.getByTestId("admin-setup-url")).toHaveCount(0);
    await page.getByTestId("admin-setup-confirm").click();
    await expect(page.getByTestId("admin-setup-url")).toBeVisible();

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
