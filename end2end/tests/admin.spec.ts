import {
  APIRequestContext,
  expect,
  Locator,
  Page,
  test,
} from "@playwright/test";
import {
  ADMIN_FILE,
  cleanupTestMembers,
  gotoHydrated,
  isAdminTestMemberName,
  isArraySorted,
  MEMBER_FILE,
  PARTICIPANT_FILE,
  reloadHydrated,
} from "./helpers";
import { randomUUID } from "node:crypto";

const ADD_MEMBER_NAME_INPUT = "admin-member-name";
const ADD_MEMBER_ROLE_SELECT = "admin-member-role";
const ADD_MEMBER_CREATE_BUTTON = "admin-create-member";
const ADD_MEMBER_ERROR = "admin-member-error";

const MEMBER_ROW_NAME_INPUT = "admin-member-name-input";
const MEMBER_ROW_ROLE_SELECT = "admin-member-role-select";
const MEMBER_ROW_STATUS = "admin-toggle-active";
const MEMBER_ROW_SAVE_BUTTON = "admin-save-member";
const MEMBER_ROW_RESET_BUTTON = "admin-reset-member";
const MEMBER_ROW_DELETE_BUTTON = "admin-delete-member";
const MEMBER_ROW_ERROR = "admin-row-error";

const DELETE_POPUP_CONFIRM_DELETE_BUTTON = "admin-confirm-delete";
const DELETE_POPUP_CANCEL_DELETE_BUTTON = "admin-cancel-delete";
const BASE_URL = process.env.PLAYWRIGHT_BASE_URL ?? "http://127.0.0.1:3000";
const ADMIN_TEST_LABEL_PATTERN =
  /^Label [0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f](?: updated)?$/i;

async function getSongLabels(
  context: APIRequestContext,
): Promise<{ id: string; name: string }[]> {
  const response = await context.post("/api/wishlist_list");
  if (!response.ok()) {
    throw new Error(
      `Could not list song labels for test cleanup: ${await response.text()}`,
    );
  }
  const wishlist = (await response.json()) as {
    metadata: { labels: { id: string; name: string }[] };
  };
  return wishlist.metadata.labels;
}

async function deleteAdminTestLabels(
  context: APIRequestContext,
): Promise<void> {
  const labels = await getSongLabels(context);
  for (const label of labels.filter(({ name }) =>
    ADMIN_TEST_LABEL_PATTERN.test(name),
  )) {
    const response = await context.post("/api/admin_delete_song_label", {
      form: { id: label.id },
    });
    if (!response.ok()) {
      throw new Error(
        `Could not delete test label "${label.name}": ${await response.text()}`,
      );
    }
  }
}

test.describe("No user logged in", () => {
  test.beforeEach(async ({ page }) => {
    await gotoHydrated(page, "/admin");
  });

  test("page should not be accessible", async ({ page }) => {
    await expect(page.getByTestId("admin-access-denied")).toBeVisible();
  });
});

test.describe("Member user logged in", () => {
  test.use({ storageState: MEMBER_FILE });
  test.beforeEach(async ({ page }) => {
    await gotoHydrated(page, "/admin");
  });

  test("page should not be accessible", async ({ page }) => {
    await expect(page.getByTestId("admin-access-denied")).toBeVisible();
  });
});

test.describe("Participant user logged in", () => {
  test.use({ storageState: PARTICIPANT_FILE });
  test.beforeEach(async ({ page }) => {
    await gotoHydrated(page, "/admin");
  });

  test("page should not be accessible", async ({ page }) => {
    await expect(page.getByTestId("admin-access-denied")).toBeVisible();
  });
});

test.describe("Admin settings layout", () => {
  test.use({ storageState: ADMIN_FILE });

  test("settings sections are visible and linked from the sidebar", async ({
    page,
  }) => {
    await gotoHydrated(page, "/admin");
    const members = page.getByTestId("admin-members-section");
    const metadata = page.getByTestId("admin-song-metadata-section");
    const categories = page.getByTestId("admin-song-categories-section");
    const labels = page.getByTestId("admin-song-labels-section");
    const navigation = page.getByTestId("admin-settings-navigation");
    const metadataSubitems = page.getByTestId(
      "admin-settings-metadata-subitems",
    );

    await expect(members).toBeVisible();
    await expect(metadata).toBeHidden();
    await expect(categories).toBeHidden();
    await expect(labels).toBeHidden();
    await expect(page.getByTestId("admin-member-create-section")).toBeVisible();
    await expect(metadataSubitems).toBeHidden();
    await expect(
      page.getByTestId("admin-settings-toggle-metadata"),
    ).toHaveAttribute("aria-expanded", "false");
    const mainWidth = await page
      .locator("body > main")
      .evaluate((element) => element.getBoundingClientRect().width);
    expect(mainWidth).toBeGreaterThan(
      (await page.evaluate(() => innerWidth)) * 0.9,
    );
    await expect(
      navigation.getByTestId("admin-settings-nav-members"),
    ).toHaveText("All members");
    await expect(
      navigation.getByTestId("admin-settings-nav-metadata"),
    ).toHaveText("Song metadata");
    await expect(
      navigation.locator('a[href="#admin-song-categories-section"]'),
    ).toHaveText("Song categories");
    await expect(
      navigation.locator('a[href="#admin-song-labels-section"]'),
    ).toHaveText("Song and medley labels");

    await page.getByTestId("admin-settings-toggle-metadata").click();
    await expect(metadataSubitems).toBeVisible();
    await expect(
      page.getByTestId("admin-settings-toggle-metadata"),
    ).toHaveAttribute("aria-expanded", "true");
    await expect(members).toBeVisible();
    await expect(metadata).toBeHidden();

    await navigation
      .locator('a[href="#admin-song-categories-section"]')
      .click();
    await expect(metadata).toBeVisible();
    await expect(categories).toBeVisible();
    await expect(labels).toBeVisible();
    await expect(members).toBeHidden();
    await expect(metadata.locator(":scope > section")).toHaveCount(2);
    await expect(categories).toHaveClass(/card/);
    await expect(labels).toHaveClass(/card/);
    const memberCreateBackground = await page
      .getByTestId("admin-member-create-section")
      .evaluate((element) => getComputedStyle(element).backgroundColor);
    await expect(
      page.getByTestId("admin-song-category-create-section"),
    ).toHaveCSS("background-color", memberCreateBackground);
    await expect(page.getByTestId("admin-song-label-create-section")).toHaveCSS(
      "background-color",
      memberCreateBackground,
    );
    await expect(page).toHaveURL(/#admin-song-categories-section$/);

    await navigation.locator('a[href="#admin-song-labels-section"]').click();
    await expect(page).toHaveURL(/#admin-song-labels-section$/);

    await navigation.getByTestId("admin-settings-nav-members").click();
    await expect(members).toBeVisible();
    await expect(metadata).toBeHidden();
  });

  test("settings navigation stays put while the content panel scrolls", async ({
    page,
  }) => {
    await gotoHydrated(page, "/admin");
    await page.locator("main").evaluate(async (element) => {
      await Promise.all(
        element.getAnimations().map((animation) => animation.finished),
      );
    });
    const navigation = page.getByTestId("admin-settings-navigation");
    const content = page.locator(".admin-settings-content");
    const navigationTop = (await navigation.boundingBox())!.y;

    await expect
      .poll(() =>
        content.evaluate(
          (element) => element.scrollHeight > element.clientHeight,
        ),
      )
      .toBe(true);
    await content.evaluate((element) => {
      element.scrollTop = element.scrollHeight;
    });

    await expect
      .poll(() => content.evaluate((element) => element.scrollTop))
      .toBeGreaterThan(0);
    expect((await navigation.boundingBox())!.y).toBeCloseTo(navigationTop, 0);
  });
});

test.describe("Admin user logged in", { lock: "admin-members" }, () => {
  let nameInput: Locator;
  let roleSelect: Locator;
  let createButton: Locator;
  let cleanupTestLabelsAfterTest = false;

  async function createMember(
    page: Page,
    prefix: string | undefined = undefined,
  ): Promise<[locator: Locator, memberName: string]> {
    const memberName = prefix ? `${prefix} ${randomUUID()}` : randomUUID();
    await nameInput.fill(memberName);
    await createButton.click();

    return [await getMemberRow(page, memberName), memberName];
  }

  async function getMemberRow(
    page: Page,
    memberName: string,
  ): Promise<Locator> {
    return page.locator(
      `[data-member-id="${await page.locator(`[data-member-name="${memberName}"]`).getAttribute("data-member-id")}"]`,
    );
  }

  test.use({ storageState: ADMIN_FILE });
  test.beforeAll(async ({ browser }) => {
    const adminContext = await browser.newContext({
      baseURL: BASE_URL,
      storageState: ADMIN_FILE,
    });
    try {
      await deleteAdminTestLabels(adminContext.request);
      await cleanupTestMembers(adminContext.request, isAdminTestMemberName);
    } finally {
      await adminContext.close();
    }
  });

  test.afterEach(async ({ page }) => {
    if (cleanupTestLabelsAfterTest) {
      await deleteAdminTestLabels(page.context().request);
      cleanupTestLabelsAfterTest = false;
    }
  });

  test.afterAll(async ({ browser }) => {
    const adminContext = await browser.newContext({
      baseURL: BASE_URL,
      storageState: ADMIN_FILE,
    });
    try {
      const leftovers = (await getSongLabels(adminContext.request))
        .filter(({ name }) => ADMIN_TEST_LABEL_PATTERN.test(name))
        .map(({ name }) => name);
      if (leftovers.length > 0) {
        throw new Error(
          `Admin test labels were not removed: ${leftovers.join(", ")}`,
        );
      }
      await cleanupTestMembers(adminContext.request, isAdminTestMemberName);
      const leftoverMembers = (
        (await (
          await adminContext.request.post("/api/admin_list_members")
        ).json()) as { name: string }[]
      )
        .filter(({ name }) => isAdminTestMemberName(name))
        .map(({ name }) => name);
      if (leftoverMembers.length > 0) {
        throw new Error(
          `Admin test members were not removed: ${leftoverMembers.join(", ")}`,
        );
      }
    } finally {
      await adminContext.close();
    }
  });

  test.beforeEach(async ({ page }) => {
    cleanupTestLabelsAfterTest = false;
    await gotoHydrated(page, "/admin");

    nameInput = page.getByTestId(ADD_MEMBER_NAME_INPUT);
    roleSelect = page.getByTestId(ADD_MEMBER_ROLE_SELECT);
    createButton = page.getByTestId(ADD_MEMBER_CREATE_BUTTON);
  });

  test("Add member is well formatted", async ({ page }) => {
    await expect(nameInput).toBeVisible();
    await expect(roleSelect).toBeVisible();
    await expect(createButton).toBeVisible();

    const createNameInputHeight = (await nameInput.boundingBox())!.height;
    expect((await roleSelect.boundingBox())?.height).toBeCloseTo(
      createNameInputHeight,
      0,
    );
    expect((await createButton.boundingBox())?.height).toBeCloseTo(
      createNameInputHeight,
      0,
    );

    await expect(nameInput).toHaveAttribute("required", "");
    expect(
      await nameInput.evaluate((input) =>
        (input as HTMLInputElement).checkValidity(),
      ),
    ).toBe(false);
    await createButton.click();
    await expect(page.getByTestId(ADD_MEMBER_ERROR)).toHaveCount(0);
  });

  test("Members list is well formatted", async ({ page }) => {
    const adminRow = await getMemberRow(page, "Admin");

    const input = adminRow.getByTestId(MEMBER_ROW_NAME_INPUT);
    const select = adminRow.getByTestId(MEMBER_ROW_ROLE_SELECT);
    const status = adminRow.getByTestId(MEMBER_ROW_STATUS);
    const saveButton = adminRow.getByTestId(MEMBER_ROW_SAVE_BUTTON);
    const resetButton = adminRow.getByTestId(MEMBER_ROW_RESET_BUTTON);

    await expect(adminRow).toBeVisible();
    await expect(input).toBeVisible();
    await expect(select).toBeVisible();
    await expect(status).toBeVisible();
    await expect(saveButton).toBeVisible();
    await expect(resetButton).toBeVisible();

    const inputHeight = (await input.boundingBox())!.height;
    expect((await select.boundingBox())?.height).toBeCloseTo(inputHeight, 0);
    expect((await saveButton.boundingBox())?.height).toBeCloseTo(
      inputHeight,
      0,
    );
    expect((await resetButton.boundingBox())?.height).toBeCloseTo(
      inputHeight,
      0,
    );

    await expect(saveButton).toHaveClass("btn btn-ghost btn-sm");
    await expect(resetButton).toHaveClass("btn btn-ghost btn-sm");
  });

  test("reject case-insensitive duplicates", async ({ page }) => {
    await nameInput.fill("admin");
    await roleSelect.selectOption("member");
    await createButton.click();

    await expect(page.getByTestId("admin-create-error")).toContainText(
      "A member with this name already exists",
    );
    await expect(page.locator('[data-member-name="Admin"]')).toHaveCount(1);
  });

  test("admin can not delete themselves", async ({ page }) => {
    const adminRow = page.locator('[data-member-name="Admin"]');
    await expect(adminRow.getByTestId(MEMBER_ROW_DELETE_BUTTON)).toHaveCount(0);
  });

  test("Save and reset disabled state updates when name is changed", async ({
    page,
  }) => {
    const adminRow = await getMemberRow(page, "Admin");
    const saveButton = adminRow.getByTestId(MEMBER_ROW_SAVE_BUTTON);
    const resetButton = adminRow.getByTestId(MEMBER_ROW_RESET_BUTTON);
    const nameInput = adminRow.getByTestId(MEMBER_ROW_NAME_INPUT);

    await expect(saveButton).toBeDisabled();
    await expect(resetButton).toBeDisabled();
    await expect(nameInput).toHaveValue("Admin");

    await nameInput.fill("");
    await expect(saveButton).toBeEnabled();
    await expect(resetButton).toBeEnabled();

    await nameInput.fill("Admin");
    await expect(saveButton).toBeDisabled();
    await expect(resetButton).toBeDisabled();

    await expect(adminRow).toBeVisible();
  });

  test("Save and reset disabled state updates when status is changed", async ({
    page,
  }) => {
    const adminRow = await getMemberRow(page, "Admin");
    const saveButton = adminRow.getByTestId(MEMBER_ROW_SAVE_BUTTON);
    const resetButton = adminRow.getByTestId(MEMBER_ROW_RESET_BUTTON);
    const status = adminRow.getByTestId(MEMBER_ROW_STATUS);

    await expect(saveButton).toBeDisabled();
    await expect(resetButton).toBeDisabled();

    await status.click();
    await expect(saveButton).toBeEnabled();
    await expect(resetButton).toBeEnabled();

    await status.click();
    await expect(saveButton).toBeDisabled();
    await expect(resetButton).toBeDisabled();

    await expect(adminRow).toBeVisible();
  });

  test("Save and reset disabled state updates when role is changed", async ({
    page,
  }) => {
    const adminRow = await getMemberRow(page, "Admin");
    const saveButton = adminRow.getByTestId(MEMBER_ROW_SAVE_BUTTON);
    const resetButton = adminRow.getByTestId(MEMBER_ROW_RESET_BUTTON);
    const role = adminRow.getByTestId(MEMBER_ROW_ROLE_SELECT);

    await expect(saveButton).toBeDisabled();
    await expect(resetButton).toBeDisabled();

    await role.selectOption("member");
    await expect(saveButton).toBeEnabled();
    await expect(resetButton).toBeEnabled();

    await role.selectOption("admin");
    await expect(saveButton).toBeDisabled();
    await expect(resetButton).toBeDisabled();

    await expect(adminRow).toBeVisible();
  });

  test("create member adds a member to the list", async ({ page }) => {
    const [createdMember, _] = await createMember(page);
    await expect(createdMember).toBeVisible();

    const saveButton = createdMember.getByTestId(MEMBER_ROW_SAVE_BUTTON);
    const resetButton = createdMember.getByTestId(MEMBER_ROW_RESET_BUTTON);
    const deleteButton = createdMember.getByTestId(MEMBER_ROW_DELETE_BUTTON);
    const saveButtonHeight = (await saveButton.boundingBox())!.height;
    expect((await deleteButton.boundingBox())?.height).toBeCloseTo(
      saveButtonHeight,
      0,
    );

    await expect(saveButton).toBeVisible();
    await expect(resetButton).toBeVisible();
    await expect(deleteButton).toBeVisible();
    await expect(saveButton).toBeDisabled();
    await expect(resetButton).toBeDisabled();
    await expect(deleteButton).toBeEnabled();

    await deleteButton.click();
    await createdMember.getByTestId(DELETE_POPUP_CONFIRM_DELETE_BUTTON).click();
    await expect(createdMember).not.toBeVisible();
  });

  test("renaming fails when renaming to an existing name", async ({ page }) => {
    const [createdMember, createdMemberName] = await createMember(page);
    const [createdMember2] = await createMember(page);

    const saveButton = createdMember2.getByTestId(MEMBER_ROW_SAVE_BUTTON);

    await expect(createdMember).toBeVisible();
    await expect(createdMember2).toBeVisible();

    await createdMember2
      .getByTestId(MEMBER_ROW_NAME_INPUT)
      .fill(createdMemberName);
    await saveButton.isEnabled();
    await saveButton.click();
    await expect(createdMember2.getByTestId(MEMBER_ROW_ERROR)).toContainText(
      "A member with this name already exists",
    );

    await createdMember.getByTestId(MEMBER_ROW_DELETE_BUTTON).click();
    await createdMember.getByTestId(DELETE_POPUP_CONFIRM_DELETE_BUTTON).click();
    await createdMember2.getByTestId(MEMBER_ROW_DELETE_BUTTON).click();
    await createdMember2
      .getByTestId(DELETE_POPUP_CONFIRM_DELETE_BUTTON)
      .click();
  });

  test("resets member uses previously saved values", async ({ page }) => {
    const [createdMember, memberName] = await createMember(page);
    const memberInput = createdMember.getByTestId(MEMBER_ROW_NAME_INPUT);
    const memberSelect = createdMember.getByTestId(MEMBER_ROW_ROLE_SELECT);
    const memberStatus = createdMember.getByTestId(MEMBER_ROW_STATUS);
    const saveButton = createdMember.getByTestId(MEMBER_ROW_SAVE_BUTTON);
    const resetButton = createdMember.getByTestId(MEMBER_ROW_RESET_BUTTON);

    await expect(memberInput).toHaveValue(memberName);
    await expect(memberSelect).toHaveValue("member");
    await expect(memberStatus).toHaveText("Active");
    await expect(saveButton).toBeDisabled();
    await expect(resetButton).toBeDisabled();

    await memberInput.fill(`${memberName} Edited`);
    await expect(saveButton).toBeEnabled();
    await expect(resetButton).toBeEnabled();

    await memberInput.fill(memberName);
    await expect(saveButton).toBeDisabled();
    await expect(resetButton).toBeDisabled();

    await memberInput.fill(`${memberName} Edited`);
    await memberSelect.selectOption("admin");
    await memberStatus.click();

    await expect(memberStatus).toHaveText("Inactive");
    await expect(saveButton).toBeEnabled();
    await expect(resetButton).toBeEnabled();

    await resetButton.click();

    await expect(memberInput).toHaveValue(memberName);
    await expect(memberSelect).toHaveValue("member");
    await expect(memberStatus).toHaveText("Active");
    await expect(saveButton).toBeDisabled();
    await expect(resetButton).toBeDisabled();

    await createdMember.getByTestId(MEMBER_ROW_DELETE_BUTTON).click();
    await createdMember.getByTestId(DELETE_POPUP_CONFIRM_DELETE_BUTTON).click();
  });

  test("save member uses saves values", async ({ page }) => {
    const [createdMember, memberName] = await createMember(page);
    const memberInput = createdMember.getByTestId(MEMBER_ROW_NAME_INPUT);
    const memberSelect = createdMember.getByTestId(MEMBER_ROW_ROLE_SELECT);
    const memberStatus = createdMember.getByTestId(MEMBER_ROW_STATUS);
    const saveButton = createdMember.getByTestId(MEMBER_ROW_SAVE_BUTTON);

    await expect(memberInput).toHaveValue(memberName);
    await expect(memberSelect).toHaveValue("member");
    await expect(memberStatus).toHaveText("Active");

    await memberInput.fill(`${memberName} Edited`);
    await memberSelect.selectOption("admin");
    await memberStatus.click();
    await expect(memberStatus).toHaveText("Inactive");
    await saveButton.click();

    // TODO: remove waitForTimeout
    await page.waitForTimeout(20);
    await reloadHydrated(page);

    await expect(createdMember).toBeVisible();
    await expect(memberInput).toHaveValue(`${memberName} Edited`);
    await expect(memberSelect).toHaveValue("admin");
    await expect(memberStatus).toHaveText("Inactive");

    await expect(saveButton).toBeDisabled();
    await createdMember.getByTestId(MEMBER_ROW_DELETE_BUTTON).click();
    await createdMember.getByTestId(DELETE_POPUP_CONFIRM_DELETE_BUTTON).click();
  });

  test("list of members is ordered after adding new member", async ({
    page,
  }) => {
    const [createdMember1] = await createMember(page, "AAA");
    const [createdMember2] = await createMember(page, "BBB");
    const [createdMember3] = await createMember(page, "CCC");

    await expect
      .poll(async () => {
        const rowNames = await page
          .getByTestId("admin-member-row")
          .evaluateAll((rows) =>
            rows.map((row) => row.getAttribute("data-member-name")!),
          );

        return isArraySorted(rowNames);
      })
      .toBe(true);

    await createdMember1.getByTestId(MEMBER_ROW_DELETE_BUTTON).click();
    await createdMember1
      .getByTestId(DELETE_POPUP_CONFIRM_DELETE_BUTTON)
      .click();
    await createdMember2.getByTestId(MEMBER_ROW_DELETE_BUTTON).click();
    await createdMember2
      .getByTestId(DELETE_POPUP_CONFIRM_DELETE_BUTTON)
      .click();
    await createdMember3.getByTestId(MEMBER_ROW_DELETE_BUTTON).click();
    await createdMember3
      .getByTestId(DELETE_POPUP_CONFIRM_DELETE_BUTTON)
      .click();
  });

  test("list of members is ordered after renaming member", async ({ page }) => {
    const [createdMember1] = await createMember(page, "AAA");
    const [createdMember2] = await createMember(page, "DDD");
    const [createdMember3] = await createMember(page, "CCC");
    const memberName2AfterRename = `BBB ${randomUUID()}`;

    await createdMember2
      .getByTestId(MEMBER_ROW_NAME_INPUT)
      .fill(memberName2AfterRename);
    await createdMember2.getByTestId(MEMBER_ROW_SAVE_BUTTON).click();

    await expect
      .poll(async () => {
        const rowNames = await page
          .getByTestId("admin-member-row")
          .evaluateAll((rows) =>
            rows.map((row) => row.getAttribute("data-member-name")!),
          );
        return isArraySorted(rowNames);
      })
      .toBe(true);

    await createdMember1.getByTestId(MEMBER_ROW_DELETE_BUTTON).click();
    await createdMember1
      .getByTestId(DELETE_POPUP_CONFIRM_DELETE_BUTTON)
      .click();
    await createdMember2.getByTestId(MEMBER_ROW_DELETE_BUTTON).click();
    await createdMember2
      .getByTestId(DELETE_POPUP_CONFIRM_DELETE_BUTTON)
      .click();
    await createdMember3.getByTestId(MEMBER_ROW_DELETE_BUTTON).click();
    await createdMember3
      .getByTestId(DELETE_POPUP_CONFIRM_DELETE_BUTTON)
      .click();
  });

  test("At least one active admin must remain", async ({ page }) => {
    const adminRow = await getMemberRow(page, "Admin");
    const errorMessage = adminRow.getByTestId(MEMBER_ROW_ERROR);

    const select = adminRow.getByTestId(MEMBER_ROW_ROLE_SELECT);
    const status = adminRow.getByTestId(MEMBER_ROW_STATUS);
    const saveButton = adminRow.getByTestId(MEMBER_ROW_SAVE_BUTTON);
    const resetButton = adminRow.getByTestId(MEMBER_ROW_RESET_BUTTON);

    await select.selectOption("member");
    await saveButton.click();
    await expect(errorMessage).toContainText(
      "At least one active admin must remain",
    );

    await resetButton.click();
    expect(errorMessage).toBeHidden();

    await status.click();
    await expect(adminRow).toContainText("Inactive");
    await saveButton.click();
    await expect(errorMessage).toContainText(
      "At least one active admin must remain",
    );

    await expect(adminRow.getByTestId(MEMBER_ROW_DELETE_BUTTON)).toBeHidden();
    await expect(
      adminRow.getByTestId(DELETE_POPUP_CONFIRM_DELETE_BUTTON),
    ).toBeHidden();
  });

  test("deleting member shows confirmation dialog", async ({ page }) => {
    const [createdMember, memberName] = await createMember(page);

    await createdMember.getByTestId(MEMBER_ROW_DELETE_BUTTON).click();
    const deleteDialog = page.getByRole("dialog", { name: "Delete member?" });
    await expect(deleteDialog).toBeVisible();
    await expect
      .poll(async () =>
        (await deleteDialog.locator("p").textContent())?.replace(
          /[\u2066-\u2069]/g,
          "",
        ),
      )
      .toBe(`Permanently delete ${memberName}?`);
    await expect(deleteDialog).toHaveCSS("text-align", "left");
    const deleteButtonBox = await deleteDialog
      .getByTestId(DELETE_POPUP_CONFIRM_DELETE_BUTTON)
      .boundingBox();
    const cancelButtonBox = await deleteDialog
      .getByTestId(DELETE_POPUP_CANCEL_DELETE_BUTTON)
      .boundingBox();
    expect(deleteButtonBox).not.toBeNull();
    expect(cancelButtonBox).not.toBeNull();
    expect(cancelButtonBox!.y).toBe(deleteButtonBox!.y);
    await createdMember.getByTestId(DELETE_POPUP_CANCEL_DELETE_BUTTON).click();
    await expect(deleteDialog).toBeHidden();
    await expect(createdMember).toBeVisible();

    await createdMember.getByTestId(MEMBER_ROW_DELETE_BUTTON).click();
    await expect(deleteDialog).toBeVisible();
    await createdMember.getByTestId(DELETE_POPUP_CONFIRM_DELETE_BUTTON).click();
    await expect(deleteDialog).toBeHidden();
    await expect(createdMember).toBeHidden();
    await expect(page.getByTestId("admin-table-feedback")).toHaveCount(0);
  });

  test("manages wishlist categories", async ({ page }) => {
    await page.getByTestId("admin-settings-nav-metadata").click();
    const categoryName = `Category ${randomUUID()}`;
    const renamedCategory = `${categoryName} updated`;
    const categoryInput = page.getByTestId("admin-song-category-name");
    await categoryInput.fill(categoryName);
    await page.getByTestId("admin-song-category-add").click();

    let categoryRow = page.locator(`[data-category-name="${categoryName}"]`);
    await expect(categoryRow).toBeVisible();
    const categoryId = await categoryRow.getAttribute("data-category-id");
    await categoryRow
      .getByTestId("admin-song-category-row-name")
      .fill(renamedCategory);
    categoryRow = page.locator(`[data-category-id="${categoryId}"]`);
    await categoryRow.getByTestId("admin-song-category-save").click();
    categoryRow = page.locator(`[data-category-id="${categoryId}"]`);
    await expect(categoryRow).toBeVisible();
    await categoryRow.getByTestId("admin-song-category-delete").click();
    const deleteDialog = categoryRow.getByTestId(
      "admin-song-category-delete-dialog",
    );
    await expect(deleteDialog).toBeVisible();
    await expect
      .poll(async () =>
        (await deleteDialog.textContent())?.replace(/[\u2066-\u2069]/g, ""),
      )
      .toContain(
        `Remove “${renamedCategory}”? Songs and medleys using this category will become uncategorized.`,
      );
    await categoryRow.getByTestId("admin-song-category-confirm-delete").click();
    await expect(deleteDialog).toBeHidden();
    await expect(categoryRow).toHaveCount(0);
  });

  test("manages wishlist labels", async ({ page }) => {
    cleanupTestLabelsAfterTest = true;
    await page.getByTestId("admin-settings-nav-metadata").click();
    const labelName = `Label ${randomUUID().slice(0, 20)}`;
    const renamedLabel = `${labelName} updated`;
    const labelInput = page.getByTestId("admin-song-label-name");
    await labelInput.fill(labelName);
    await page.getByTestId("admin-song-label-add").click();

    let labelRow = page.locator(`[data-label-name="${labelName}"]`);
    await expect(labelRow).toBeVisible();
    const labelId = await labelRow.getAttribute("data-label-id");
    const preview = labelRow.getByTestId("admin-song-label-preview");
    await expect(preview).toHaveText(labelName);
    await expect(preview).toHaveCSS("background-color", "rgb(37, 99, 235)");
    expect(
      await preview.evaluate(
        (element) => element.parentElement?.firstElementChild === element,
      ),
    ).toBe(true);
    await labelRow.getByTestId("admin-song-label-row-name").fill(renamedLabel);
    labelRow = page.locator(`[data-label-id="${labelId}"]`);
    await labelRow.locator("select").selectOption("#15803D");
    await expect(labelRow.getByTestId("admin-song-label-preview")).toHaveCSS(
      "background-color",
      "rgb(21, 128, 61)",
    );
    await labelRow.getByTestId("admin-song-label-save").click();
    labelRow = page.locator(`[data-label-id="${labelId}"]`);
    await expect(labelRow).toBeVisible();
    await labelRow.getByTestId("admin-song-label-delete").click();
    const deleteDialog = labelRow.getByTestId("admin-song-label-delete-dialog");
    await expect(deleteDialog).toBeVisible();
    await expect
      .poll(async () =>
        (await deleteDialog.textContent())?.replace(/[\u2066-\u2069]/g, ""),
      )
      .toContain(`Remove “${renamedLabel}” from all songs and medleys?`);
    await labelRow.getByTestId("admin-song-label-confirm-delete").click();
    await expect(deleteDialog).toBeHidden();
    await expect(labelRow).toHaveCount(0);
  });
});
