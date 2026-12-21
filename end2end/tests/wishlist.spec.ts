import {
  test,
  expect,
  APIRequestContext,
  Locator,
  Page,
} from "@playwright/test";
import {
  ADMIN_FILE,
  MEMBER_FILE,
  MEMBER_USERNAME,
  PARTICIPANT_FILE,
  PARTICIPANT_USERNAME,
} from "./helpers";

const WISHLIST_DUPLICATE_WARNING_ERROR = "wishlist-duplicate-warning";
const testRunId = Date.now();
const heavyCrossTitle = `Heavy Cross ${testRunId}`;
const testMedleyName = `A medley title that should wrap safely within its column ${testRunId}`;
const categoryName = `Party ${testRunId}`;
const labelNames = [`Short ${testRunId}`, `Two guitars ${testRunId}`];
const testLabelNamePattern = /^(?:Short|Two guitars) \d{13}$/;
const testSongTitlePattern =
  /^(?:Heavy Cross \d{13}|Medley Song (?:Member|Participant|Admin) \d{13}|TestSong (?:Member|Participant|Admin) \d{13}|Metadata song (?:Member|Participant|Admin) \d{13}|Column song (?:Member|Participant|Admin) \d{13}|Existing category song (?:Member|Participant|Admin) \d{13}|Editable metadata (?:Member|Participant|Admin) \d{13}|A very long formatted song title that must stay inside its card (?:Member|Participant|Admin) \d{13}|Medley source (?:Member|Participant|Admin) \d{13}|Medley addition (?:Member|Participant|Admin) \d{13}|Uncategorized group (?:Member|Participant|Admin) \d{13}|Dummy Title (?:Member|Participant|Admin) \d{13}|Detail title (?:Member|Participant|Admin) \d{13}|Detail info (?:Member|Participant|Admin) \d{13}|Detail field (?:Member|Participant|Admin) \d{13}|Detail feedback (?:Member|Participant|Admin) \d{13}|Detail delete (?:Member|Participant|Admin) \d{13}|Detail category (?:Member|Participant|Admin) \d{13}|Medley candidate (?:Member|Participant|Admin) \d+ \d{13}|Medley edit candidate (?:Member|Participant|Admin) \d{13} \d{13} \d+|Detail viewport \d{13}|Move menu \d{13}|Drag move \d{13}|Mobile drag \d{13}|Medley created song (?:Member|Participant|Admin) \d{13} \d+)$/;
const baseURL = process.env.PLAYWRIGHT_BASE_URL ?? "http://127.0.0.1:3000";
const wishlistRoles = [
  ["Member", MEMBER_FILE],
  ["Participant", PARTICIPANT_FILE],
  ["Admin", ADMIN_FILE],
] as const;
type WishlistRole = (typeof wishlistRoles)[number][0];
type CreatedSong = { id: string; title: string; role?: WishlistRole };

async function deleteLeftoverTestSongs(
  context: APIRequestContext,
): Promise<void> {
  const response = await context.post("/api/wishlist_list");
  if (!response.ok()) {
    throw new Error(
      `Could not list songs for stale test cleanup: ${await response.text()}`,
    );
  }
  const wishlist = (await response.json()) as {
    items: { id: string; title: string }[];
  };

  for (const { id, title } of wishlist.items.filter(({ title }) =>
    testSongTitlePattern.test(title),
  )) {
    const deleteResponse = await context.post("/api/wishlist_delete", {
      form: { item_id: id },
    });
    if (!deleteResponse.ok()) {
      throw new Error(
        `Could not delete leftover test song "${title}": ${await deleteResponse.text()}`,
      );
    }
  }
}

test.describe("No user logged in", () => {
  test.beforeEach(async ({ page }) => {
    await page.goto("/wishlist", { waitUntil: "networkidle" });
    await page.locator("[data-testid='topbar']").waitFor({ state: "visible" });
  });

  test("page should not be accessible", async ({ page }) => {
    await expect(
      page
        .getByRole("main")
        .getByRole("link", { name: /^(Anmelden|Log in)$/i }),
    ).toBeVisible();
  });
});

test.describe("Wishlist", () => {
  let titleInput: Locator;
  let artistInput: Locator;
  let linkInput: Locator;
  let tempoInput: Locator;
  let musicalKeyInput: Locator;
  let addSongButton: Locator;

  const createdSongs: CreatedSong[] = [];
  const createdSongResponses: Promise<{ id?: string }>[] = [];
  let categoryId: string;
  const labelIds: string[] = [];

  async function createSong(
    request: APIRequestContext,
    songInfo: {
      title: string;
      artist: string;
      link: string;
      tempo: string;
      musical_key: string;
    },
    role?: WishlistRole,
  ): Promise<CreatedSong> {
    const response = await request.post("/api/wishlist_create", {
      form: songInfo,
    });
    if (!response.ok()) {
      throw new Error(
        `Could not create song: ${JSON.stringify(songInfo)} due to ${await response.text()}`,
      );
    }

    const song = (await response.json()) as { id: string };
    const createdSong = {
      id: song.id,
      title: songInfo.title,
      ...(role && { role }),
    };
    createdSongs.push(createdSong);
    return createdSong;
  }

  function getSongRow(page: Page, songTitle: string): Locator {
    return page.locator(`[data-song-name="${songTitle}"]`).locator("xpath=..");
  }

  function feedbackMemberName(role: WishlistRole): string {
    if (role === "Admin") return "admin";
    if (role === "Member") return MEMBER_USERNAME;
    return PARTICIPANT_USERNAME;
  }

  async function chooseFeedback(page: Page, value: string): Promise<void> {
    await page.getByTestId("wishlist-feedback-select").click();
    await page.getByTestId(`wishlist-feedback-option-${value}`).click();
  }

  async function openAddSongDialog(page: Page): Promise<void> {
    await page.getByTestId("wishlist-add-song-category-uncategorized").click();
  }

  async function toggleDetailLabel(page: Page, labelId: string): Promise<void> {
    await page.getByTestId("wishlist-label-picker-open").click();
    await page.getByTestId(`wishlist-label-${labelId}`).click();
    await page.keyboard.press("Escape");
  }

  async function openSongDetails(page: Page, item: Locator): Promise<void> {
    await item.getByTestId("wishlist-open-details").click();
    await expect(page.getByTestId("wishlist-song-detail")).toBeVisible();
    await page.waitForLoadState("networkidle");
  }

  async function visibleColumnDropPoint(
    page: Page,
    column: Locator,
  ): Promise<{ x: number; y: number }> {
    const box = await column.boundingBox();
    const topbar = await page.getByTestId("topbar").boundingBox();
    const viewport = page.viewportSize();
    if (!box || !topbar || !viewport) {
      throw new Error("Could not measure a visible category drop point");
    }
    const minY = topbar.y + topbar.height + 16;
    const maxY = viewport.height - 16;
    return {
      x: box.x + box.width / 2,
      y: Math.min(
        Math.max(box.y + 48, minY),
        Math.min(box.y + box.height - 16, maxY),
      ),
    };
  }

  async function expectInCategory(
    page: Page,
    item: Locator,
    id: string,
    name: string,
  ): Promise<void> {
    const group = page
      .getByTestId("wishlist-category-group")
      .filter({ has: item });
    await expect(group).toHaveAttribute("data-category-id", id);
    await expect(
      group.getByRole("heading", { name, exact: true }),
    ).toBeVisible();
  }

  async function moveWishlistItemToCategory(
    page: Page,
    item: Locator,
    categoryId: string,
  ): Promise<void> {
    const isNarrow = await page.evaluate(() => window.innerWidth < 701);
    const isMedley = (await item.getAttribute("data-medley-name")) !== null;
    if (isNarrow) {
      if (isMedley) {
        await item.getByTestId("wishlist-open-medley-details").click();
        await expect(page).toHaveURL(/\/wishlist\/medley\//);
      } else {
        await openSongDetails(page, item);
      }
      await page.getByTestId("wishlist-detail-category").click();
      await page.getByTestId(`wishlist-move-category-${categoryId}`).click();
      await expect(page.getByTestId("wishlist-detail-category")).toHaveText(
        categoryName,
      );
      await page.getByRole("link", { name: "Back to wishlist" }).click();
      await expect(page).toHaveURL(/\/wishlist$/);
      return;
    }

    const dragSource = isMedley ? item : item.getByTestId("wishlist-item");
    await dragSource.scrollIntoViewIfNeeded();
    const box = await dragSource.boundingBox();
    if (!box) throw new Error("Could not measure wishlist item for dragging");
    await dragSource.dragTo(
      page.locator(`[data-category-id="${categoryId}"]`),
      {
        sourcePosition: isMedley ? { x: 4, y: box.height - 4 } : { x: 4, y: 4 },
      },
    );
  }

  test.beforeAll(async ({ browser, request }) => {
    const adminContext = await browser.newContext({
      baseURL,
      storageState: ADMIN_FILE,
    });
    try {
      await deleteLeftoverTestSongs(adminContext.request);
      const staleMetadataResponse =
        await adminContext.request.post("/api/wishlist_list");
      if (!staleMetadataResponse.ok()) {
        throw new Error(
          `Could not list metadata for test cleanup: ${await staleMetadataResponse.text()}`,
        );
      }
      const staleMetadata = (await staleMetadataResponse.json()) as {
        metadata: {
          categories: { id: string; name: string }[];
          labels: { id: string; name: string }[];
        };
      };
      for (const category of staleMetadata.metadata.categories.filter(
        ({ name }) => /^Party \d{13}$/.test(name),
      )) {
        const response = await adminContext.request.post(
          "/api/admin_delete_song_category",
          { form: { id: category.id } },
        );
        if (!response.ok()) {
          throw new Error(
            `Could not remove test category ${category.name}: ${await response.text()}`,
          );
        }
      }
      for (const label of staleMetadata.metadata.labels.filter(({ name }) =>
        testLabelNamePattern.test(name),
      )) {
        const response = await adminContext.request.post(
          "/api/admin_delete_song_label",
          { form: { id: label.id } },
        );
        if (!response.ok()) {
          throw new Error(
            `Could not remove test label ${label.name}: ${await response.text()}`,
          );
        }
      }

      const categoryResponse = await adminContext.request.post(
        "/api/admin_create_song_category",
        { form: { name: categoryName } },
      );
      if (!categoryResponse.ok()) {
        throw new Error(
          `Could not create category: ${await categoryResponse.text()}`,
        );
      }
      categoryId = ((await categoryResponse.json()) as { id: string }).id;

      for (const name of labelNames) {
        const labelResponse = await adminContext.request.post(
          "/api/admin_create_song_label",
          { form: { name, color: "#2563EB" } },
        );
        if (!labelResponse.ok()) {
          throw new Error(
            `Could not create label: ${await labelResponse.text()}`,
          );
        }
        labelIds.push(((await labelResponse.json()) as { id: string }).id);
      }
    } finally {
      await adminContext.close();
    }

    await createSong(request, {
      title: heavyCrossTitle,
      artist: "Gossip",
      link: "https://www.youtube.com/watch?v=tjc36rR4Mq0",
      tempo: "120",
      musical_key: "C major",
    });

    // Create a song from every role
    for (const [role, storageState] of wishlistRoles) {
      const context = await browser.newContext({ baseURL, storageState });
      try {
        await createSong(
          context.request,
          {
            title: `Medley Song ${role} ${testRunId}`,
            artist: "",
            link: "",
            tempo: "",
            musical_key: "",
          },
          role,
        );
      } finally {
        await context.close();
      }
    }
  });

  test.afterAll(async ({ browser }) => {
    const createdSongIds = new Set(createdSongs.map((song) => song.id));
    for (const song of await Promise.all(createdSongResponses)) {
      if (!song.id) {
        throw new Error("Created song response did not contain an id");
      }
      createdSongIds.add(song.id);
    }

    const adminContext = await browser.newContext({
      baseURL,
      storageState: ADMIN_FILE,
    });
    try {
      const wishlistResponse =
        await adminContext.request.post("/api/wishlist_list");
      if (!wishlistResponse.ok()) {
        throw new Error(
          `Could not list songs for cleanup: ${await wishlistResponse.text()}`,
        );
      }
      const wishlist = (await wishlistResponse.json()) as {
        items: { id: string }[];
      };
      const existingSongIds = new Set(wishlist.items.map((item) => item.id));
      for (const id of createdSongIds) {
        if (!existingSongIds.has(id)) continue;
        const response = await adminContext.request.post(
          "/api/wishlist_delete",
          { form: { item_id: id } },
        );
        if (!response.ok()) {
          throw new Error(
            `Could not delete test song ${id}: ${await response.text()}`,
          );
        }
      }

      for (const id of labelIds) {
        const response = await adminContext.request.post(
          "/api/admin_delete_song_label",
          { form: { id } },
        );
        if (!response.ok()) {
          throw new Error(
            `Could not delete test label ${id}: ${await response.text()}`,
          );
        }
      }
      if (categoryId) {
        const response = await adminContext.request.post(
          "/api/admin_delete_song_category",
          { form: { id: categoryId } },
        );
        if (!response.ok()) {
          throw new Error(
            `Could not delete test category ${categoryId}: ${await response.text()}`,
          );
        }
      }
      const remainingMetadataResponse =
        await adminContext.request.post("/api/wishlist_list");
      if (!remainingMetadataResponse.ok()) {
        throw new Error(
          `Could not verify test metadata cleanup: ${await remainingMetadataResponse.text()}`,
        );
      }
      const remainingMetadata = (await remainingMetadataResponse.json()) as {
        metadata: {
          categories: { name: string }[];
          labels: { name: string }[];
        };
      };
      const leftoverTestCategories =
        remainingMetadata.metadata.categories.filter(({ name }) =>
          /^Party \d{13}$/.test(name),
        );
      if (leftoverTestCategories.length > 0) {
        throw new Error(
          `Test categories were not removed: ${leftoverTestCategories.map(({ name }) => name).join(", ")}`,
        );
      }
      const leftoverTestLabels = remainingMetadata.metadata.labels.filter(
        ({ name }) => testLabelNamePattern.test(name),
      );
      if (leftoverTestLabels.length > 0) {
        throw new Error(
          `Test labels were not removed: ${leftoverTestLabels.map(({ name }) => name).join(", ")}`,
        );
      }
    } finally {
      await adminContext.close();
    }
  });

  for (const [role, storageState] of wishlistRoles) {
    const roleMedleyName = `${testMedleyName} ${role}`;

    test.describe(`${role} user logged in`, () => {
      test.use({ storageState });
      test.beforeEach(async ({ page }) => {
        page.on("response", (response) => {
          const path = new URL(response.url()).pathname;
          if (
            path === "/api/wishlist_create" ||
            path === "/api/wishlist_create_with_metadata"
          ) {
            if (response.ok()) {
              createdSongResponses.push(
                response.json() as Promise<{ id?: string }>,
              );
            }
          }
        });
        await page.goto("/wishlist", { waitUntil: "networkidle" });
        await page
          .locator("[data-testid='topbar']")
          .waitFor({ state: "visible" });

        titleInput = page.getByTestId("add-song-name");
        artistInput = page.getByTestId("wishlist-artist");
        linkInput = page.getByTestId("wishlist-link");
        tempoInput = page.getByTestId("wishlist-tempo");
        musicalKeyInput = page.getByTestId("wishlist-key");
        addSongButton = page.getByTestId("create-song");
      });

      test("Add song is well formatted", async ({ page }) => {
        await openAddSongDialog(page);
        await expect(
          page.getByTestId("wishlist-add-song-dialog-panel"),
        ).toBeVisible();
        await expect(titleInput).toBeVisible();
        await expect(titleInput).toHaveAttribute("required");
        await expect(artistInput).toBeVisible();
        // await expect(artistInput).toHaveAttribute("required");
        await expect(linkInput).toBeVisible();
        await expect(tempoInput).toBeVisible();
        await expect(musicalKeyInput).toBeVisible();
        await expect(addSongButton).toBeVisible();
        await expect(addSongButton).toBeEnabled();

        await expect(
          page.getByTestId(WISHLIST_DUPLICATE_WARNING_ERROR),
        ).toBeHidden();
      });

      test("Add song shows warning for same title", async ({ page }) => {
        await openAddSongDialog(page);
        await titleInput.fill(heavyCrossTitle);
        await expect(
          page.getByTestId(WISHLIST_DUPLICATE_WARNING_ERROR),
        ).toBeVisible();
        await expect(addSongButton).toBeEnabled();
      });

      test("Add song disabeled when song already in wishlist", async ({
        page,
      }) => {
        await openAddSongDialog(page);
        await titleInput.fill(heavyCrossTitle);
        await artistInput.fill("Gossip");
        await expect(
          page.getByTestId(WISHLIST_DUPLICATE_WARNING_ERROR),
        ).toBeVisible();
        await expect(addSongButton).toBeDisabled();
      });

      test("New songs start uncategorized", async ({ page }) => {
        const title = `TestSong ${role} ${testRunId}`;
        await openAddSongDialog(page);
        await titleInput.fill(title);
        await artistInput.fill("TestInterpret");
        await addSongButton.click();

        const songline = getSongRow(page, title);
        await expect(songline).toBeVisible();
        await expectInCategory(page, songline, "", "Uncategorized");
        await expect(songline.locator(".wishlist-category-badge")).toHaveCount(
          0,
        );
        await expect(songline.locator(".wishlist-label-badge")).toHaveCount(0);

        await songline.getByTestId("wishlist-open-details").click();
        await page.getByTestId("wishlist-delete").click();
        await page.getByTestId("wishlist-confirm-delete").click();
      });

      test("Song suggestion saves its category and labels", async ({
        page,
      }) => {
        const title = `Metadata song ${role} ${testRunId}`;
        await openAddSongDialog(page);
        await titleInput.fill(title);
        await page.getByTestId("wishlist-create-metadata-open").click();
        const popup = page.getByTestId("wishlist-create-metadata-popup");
        await popup.getByTestId("wishlist-label-picker-open").click();
        const labelSearch = popup.getByTestId("wishlist-label-search");
        await labelSearch.fill(`Short ${testRunId}`);
        await expect(
          popup.getByTestId(`wishlist-label-${labelIds[0]}`),
        ).toBeVisible();
        await expect(
          popup.getByTestId(`wishlist-label-${labelIds[1]}`),
        ).toHaveCount(0);
        await popup.getByTestId(`wishlist-label-${labelIds[0]}`).check();
        await labelSearch.clear();
        await popup.getByTestId(`wishlist-label-${labelIds[1]}`).check();
        await popup.locator("h2").click();
        await expect(
          popup.getByTestId("wishlist-label-picker-panel"),
        ).toBeHidden();
        await popup.getByTestId("wishlist-create-metadata-done").click();
        await addSongButton.click();

        const songline = getSongRow(page, title);
        await expect(songline.locator(".wishlist-category-badge")).toHaveCount(
          0,
        );
        await expect(songline.locator(".wishlist-label-badge")).toHaveText(
          labelNames,
        );
        await moveWishlistItemToCategory(page, songline, categoryId);
        await expectInCategory(page, songline, categoryId, categoryName);

        const itemId = await songline
          .getByTestId("wishlist-item")
          .getAttribute("data-song-id");
        if (!itemId) throw new Error("Created song has no data-song-id");
        createdSongs.push({ id: itemId, title });

        await songline.getByTestId("wishlist-open-details").click();
        await page.getByTestId("wishlist-delete").click();
        await page.getByTestId("wishlist-confirm-delete").click();
      });

      test("creating from a category column assigns that category", async ({
        page,
      }) => {
        const title = `Column song ${role} ${testRunId}`;
        await page
          .getByTestId(`wishlist-add-song-category-${categoryId}`)
          .click();
        const createForm = page.getByTestId("wishlist-add-song-dialog-panel");
        await createForm.getByTestId("add-song-name").fill(title);
        await createForm.getByTestId("create-song").click();

        const songline = getSongRow(page, title);
        await expectInCategory(page, songline, categoryId, categoryName);
      });

      test("searching existing songs moves them into the selected category", async ({
        page,
      }) => {
        const title = `Existing category song ${role} ${testRunId}`;
        const song = await createSong(
          page.request,
          {
            title,
            artist: "Test artist",
            link: "",
            tempo: "",
            musical_key: "",
          },
          role,
        );
        await page.goto("/wishlist", { waitUntil: "networkidle" });
        await page
          .getByTestId(`wishlist-add-song-category-${categoryId}`)
          .click();

        const dialog = page.getByTestId("wishlist-add-song-dialog-panel");
        const search = dialog.getByTestId("wishlist-add-existing-song-search");
        await search.fill(title);
        const moveButton = dialog.getByTestId(
          `wishlist-add-existing-song-${song.id}`,
        );
        await expect(moveButton).toBeVisible();
        await moveButton.click();
        await expect(dialog).toBeHidden();

        await expectInCategory(
          page,
          page.locator(`[data-song-id="${song.id}"]`),
          categoryId,
          categoryName,
        );
        await expect(page.locator(`[data-song-id="${song.id}"]`)).toHaveCount(
          1,
        );
        await page
          .getByTestId(`wishlist-add-song-category-${categoryId}`)
          .click();
        await page
          .getByTestId("wishlist-add-song-dialog-panel")
          .getByTestId("wishlist-add-existing-song-search")
          .fill(title);
        await expect(
          page.getByTestId(`wishlist-add-existing-song-${song.id}`),
        ).toHaveCount(0);
      });

      test("Song metadata can be changed and cleared", async ({ page }) => {
        const title = `Editable metadata ${role} ${testRunId}`;
        await openAddSongDialog(page);
        await titleInput.fill(title);
        await addSongButton.click();
        const songline = getSongRow(page, title);
        const itemRow = songline.getByTestId("wishlist-item");
        const itemId = await itemRow.getAttribute("data-song-id");
        if (!itemId) throw new Error("Created song has no data-song-id");
        createdSongs.push({ id: itemId, title });

        await moveWishlistItemToCategory(page, songline, categoryId);
        await openSongDetails(page, songline);
        const labelsPanel = page.getByTestId("wishlist-song-labels-panel");
        await expect(labelsPanel).toBeVisible();
        await toggleDetailLabel(page, labelIds[0]);
        await expect(labelsPanel).toHaveAttribute("aria-busy", "false");
        await expect(labelsPanel.getByRole("alert")).toBeHidden();
        const badges = labelsPanel;
        await expect(badges.locator(".wishlist-category-badge")).toHaveCount(0);
        await expect(badges.locator(".wishlist-label-badge")).toContainText(
          labelNames[0],
        );
        await expect(badges.locator(".wishlist-label-badge")).toHaveCSS(
          "background-color",
          "rgb(37, 99, 235)",
        );

        await page.reload({ waitUntil: "networkidle" });
        const persistedBadges = page
          .getByTestId("wishlist-song-labels-panel")
          .locator(".wishlist-label-badge");
        await expect(persistedBadges).toContainText(labelNames[0]);

        await toggleDetailLabel(page, labelIds[0]);
        await expect(labelsPanel).toHaveAttribute("aria-busy", "false");
        await expect(labelsPanel.getByRole("alert")).toBeHidden();
        await expect(badges.locator(".wishlist-category-badge")).toHaveCount(0);
        await expect(badges.locator(".wishlist-label-badge")).toHaveCount(0);
        await expect(
          labelsPanel.getByTestId("wishlist-labels-none"),
        ).toBeVisible();
        await page.reload({ waitUntil: "networkidle" });
        await expect(
          page
            .getByTestId("wishlist-song-labels-panel")
            .locator(".wishlist-label-badge"),
        ).toHaveCount(0);
        await expect(
          page
            .getByTestId("wishlist-song-labels-panel")
            .getByTestId("wishlist-labels-none"),
        ).toBeVisible();

        await page.getByTestId("wishlist-delete").click();
        await page.getByTestId("wishlist-confirm-delete").click();
      });

      test("wishlist shows all songs by default", async ({ page }) => {
        await page.evaluate(() => {
          for (const key of Object.keys(localStorage)) {
            if (key.startsWith("bandman-wishlist-needs-feedback-")) {
              localStorage.removeItem(key);
            }
          }
        });
        await page.reload({ waitUntil: "networkidle" });
        await expect(page.getByTestId("filter-all-songs")).toHaveAttribute(
          "aria-pressed",
          "true",
        );
        await expect(getSongRow(page, heavyCrossTitle)).toBeVisible();
        await expect(page.getByTestId("wishlist-add-song-open")).toHaveCount(0);
        await expect(
          page.locator(".wishlist-hero").getByRole("button"),
        ).toHaveCount(0);
      });

      test("Wishlist item is well formatted", async ({ page }) => {
        await page.getByTestId("filter-all-songs").click();
        const title = `A very long formatted song title that must stay inside its card ${role} ${testRunId}`;
        await openAddSongDialog(page);
        await titleInput.fill(title);
        await artistInput.fill("Gossip");
        await linkInput.fill("https://www.youtube.com/watch?v=tjc36rR4Mq0");
        await tempoInput.fill("120");
        await musicalKeyInput.selectOption({ label: "C major" });
        await addSongButton.click();
        const line = getSongRow(page, title);
        await expect(line).toBeVisible();
        const card = line.getByTestId("wishlist-item");
        await card.scrollIntoViewIfNeeded();

        await expect(card.getByRole("heading", { name: title })).toBeVisible();
        expect(
          await card.evaluate(
            (element) => element.scrollWidth <= element.clientWidth,
          ),
        ).toBe(true);
        await expect(line.getByText("Gossip")).toBeVisible();
        await expect(line.getByText("⁨120⁩ BPM")).toHaveCount(0);
        await expect(
          line.locator("span").filter({ hasText: "C major" }),
        ).toHaveCount(0);
        await expect(
          line.getByRole("link", { name: "Heavy Cross" }),
        ).toHaveCount(0);

        await expect(line.getByTestId("wishlist-open-details")).toBeVisible();
        await expect(line.getByTestId("wishlist-open-details")).toHaveAttribute(
          "href",
          /\/wishlist\/song\//,
        );
        await expect(line.getByTestId("wishliste-feedback-edit")).toHaveCount(
          0,
        );
      });

      test("song details can create a categorized medley", async ({ page }) => {
        const sourceTitle = `Medley source ${role} ${testRunId}`;
        const addedTitle = `Medley addition ${role} ${testRunId}`;
        await openAddSongDialog(page);
        await titleInput.fill(sourceTitle);
        await addSongButton.click();
        const source = getSongRow(page, sourceTitle);
        await expect(source).toBeVisible();
        await openAddSongDialog(page);
        await titleInput.fill(addedTitle);
        await addSongButton.click();
        const added = getSongRow(page, addedTitle);
        await expect(added).toBeVisible();
        const addedId = await added
          .getByTestId("wishlist-item")
          .getAttribute("data-song-id");
        if (!addedId) throw new Error("Created song has no data-song-id");

        await moveWishlistItemToCategory(page, source, categoryId);
        await openSongDetails(page, source);
        await page.getByTestId("wishlist-create-medley-from-song").click();
        const medleyName = `Details medley ${role} ${testRunId}`;
        await page.getByTestId("medley-name-input").fill(medleyName);
        await page.getByTestId(`wishlist-song-picker-${addedId}`).check();
        await page.getByTestId("save-medley").click();

        const medley = page.getByTestId("wishlist-medley-detail");
        await expect(medley).toBeVisible();
        await expect(
          medley.locator(".wishlist-medley-songs [data-song-name]"),
        ).toHaveCount(2);
        await expect(medley.locator('a[href^="/wishlist/song/"]')).toHaveCount(
          0,
        );
        await expect(
          page.getByTestId("wishlist-song-information-panel"),
        ).toHaveCount(0);
        await expect(page.getByTestId("wishlist-medley-song-info")).toHaveCount(
          2,
        );
        await page.getByRole("link", { name: "Back to wishlist" }).click();
        const boardMedley = page.locator(`[data-medley-name="${medleyName}"]`);
        await expectInCategory(page, boardMedley, categoryId, categoryName);
        await expect(
          boardMedley.getByTestId("wishlist-drag-handle"),
        ).toHaveCount(0);
        await expect(boardMedley).toHaveCSS("user-select", "none");
        await expect(boardMedley).toHaveCSS("cursor", "pointer");
        await expect(
          boardMedley.locator(
            ".wishlist-medley-songs [data-testid='wishlist-item']",
          ),
        ).toHaveCount(0);
        await expect(
          boardMedley.locator(".wishlist-medley-songs [data-song-name]"),
        ).toHaveCount(2);
        await expect(
          boardMedley.locator(".wishlist-medley-songs a"),
        ).toHaveCount(0);
        await expect(
          boardMedley.getByTestId("wishlist-move-category"),
        ).toHaveCount(0);
        const uncategorized = page.locator('[data-category-id=""]');
        if (test.info().project.name === "mobile") {
          await boardMedley.getByTestId("wishlist-open-medley-details").click();
          await page.getByTestId("wishlist-detail-category").click();
          await page
            .getByTestId("wishlist-move-category-uncategorized")
            .click();
          await expect(page.getByTestId("wishlist-detail-category")).toHaveText(
            "Uncategorized",
          );
          await page.getByRole("link", { name: "Back to wishlist" }).click();
        } else {
          await boardMedley.evaluate((element) =>
            element.scrollIntoView({ block: "center", inline: "nearest" }),
          );
          const medleyStart = await boardMedley.boundingBox();
          const medleyLinkStart = await boardMedley
            .getByTestId("wishlist-open-medley-details")
            .boundingBox();
          const firstSong = boardMedley
            .locator(".wishlist-medley-songs [data-song-name]")
            .first();
          const categoryGroups = page.locator(".wishlist-category-groups");
          const targetSongLink = uncategorized
            .getByTestId("wishlist-open-details")
            .first();
          const firstSongStart = await firstSong.boundingBox();
          const topbarBox = await page.getByTestId("topbar").boundingBox();
          if (
            !medleyStart ||
            !medleyLinkStart ||
            !firstSongStart ||
            !topbarBox
          ) {
            throw new Error("Could not measure medley drag source and target");
          }

          const startX = medleyLinkStart.x + medleyLinkStart.width / 2;
          const startY = medleyLinkStart.y + medleyLinkStart.height / 2;
          await page.mouse.move(startX, startY);
          await page.mouse.down();
          await page.mouse.move(startX + 24, startY, { steps: 2 });
          await expect(boardMedley).toHaveClass(/is-pointer-dragging/);
          await expect(categoryGroups).toHaveClass(/is-pointer-dragging/);
          await expect(categoryGroups).toHaveCSS("overflow-y", "visible");
          await expect(firstSong).not.toHaveClass(/is-pointer-dragging/);

          const medleyMoving = await boardMedley.boundingBox();
          const firstSongMoving = await firstSong.boundingBox();
          if (!medleyMoving || !firstSongMoving) {
            throw new Error("Could not measure the moving medley");
          }
          const medleyOffset = medleyMoving.x - medleyStart.x;
          const songOffset = firstSongMoving.x - firstSongStart.x;
          expect(medleyOffset).toBeGreaterThan(10);
          expect(Math.abs(songOffset - medleyOffset)).toBeLessThan(3);

          await page.mouse.move(
            topbarBox.x + topbarBox.width / 2,
            topbarBox.y + topbarBox.height / 2,
            { steps: 4 },
          );
          await expect(categoryGroups).toHaveClass(/is-pointer-dragging/);
          await expect(categoryGroups).toHaveCSS("overflow-x", "visible");
          await expect(categoryGroups).toHaveCSS("overflow-y", "visible");
          await expect(boardMedley).toHaveCSS("visibility", "visible");
          await expect(targetSongLink).toHaveCSS("pointer-events", "none");

          const dropPoint = await visibleColumnDropPoint(page, uncategorized);
          await page.mouse.move(dropPoint.x, dropPoint.y, { steps: 8 });
          await expect(uncategorized).toHaveClass(/is-pointer-drop-target/);
          await page.mouse.up();
          await expect(categoryGroups).not.toHaveClass(/is-pointer-dragging/);
          await expect(page).toHaveURL(/\/wishlist$/);
        }
        await expect(
          page
            .getByTestId("wishlist-category-group")
            .filter({ has: boardMedley }),
        ).toHaveAttribute("data-category-id", "");
        await boardMedley.getByTestId("wishlist-open-medley-details").click();
        await expect(page).toHaveURL(/\/wishlist\/medley\//);
      });

      test("wishlist is grouped by category by default", async ({ page }) => {
        await page.setViewportSize({ width: 390, height: 844 });
        await page.getByTestId("filter-all-songs").click();
        const title = `Uncategorized group ${role} ${testRunId}`;
        await openAddSongDialog(page);
        await titleInput.fill(title);
        await addSongButton.click();
        const song = getSongRow(page, title);
        await expect(song).toBeVisible();
        const categoryGroups = page.getByTestId("wishlist-category-group");
        const uncategorizedGroup = categoryGroups.filter({
          has: page.getByRole("heading", { name: "Uncategorized" }),
        });
        await uncategorizedGroup.scrollIntoViewIfNeeded();

        await expect(page.getByTestId("wishlist-view-categories")).toHaveCount(
          0,
        );
        await expect(categoryGroups.first()).toBeVisible();
        await expect(
          uncategorizedGroup.locator(`[data-song-name="${title}"]`),
        ).toBeVisible();
      });

      test("Adding feedback is possible", async ({ page }) => {
        const line = getSongRow(page, heavyCrossTitle);
        await expect(line.getByTestId("wishliste-feedback-edit")).toHaveCount(
          0,
        );
        await openSongDetails(page, line);

        const feedbackForm = page.getByTestId("wishlist-feedback-popup");
        const feedbackSelect = feedbackForm.getByTestId(
          "wishlist-feedback-select",
        );

        await expect(feedbackForm).toBeVisible();
        await expect(feedbackSelect).toBeVisible();
        await expect(
          feedbackForm.getByTestId("wishlist-feedback-save"),
        ).toHaveCount(0);

        await chooseFeedback(page, "song");
        await expect(
          page
            .getByTestId("wishlist-review-item")
            .filter({ hasText: feedbackMemberName(role) }),
        ).toContainText(/song/i);

        await page.goto("/wishlist", { waitUntil: "networkidle" });
        await expect(async () => {
          await page.getByTestId("filter-feedback-needed").click();
          await expect(getSongRow(page, heavyCrossTitle)).toBeHidden();
        }).toPass();

        await page.getByTestId("filter-all-songs").click();
        await expect(getSongRow(page, heavyCrossTitle)).toBeVisible();
        await expect(
          getSongRow(page, heavyCrossTitle).getByTestId(
            "wishlist-own-feedback",
          ),
        ).toBeVisible();
      });

      test("song detail hides empty fields and fake forms", async ({
        page,
      }) => {
        const dummyTitle = `Dummy Title ${role} ${testRunId}`;
        await openAddSongDialog(page);
        await titleInput.fill(dummyTitle);
        await addSongButton.click();

        await openSongDetails(page, getSongRow(page, dummyTitle));
        await expect(page.getByTestId("wishlist-detail-edit")).toBeVisible();
        await expect(page.getByTestId("wishlist-song-edit-form")).toHaveCount(
          0,
        );
        await expect(page.getByTestId("wishlist-song-link")).toHaveCount(0);
        await expect(page.getByTestId("wishlist-song-tempo")).toHaveCount(0);
        await expect(page.getByTestId("wishlist-song-key")).toHaveCount(0);
        await expect(
          page.getByTestId("wishlist-song-information-add"),
        ).toBeVisible();
        await expect(
          page.getByTestId("wishlist-song-labels-panel"),
        ).toBeVisible();
        await expect(page.getByTestId("wishlist-reviews-panel")).toBeVisible();
        await expect(
          page.getByTestId("wishlist-feedback-select"),
        ).toBeVisible();
        await expect(page.getByTestId("wishliste-feedback-edit")).toHaveCount(
          0,
        );
        await expect(
          page.getByTestId("wishlist-discussion-panel"),
        ).toBeVisible();
        await expect(
          page.getByTestId("wishlist-discussion-submit"),
        ).toHaveCount(0);
        await expect(page.getByTestId("wishlist-pdf-panel")).toBeVisible();
        await expect(page.getByTestId("wishlist-pdf-add")).toHaveCount(0);

        await page.getByTestId("wishlist-delete").click();
        await page.getByTestId("wishlist-confirm-delete").click();
      });

      test("title and artist can be edited inline", async ({ page }) => {
        const dummyTitle = `Detail title ${role} ${testRunId}`;
        await openAddSongDialog(page);
        await titleInput.fill(dummyTitle);
        await addSongButton.click();
        await openSongDetails(page, getSongRow(page, dummyTitle));

        await page.getByTestId("wishlist-detail-edit").click();
        const editForm = page.getByTestId("wishlist-song-edit-form");
        await expect(editForm).toBeVisible();
        await expect(editForm.getByTestId("wishlist-link")).toHaveCount(0);
        const titleInputBox = await editForm
          .getByTestId("add-song-name")
          .boundingBox();
        const artistInputBox = await editForm
          .getByTestId("wishlist-artist")
          .boundingBox();
        expect(titleInputBox).not.toBeNull();
        expect(artistInputBox).not.toBeNull();
        expect(artistInputBox!.y).toBeLessThan(
          titleInputBox!.y + titleInputBox!.height,
        );
        await editForm.getByTestId("wishlist-artist").fill("Dummy Artist");
        await editForm.getByTestId("wishlist-artist").press("Enter");

        await expect(editForm).toBeHidden();
        await expect(page.getByTestId("wishlist-detail-artist")).toHaveText(
          "Dummy Artist",
        );
        if ((page.viewportSize()?.width ?? 0) >= 700) {
          const titleBox = await page.locator("h1").boundingBox();
          const artistBox = await page
            .getByTestId("wishlist-detail-artist")
            .boundingBox();
          expect(titleBox).not.toBeNull();
          expect(artistBox).not.toBeNull();
          expect(artistBox!.y).toBeLessThan(titleBox!.y + titleBox!.height);
        }

        await page.getByTestId("wishlist-detail-edit").click();
        await editForm.getByTestId("wishlist-artist").fill("Dummy Interpret");
        await editForm.getByTestId("wishlist-artist").press("Escape");
        await expect(editForm).toBeHidden();
        await expect(page.getByTestId("wishlist-detail-artist")).toHaveText(
          "Dummy Artist",
        );

        await page.getByTestId("wishlist-detail-edit").click();
        await editForm.getByTestId("wishlist-artist").fill("Blur Artist");
        await page.getByTestId("wishlist-discussion-panel").click();
        await expect(editForm).toBeHidden();
        await expect(page.getByTestId("wishlist-detail-artist")).toHaveText(
          "Blur Artist",
        );

        await page.getByTestId("wishlist-delete").click();
        await page.getByTestId("wishlist-confirm-delete").click();
      });

      test("missing song information can be added", async ({ page }) => {
        const dummyTitle = `Detail info ${role} ${testRunId}`;
        await openAddSongDialog(page);
        await titleInput.fill(dummyTitle);
        await addSongButton.click();
        await openSongDetails(page, getSongRow(page, dummyTitle));

        const songInformation = page.getByTestId(
          "wishlist-song-information-panel",
        );
        await songInformation
          .getByTestId("wishlist-song-information-add")
          .click();
        await songInformation
          .getByTestId("wishlist-link")
          .fill("https://example.com/song");
        await songInformation.getByTestId("wishlist-tempo").fill("128");
        await songInformation
          .getByTestId("wishlist-key")
          .selectOption("C major");
        await songInformation.getByTestId("wishlist-tempo").press("Enter");

        await expect(
          songInformation.getByTestId("wishlist-song-link"),
        ).toHaveAttribute("href", "https://example.com/song");
        await expect(
          songInformation.getByTestId("wishlist-song-tempo"),
        ).toHaveText(/128.*BPM/);
        await expect(
          songInformation.getByTestId("wishlist-song-key"),
        ).toHaveText("C major");
        const tempoBox = await songInformation
          .getByTestId("wishlist-song-tempo")
          .boundingBox();
        const keyBox = await songInformation
          .getByTestId("wishlist-song-key")
          .boundingBox();
        expect(tempoBox).not.toBeNull();
        expect(keyBox).not.toBeNull();
        expect(keyBox!.y).toBeLessThan(tempoBox!.y + tempoBox!.height);
        await expect(
          songInformation.getByTestId("wishlist-song-information-add"),
        ).toHaveCount(0);

        await page.getByTestId("wishlist-delete").click();
        await page.getByTestId("wishlist-confirm-delete").click();
      });

      test("song information fields can be edited one at a time", async ({
        page,
      }) => {
        const dummyTitle = `Detail field ${role} ${testRunId}`;
        await openAddSongDialog(page);
        await titleInput.fill(dummyTitle);
        await addSongButton.click();
        await openSongDetails(page, getSongRow(page, dummyTitle));

        const songInformation = page.getByTestId(
          "wishlist-song-information-panel",
        );
        await songInformation
          .getByTestId("wishlist-song-information-add")
          .click();
        await expect(
          page.getByTestId("wishlist-song-information-editor"),
        ).toBeVisible();
        await page.keyboard.press("Escape");
        await expect(
          page.getByTestId("wishlist-song-information-editor"),
        ).toHaveCount(0);
        await songInformation
          .getByTestId("wishlist-song-information-add")
          .click();
        await songInformation.getByTestId("wishlist-tempo").fill("120");
        await songInformation.getByTestId("wishlist-tempo").press("Enter");
        await expect(
          songInformation.getByTestId("wishlist-song-tempo"),
        ).toHaveText(/120.*BPM/);

        await songInformation
          .getByTestId("wishlist-song-tempo")
          .locator("xpath=ancestor::*[contains(@class,'editable-field-view')]")
          .click();
        await page.keyboard.press("Escape");
        await expect(songInformation.getByTestId("wishlist-tempo")).toHaveCount(
          0,
        );
        await songInformation
          .getByTestId("wishlist-song-tempo")
          .locator("xpath=ancestor::*[contains(@class,'editable-field-view')]")
          .click();
        await songInformation.getByTestId("wishlist-tempo").fill("132");
        await songInformation.getByTestId("wishlist-tempo").press("Enter");
        await expect(
          songInformation.getByTestId("wishlist-song-tempo"),
        ).toHaveText(/132.*BPM/);

        await page.getByTestId("wishlist-delete").click();
        await page.getByTestId("wishlist-confirm-delete").click();
      });

      test("feedback can be saved on the detail page", async ({ page }) => {
        const dummyTitle = `Detail feedback ${role} ${testRunId}`;
        await openAddSongDialog(page);
        await titleInput.fill(dummyTitle);
        await addSongButton.click();
        await openSongDetails(page, getSongRow(page, dummyTitle));

        await chooseFeedback(page, "try");
        await expect(
          page
            .getByTestId("wishlist-review-item")
            .filter({ hasText: feedbackMemberName(role) }),
        ).toContainText(/try/i);

        await page.getByTestId("wishlist-delete").click();
        await page.getByTestId("wishlist-confirm-delete").click();
      });

      test("delete stays at the bottom and asks for confirmation", async ({
        page,
      }) => {
        const dummyTitle = `Detail delete ${role} ${testRunId}`;
        await openAddSongDialog(page);
        await titleInput.fill(dummyTitle);
        await addSongButton.click();
        const songLine = getSongRow(page, dummyTitle);
        await openSongDetails(page, songLine);

        const deleteButton = page.getByTestId("wishlist-delete");
        const pdfPanel = page.getByTestId("wishlist-pdf-panel");
        const deleteBox = await deleteButton.boundingBox();
        const pdfBox = await pdfPanel.boundingBox();
        expect(deleteBox).not.toBeNull();
        expect(pdfBox).not.toBeNull();
        expect(deleteBox!.y).toBeGreaterThan(pdfBox!.y);

        await deleteButton.click();
        const deletePopup = page.getByTestId("delete-confirmation-popup");
        await expect(deletePopup).toBeVisible();
        await expect(deletePopup).toContainText(dummyTitle);
        await deletePopup.getByTestId("wishlist-cancel-delete").click();
        await expect(deletePopup).toBeHidden();

        await deleteButton.click();
        await page.getByTestId("wishlist-confirm-delete").click();
        await page.waitForURL("**/wishlist");
        await expect(songLine).toBeHidden();
      });

      test("category can be changed on the song detail page", async ({
        page,
      }) => {
        const dummyTitle = `Detail category ${role} ${testRunId}`;
        await openAddSongDialog(page);
        await titleInput.fill(dummyTitle);
        await addSongButton.click();
        await openSongDetails(page, getSongRow(page, dummyTitle));

        await page.getByTestId("wishlist-detail-category").click();
        await expect(
          page.getByTestId("wishlist-move-category-popup"),
        ).toBeVisible();
        await page.mouse.click(24, 240);
        await expect(
          page.getByTestId("wishlist-move-category-popup"),
        ).toBeHidden();

        await page.getByTestId("wishlist-detail-category").click();
        await page.getByTestId(`wishlist-move-category-${categoryId}`).click();
        await expect(page.getByTestId("wishlist-detail-category")).toHaveText(
          categoryName,
        );

        await page.getByTestId("wishlist-delete").click();
        await page.getByTestId("wishlist-confirm-delete").click();
      });

      test("only creators and admins can delete songs", async ({ page }) => {
        for (const song of createdSongs) {
          if (!song.role) continue;

          const songRow = getSongRow(page, song.title);
          await expect(songRow).toBeVisible();
          await openSongDetails(page, songRow);
          const editForm = page.getByTestId("wishlist-song-edit-form");
          const editButton = page.getByTestId("wishlist-detail-edit");
          const deleteButton = page.getByTestId("wishlist-delete");
          if (role === "Admin" || role === song.role) {
            await expect(editForm).toHaveCount(0);
            await expect(editButton).toBeVisible();
            await expect(deleteButton).toBeVisible();
          } else {
            await expect(editForm).toHaveCount(0);
            await expect(editButton).toHaveCount(0);
            await expect(deleteButton).toHaveCount(0);
            const deniedDelete = await page
              .context()
              .request.post("/api/wishlist_delete", {
                form: { item_id: song.id },
              });
            expect(deniedDelete.ok()).toBe(false);
          }
          await page.goto("/wishlist");
        }
      });

      test("adding songs to medley is possible", async ({ page }) => {
        const medleySongs: CreatedSong[] = [];
        for (const index of [1, 2, 3]) {
          const title = `Medley candidate ${role} ${index} ${testRunId}`;
          await openAddSongDialog(page);
          await titleInput.fill(title);
          await addSongButton.click();
          const row = getSongRow(page, title);
          await expect(row).toBeVisible();
          const id = await row
            .getByTestId("wishlist-item")
            .getAttribute("data-song-id");
          if (!id) throw new Error("Created song has no data-song-id");
          medleySongs.push({ id, title, role });
        }
        const createMedleyButton = page.getByTestId("wishlist-create-medley");

        await expect(createMedleyButton).toBeVisible();
        await createMedleyButton.click();

        const createMedleyForm = page.getByTestId(
          "wishlist-medley-create-form",
        );
        await expect(createMedleyForm).toBeVisible();
        const medleyNameInput =
          createMedleyForm.getByTestId("medley-name-input");
        const searchSongs = createMedleyForm.getByTestId(
          "wishlist-song-search",
        );
        const saveMedleyButton = createMedleyForm.getByTestId("save-medley");
        const cancelMedleyButton =
          createMedleyForm.getByTestId("cancel-medley");
        await expect(medleyNameInput).toBeVisible();
        await expect(saveMedleyButton).toBeDisabled();
        await expect(cancelMedleyButton).toBeEnabled();

        const [first, second, third] = medleySongs;
        const firstSongId = first.id;
        const secondSongId = second.id;
        const thirdSongId = third.id;
        await searchSongs.fill(medleySongs[0].title);
        await createMedleyForm
          .getByTestId(`wishlist-song-picker-${firstSongId}`)
          .check();
        await expect(
          createMedleyForm.getByTestId(`wishlist-song-picker-${secondSongId}`),
        ).toHaveCount(0);
        await searchSongs.clear();
        await createMedleyForm
          .getByTestId(`wishlist-song-picker-${secondSongId}`)
          .check();
        await expect(saveMedleyButton).toBeDisabled();
        await medleyNameInput.fill(roleMedleyName);
        await expect(saveMedleyButton).toBeEnabled();
        await createMedleyForm
          .getByTestId(`wishlist-song-picker-${thirdSongId}`)
          .check();

        await saveMedleyButton.click();
        const medleyLine = page.locator(
          `[data-medley-name="${roleMedleyName}"]`,
        );
        await expect(medleyLine).toBeVisible();
      });

      test("medley labels can be changed on the detail page", async ({
        page,
      }) => {
        await page.getByTestId("filter-all-songs").click();
        const medleyLine = page.locator(
          `[data-medley-name="${roleMedleyName}"]`,
        );
        await expect(medleyLine).toBeVisible();
        await moveWishlistItemToCategory(page, medleyLine, categoryId);
        await expectInCategory(page, medleyLine, categoryId, categoryName);
        await medleyLine.getByTestId("wishlist-open-medley-details").click();
        await expect(page.getByTestId("wishlist-medley-detail")).toBeVisible();
        await page.getByTestId("wishlist-detail-category").click();
        await expect(
          page.getByTestId("wishlist-move-category-popup"),
        ).toBeVisible();
        await page.mouse.click(24, 240);
        await expect(
          page.getByTestId("wishlist-move-category-popup"),
        ).toBeHidden();
        await expect(page.getByTestId("wishlist-labels-none")).toBeVisible();
        await page.getByTestId("wishlist-labels-none").click();
        await expect(
          page.getByTestId("wishlist-label-picker-panel"),
        ).toBeVisible();
        await page.mouse.click(24, 240);
        await expect(
          page.getByTestId("wishlist-label-picker-panel"),
        ).toBeHidden();
        await page.getByTestId("wishlist-labels-none").click();
        await expect(
          page.getByTestId("wishlist-label-picker-panel"),
        ).toBeVisible();
        await page.keyboard.press("Escape");
        await toggleDetailLabel(page, labelIds[1]);
        await expect(
          page.getByTestId("wishlist-song-labels-panel"),
        ).toHaveAttribute("aria-busy", "false");
        await expect(
          page
            .getByTestId("wishlist-song-labels-panel")
            .locator(".wishlist-label-badge"),
        ).toHaveText(labelNames[1]);
        await page.reload({ waitUntil: "networkidle" });
        await expect(
          page
            .getByTestId("wishlist-song-labels-panel")
            .locator(".wishlist-label-badge"),
        ).toHaveText(labelNames[1]);
      });

      test("modifying medley is possible", async ({ page }) => {
        const editMedleyName = `${roleMedleyName} edit`;
        const medleySongs: CreatedSong[] = [];
        for (const index of [1, 2, 3]) {
          medleySongs.push(
            await createSong(
              page.request,
              {
                title: `Medley edit candidate ${role} ${testRunId} ${Date.now()} ${index}`,
                artist: "",
                link: "",
                tempo: "",
                musical_key: "",
              },
              role,
            ),
          );
        }
        await page.goto("/wishlist", { waitUntil: "networkidle" });
        await page.getByTestId("filter-all-songs").click();
        await page.getByTestId("wishlist-create-medley").click();
        const createMedleyForm = page.getByTestId(
          "wishlist-medley-create-form",
        );
        await createMedleyForm
          .getByTestId("medley-name-input")
          .fill(editMedleyName);
        for (const song of medleySongs) {
          await createMedleyForm
            .getByTestId(`wishlist-song-picker-${song.id}`)
            .check();
        }
        await createMedleyForm.getByTestId("save-medley").click();

        const boardMedley = page.locator(
          `[data-medley-name="${editMedleyName}"]`,
        );
        await boardMedley.getByTestId("wishlist-open-medley-details").click();
        const medleyLine = page.getByTestId("wishlist-medley-detail");
        await expect(medleyLine).toBeVisible();
        const medleyEditButton = page.getByTestId("medley-edit-button");
        const medleyDeleteButton = page.getByTestId("medley-delete-button");
        const medleySaveButton = page.getByTestId("medley-save-button");
        const medleyCancelButton = page.getByTestId("medley-cancel-button");

        await expect(medleyEditButton).toBeVisible();
        await expect(medleyDeleteButton).toBeVisible();
        await expect(
          page.getByTestId("wishlist-song-information-panel"),
        ).toHaveCount(0);
        await expect(
          medleyLine.locator('a[href^="/wishlist/song/"]'),
        ).toHaveCount(0);

        const renamedMedley = `${editMedleyName} renamed`;
        await page.getByTestId("wishlist-detail-edit").click();
        await page
          .getByTestId("medley-name-edit")
          .fill(`${editMedleyName} cancelled`);
        await page.getByTestId("medley-name-edit").press("Escape");
        await expect(
          page.getByTestId("wishlist-open-medley-details"),
        ).toHaveText(editMedleyName);
        await page.getByTestId("wishlist-detail-edit").click();
        await page.getByTestId("medley-name-edit").fill(renamedMedley);
        await page
          .locator(".wishlist-medley-songs-panel header strong")
          .click();
        await expect(
          page.getByTestId("wishlist-open-medley-details"),
        ).toHaveText(renamedMedley);

        const songInfo = medleyLine.locator(
          `[data-song-name="${medleySongs[0].title}"]`,
        );
        await songInfo.getByTestId("wishlist-song-information-add").click();
        await songInfo.getByTestId("wishlist-tempo").fill("110");
        await songInfo.getByTestId("wishlist-key").selectOption("C major");
        await songInfo.getByTestId("wishlist-tempo").press("Enter");
        await expect(songInfo.getByTestId("wishlist-song-tempo")).toHaveText(
          /110.*BPM/,
        );
        await expect(songInfo.getByTestId("wishlist-song-key")).toHaveText(
          "C major",
        );

        const originalSongTitle = medleySongs[0].title;
        const renamedSongTitle = `${originalSongTitle} renamed`;
        await songInfo.getByTestId("wishlist-medley-song-edit").click();
        const songEditForm = songInfo.getByTestId(
          "wishlist-medley-song-edit-form",
        );
        await expect(songEditForm).toBeVisible();
        await songEditForm.getByTestId("add-song-name").fill(renamedSongTitle);
        await songEditForm.getByTestId("add-song-name").press("Escape");
        await expect(songInfo.locator("h3")).toHaveText(originalSongTitle);
        await songInfo.getByTestId("wishlist-medley-song-edit").click();
        await songEditForm.getByTestId("add-song-name").fill(renamedSongTitle);
        await page
          .locator(".wishlist-medley-songs-panel header strong")
          .click();
        await expect(
          medleyLine.locator(`[data-song-name="${renamedSongTitle}"] h3`),
        ).toHaveText(renamedSongTitle);
        const renamedSongInfo = medleyLine.locator(
          `[data-song-name="${renamedSongTitle}"]`,
        );
        await renamedSongInfo.getByTestId("wishlist-medley-song-edit").click();
        await renamedSongInfo
          .getByTestId("add-song-name")
          .fill(originalSongTitle);
        await renamedSongInfo.getByTestId("add-song-name").press("Enter");
        await expect(
          medleyLine.locator(`[data-song-name="${originalSongTitle}"] h3`),
        ).toHaveText(originalSongTitle);

        await medleyEditButton.click();
        await expect(medleySaveButton).toBeVisible();
        await expect(medleyCancelButton).toBeVisible();
        await medleyCancelButton.click();

        await medleyEditButton.click();

        const editRows = page.locator(".wishlist-medley-edit-row h3");
        await expect(editRows).toHaveText(
          medleySongs.map((song) => song.title),
        );

        const getMedleyEditSong = (title: string) =>
          page.locator(".wishlist-medley-edit-row").filter({ hasText: title });
        const firstSong = getMedleyEditSong(medleySongs[0].title);
        const secondSong = getMedleyEditSong(medleySongs[1].title);
        const thirdSong = getMedleyEditSong(medleySongs[2].title);

        const dragSong = async (
          from: ReturnType<typeof getMedleyEditSong>,
          to: ReturnType<typeof getMedleyEditSong>,
        ) => {
          const handle = from.getByTestId("medley-drag-song-handle");
          const fromBox = await handle.boundingBox();
          const toBox = await to.boundingBox();
          if (!fromBox || !toBox) {
            throw new Error("Could not measure medley drag handles");
          }
          await page.mouse.move(
            fromBox.x + fromBox.width / 2,
            fromBox.y + fromBox.height / 2,
          );
          await page.mouse.down();
          const movingDown = toBox.y > fromBox.y;
          await page.mouse.move(
            toBox.x + toBox.width / 2,
            movingDown
              ? toBox.y + toBox.height * 0.75
              : toBox.y + toBox.height * 0.25,
            { steps: 8 },
          );
          await page.mouse.up();
        };

        if (
          await firstSong.getByTestId("medley-drag-song-handle").isVisible()
        ) {
          await dragSong(secondSong, firstSong);
          await expect(editRows).toHaveText([
            medleySongs[1].title,
            medleySongs[0].title,
            medleySongs[2].title,
          ]);
          await dragSong(
            getMedleyEditSong(medleySongs[0].title),
            getMedleyEditSong(medleySongs[2].title),
          );
        } else {
          await secondSong.getByTestId("medley-move-song-up").click();
          await expect(editRows).toHaveText([
            medleySongs[1].title,
            medleySongs[0].title,
            medleySongs[2].title,
          ]);
          await getMedleyEditSong(medleySongs[0].title)
            .getByTestId("medley-move-song-down")
            .click();
        }
        await expect(editRows).toHaveText([
          medleySongs[1].title,
          medleySongs[2].title,
          medleySongs[0].title,
        ]);

        await getMedleyEditSong(medleySongs[2].title)
          .getByTestId("medley-remove-song-button")
          .click();
        await expect(editRows).toHaveText([
          medleySongs[1].title,
          medleySongs[0].title,
        ]);
        await medleySaveButton.click();
        await expect(
          medleyLine.locator(".wishlist-medley-songs [data-song-name]"),
        ).toHaveCount(2);
        await expect(
          medleyLine.locator(".wishlist-medley-songs h3"),
        ).toHaveText([medleySongs[1].title, medleySongs[0].title]);
        await expect(
          medleyLine.locator(`[data-song-name="${medleySongs[2].title}"]`),
        ).toHaveCount(0);

        const additionalSong = createdSongs.find(
          (song) => song.title === heavyCrossTitle,
        );
        if (!additionalSong) throw new Error("Missing ungrouped song");
        await medleyEditButton.click();
        await page
          .getByTestId("wishlist-song-search")
          .fill(additionalSong.title);
        await page
          .getByTestId(`wishlist-song-picker-${additionalSong.id}`)
          .click();
        await medleySaveButton.click();
        await expect(
          medleyLine.locator(".wishlist-medley-songs [data-song-name]"),
        ).toHaveCount(3);

        const createdInMedley = `Medley created song ${role} ${testRunId} ${Date.now()}`;
        await medleyEditButton.click();
        await page.getByTestId("wishlist-song-search").fill(createdInMedley);
        await page.getByTestId("medley-create-song-button").click();
        await page.getByTestId("medley-new-song-title").fill(createdInMedley);
        await page.getByTestId("medley-new-song-artist").fill("New Artist");
        await page.getByTestId("medley-new-song-save").click();
        const createdInMedleyRow = page
          .locator(".wishlist-medley-edit-row")
          .filter({
            hasText: createdInMedley,
          });
        await expect(createdInMedleyRow).toBeVisible();
        const createdInMedleyId = await createdInMedleyRow.getAttribute(
          "data-medley-edit-song-id",
        );
        if (!createdInMedleyId) {
          throw new Error(
            "Created medley song has no data-medley-edit-song-id",
          );
        }
        createdSongs.push({
          id: createdInMedleyId,
          title: createdInMedley,
        });
        await medleySaveButton.click();
        await expect(
          medleyLine.locator(".wishlist-medley-songs [data-song-name]"),
        ).toHaveCount(4);

        await medleyDeleteButton.click();
        const deleteDialog = page.getByRole("dialog");
        await expect(deleteDialog).toBeVisible();
        await deleteDialog.getByTestId("medley-cancel-delete-button").click();
        await expect(deleteDialog).toBeHidden();
        await expect(medleyLine).toBeVisible();
        await expect(
          medleyLine.locator(".wishlist-medley-songs [data-song-name]"),
        ).toHaveCount(4);

        await medleyDeleteButton.click();
        await expect(deleteDialog).toBeVisible();
        await deleteDialog.getByTestId("medley-confirm-delete-button").click();
        await expect(page).toHaveURL(/\/wishlist$/);
        await expect(
          page.locator(`[data-medley-name="${renamedMedley}"]`),
        ).toHaveCount(0);
        await expect(getSongRow(page, medleySongs[0].title)).toBeVisible();
        await expect(getSongRow(page, medleySongs[1].title)).toBeVisible();
        await expect(getSongRow(page, medleySongs[2].title)).toBeVisible();
        await expect(getSongRow(page, createdInMedley)).toBeVisible();
      });
    });
  }

  test.describe("Metadata picker", () => {
    test.use({ storageState: MEMBER_FILE });

    test.beforeEach(async ({ page }) => {
      await page.goto("/wishlist", { waitUntil: "networkidle" });
    });

    test("add dialogs are responsive and the medley picker is searchable", async ({
      page,
    }) => {
      await page.setViewportSize({ width: 390, height: 844 });
      await openAddSongDialog(page);
      const songDialog = page.getByTestId("wishlist-add-song-dialog-panel");
      await expect(songDialog).toBeVisible();
      const songBounds = await songDialog.boundingBox();
      expect(songBounds).not.toBeNull();
      expect(songBounds!.x).toBeGreaterThanOrEqual(0);
      expect(songBounds!.x + songBounds!.width).toBeLessThanOrEqual(390);
      await page.keyboard.press("Escape");
      await expect(songDialog).toBeHidden();

      await page.getByTestId("wishlist-create-medley").click();
      const medleyDialog = page.getByTestId(
        "wishlist-create-medley-dialog-panel",
      );
      await expect(medleyDialog).toBeVisible();
      const search = medleyDialog.getByTestId("wishlist-song-search");
      await search.fill(`missing song ${testRunId}`);
      await expect(medleyDialog.getByRole("status")).toBeVisible();
      await page.getByTestId("cancel-medley").click();
      await expect(medleyDialog).toBeHidden();
    });

    test("fits the mobile viewport", async ({ page }) => {
      await page.setViewportSize({ width: 390, height: 844 });
      await openAddSongDialog(page);
      await page.getByTestId("wishlist-create-metadata-open").click();
      const popup = page.getByTestId("wishlist-create-metadata-popup");
      await expect(
        page.getByTestId("wishlist-create-metadata-dialog"),
      ).toHaveAttribute("aria-modal", "true");

      const bounds = await popup
        .locator(".wishlist-metadata-dialog")
        .boundingBox();
      const viewportWidth = await page.evaluate(() => window.innerWidth);
      const viewportHeight = await page.evaluate(() => window.innerHeight);
      expect(bounds).not.toBeNull();
      expect(bounds!.x).toBeGreaterThanOrEqual(0);
      expect(bounds!.x + bounds!.width).toBeLessThanOrEqual(viewportWidth);
      expect(bounds!.y).toBeGreaterThanOrEqual(0);
      expect(bounds!.y + bounds!.height).toBeLessThanOrEqual(viewportHeight);
    });

    test("closes with Escape", async ({ page }) => {
      await openAddSongDialog(page);
      await page.getByTestId("wishlist-create-metadata-open").click();
      await expect(
        page.getByTestId("wishlist-create-metadata-popup"),
      ).toBeVisible();
      await page.keyboard.press("Escape");
      await expect(
        page.getByTestId("wishlist-create-metadata-popup"),
      ).toBeHidden();
    });

    test("song details remain usable on mobile-sized screens", async ({
      page,
    }) => {
      await page.setViewportSize({ width: 390, height: 844 });
      const title = `Detail viewport ${testRunId}`;
      await openAddSongDialog(page);
      await page.getByTestId("add-song-name").fill(title);
      await page.getByTestId("create-song").click();
      const songRow = getSongRow(page, title);
      await expect(songRow).toBeVisible();
      const itemId = await songRow
        .getByTestId("wishlist-item")
        .getAttribute("data-song-id");
      if (!itemId) throw new Error("Created song has no data-song-id");
      createdSongs.push({ id: itemId, title });

      await page.locator("body > main").evaluate((main) => {
        main.style.minHeight = "500vh";
      });
      await openSongDetails(page, songRow);
      await page.getByTestId("wishlist-detail-edit").click();

      const form = page.getByTestId("wishlist-song-edit-form");
      await expect(form).toBeVisible();
      await form.scrollIntoViewIfNeeded();
      const bounds = await form.boundingBox();
      const viewportWidth = await page.evaluate(() => window.innerWidth);

      expect(bounds).not.toBeNull();
      expect(bounds!.x).toBeGreaterThanOrEqual(0);
      expect(bounds!.x + bounds!.width).toBeLessThanOrEqual(viewportWidth);
      await page.getByTestId("wishlist-discussion-panel").click();
      await expect(form).toBeHidden();

      await page.getByTestId("wishlist-label-picker-open").click();
      const labelPanel = page.getByTestId("wishlist-label-picker-panel");
      await expect(labelPanel).toBeVisible();
      const labelPanelBox = await labelPanel.boundingBox();
      const viewportHeight = await page.evaluate(() => window.innerHeight);
      expect(labelPanelBox).not.toBeNull();
      expect(labelPanelBox!.y).toBeGreaterThanOrEqual(0);
      expect(labelPanelBox!.y).toBeLessThan(viewportHeight);
      await page.keyboard.press("Escape");
      await expect(labelPanel).toBeHidden();

      await page.getByTestId("wishlist-feedback-select").click();
      const feedbackPanel = page.getByTestId("wishlist-move-category-popup");
      await expect(feedbackPanel).toBeVisible();
      const feedbackPanelBox = await feedbackPanel.boundingBox();
      expect(feedbackPanelBox).not.toBeNull();
      expect(feedbackPanelBox!.y).toBeGreaterThanOrEqual(0);
      expect(feedbackPanelBox!.y).toBeLessThan(viewportHeight);
      await page.keyboard.press("Escape");
      await expect(feedbackPanel).toBeHidden();

      const category = page.getByTestId("wishlist-song-category-panel");
      const labels = page.getByTestId("wishlist-song-labels-panel");
      const information = page.getByTestId("wishlist-song-information-panel");
      const reviews = page.getByTestId("wishlist-reviews-panel");
      const discussion = page.getByTestId("wishlist-discussion-panel");
      const categoryBox = await category.boundingBox();
      const labelsBox = await labels.boundingBox();
      const informationBox = await information.boundingBox();
      const reviewsBox = await reviews.boundingBox();
      const discussionBox = await discussion.boundingBox();
      expect(categoryBox).not.toBeNull();
      expect(labelsBox).not.toBeNull();
      expect(informationBox).not.toBeNull();
      expect(reviewsBox).not.toBeNull();
      expect(discussionBox).not.toBeNull();
      expect(categoryBox!.y).toBeLessThan(labelsBox!.y);
      expect(labelsBox!.y).toBeLessThan(informationBox!.y);
      expect(informationBox!.y).toBeLessThan(reviewsBox!.y);
      expect(reviewsBox!.y).toBeLessThan(discussionBox!.y);
    });
  });

  test.describe("Category layout", () => {
    test.use({ storageState: MEMBER_FILE });

    test.beforeEach(async ({ page }) => {
      await page.goto("/wishlist", { waitUntil: "networkidle" });
    });

    test("category columns stay side by side on desktop and stack on mobile", async ({
      page,
    }) => {
      const groups = page.getByTestId("wishlist-category-group");
      expect(await groups.count()).toBeGreaterThan(1);
      const first = await groups.nth(0).boundingBox();
      const second = await groups.nth(1).boundingBox();
      expect(first).not.toBeNull();
      expect(second).not.toBeNull();
      const isMobile = await page.evaluate(() => window.innerWidth < 700);
      if (isMobile) {
        expect(second!.y).toBeGreaterThan(first!.y + first!.height - 3);
      } else {
        expect(Math.abs(first!.y - second!.y)).toBeLessThan(3);
        expect(first!.x).toBeLessThan(second!.x);
      }
    });

    test("mobile category changes happen on the song detail page", async ({
      page,
    }) => {
      await page.setViewportSize({ width: 390, height: 844 });
      const title = `Move menu ${testRunId}`;
      await openAddSongDialog(page);
      await page.getByTestId("add-song-name").fill(title);
      await page.getByTestId("create-song").click();
      const song = getSongRow(page, title);
      await expect(song).toBeVisible();
      await expect(song.getByTestId("wishlist-move-category")).toHaveCount(0);
      const id = await song
        .getByTestId("wishlist-item")
        .getAttribute("data-song-id");
      if (!id) throw new Error("Created song has no data-song-id");
      createdSongs.push({ id, title });
      await openSongDetails(page, song);
      await page.getByTestId("wishlist-detail-category").click();
      await page.getByTestId(`wishlist-move-category-${categoryId}`).click();
      await expect(page.getByTestId("wishlist-detail-category")).toHaveText(
        categoryName,
      );
      await page.getByRole("link", { name: "Back to wishlist" }).click();
      await expectInCategory(
        page,
        getSongRow(page, title),
        categoryId,
        categoryName,
      );
    });

    test("mobile drag does not move a song between columns", async ({
      page,
    }) => {
      await page.setViewportSize({ width: 390, height: 844 });
      const title = `Mobile drag ${testRunId}`;
      await openAddSongDialog(page);
      await page.getByTestId("add-song-name").fill(title);
      await page.getByTestId("create-song").click();
      const song = getSongRow(page, title);
      const id = await song
        .getByTestId("wishlist-item")
        .getAttribute("data-song-id");
      if (!id) throw new Error("Created song has no data-song-id");
      createdSongs.push({ id, title });
      const card = song.getByTestId("wishlist-item");
      await card.scrollIntoViewIfNeeded();
      await card.dragTo(page.locator(`[data-category-id="${categoryId}"]`));
      await expectInCategory(page, song, "", "Uncategorized");
    });

    test("desktop drag and drop moves a song between columns", async ({
      page,
    }) => {
      test.skip(test.info().project.name === "mobile");
      await page.emulateMedia({ reducedMotion: "no-preference" });
      await page.setViewportSize({ width: 1280, height: 1200 });
      const title = `Drag move ${testRunId}`;
      await openAddSongDialog(page);
      await page.getByTestId("add-song-name").fill(title);
      await page.getByTestId("create-song").click();
      const song = getSongRow(page, title);
      const id = await song
        .getByTestId("wishlist-item")
        .getAttribute("data-song-id");
      if (!id) throw new Error("Created song has no data-song-id");
      createdSongs.push({ id, title });
      const card = song.getByTestId("wishlist-item");
      await expect(card).toBeVisible();
      await expect(card).toHaveCSS("cursor", "pointer");
      await expect(song.getByTestId("wishlist-drag-handle")).toHaveCount(0);
      await expect(song.getByTestId("wishlist-move-category")).toHaveCount(0);
      await expect(card).toHaveCSS("user-select", "none");
      await card.evaluate((element) =>
        element.scrollIntoView({ block: "center", inline: "nearest" }),
      );
      const songLink = card.getByTestId("wishlist-open-details");
      const songLinkBox = await songLink.boundingBox();
      const sourceBox = await card.boundingBox();
      const target = page.locator(`[data-category-id="${categoryId}"]`);
      const categoryGroups = page.locator(".wishlist-category-groups");
      const categoryGroupsBox = await categoryGroups.boundingBox();
      if (!songLinkBox || !sourceBox || !categoryGroupsBox) {
        throw new Error("Could not measure wishlist drag source and target");
      }

      await page.mouse.move(
        songLinkBox.x + songLinkBox.width / 2,
        songLinkBox.y + songLinkBox.height / 2,
      );
      await page.mouse.down();
      await page.mouse.move(
        songLinkBox.x + songLinkBox.width / 2 + 24,
        songLinkBox.y + songLinkBox.height / 2,
        { steps: 2 },
      );
      await expect(card).toHaveClass(/is-pointer-dragging/);
      await expect(card).toHaveCSS("animation-name", "wishlist-drag-lift");
      await expect(categoryGroups).toHaveClass(/is-pointer-dragging/);
      await expect(categoryGroups).toHaveCSS("overflow-y", "visible");
      await expect(songLink).toHaveCSS("pointer-events", "none");
      await expect(page.getByTestId("topbar")).toHaveCSS("cursor", "grabbing");
      const movingBox = await card.boundingBox();
      if (!movingBox)
        throw new Error("Could not measure the moving wishlist song");
      expect(movingBox.x).toBeGreaterThan(sourceBox.x + 10);
      const outsideY =
        categoryGroupsBox.y +
        categoryGroupsBox.height +
        sourceBox.height / 2 +
        16;
      await page.mouse.move(sourceBox.x + 24, outsideY, { steps: 6 });
      const outsideBox = await card.boundingBox();
      if (!outsideBox)
        throw new Error("Could not measure the dragged wishlist song");
      expect(outsideBox.y).toBeGreaterThan(
        categoryGroupsBox.y + categoryGroupsBox.height,
      );
      await expect(categoryGroups).toHaveClass(/is-pointer-dragging/);
      await expect(categoryGroups).toHaveCSS("overflow-x", "visible");
      await expect(categoryGroups).toHaveCSS("overflow-y", "visible");
      await expect(card).toHaveCSS("visibility", "visible");
      const dropPoint = await visibleColumnDropPoint(page, target);
      await page.mouse.move(dropPoint.x, dropPoint.y, { steps: 8 });
      await expect(target).toHaveClass(/is-pointer-drop-target/);
      await page.mouse.up();
      await expect(categoryGroups).not.toHaveClass(/is-pointer-dragging/);
      await expect(page.getByTestId("topbar")).toHaveCSS("cursor", "auto");
      await expect(page).toHaveURL(/\/wishlist$/);
      await expectInCategory(page, song, categoryId, categoryName);
      const cardBox = await card.boundingBox();
      if (!cardBox) throw new Error("Could not measure the wishlist song card");
      await card.click({
        position: { x: 3, y: cardBox.height / 2 },
      });
      await expect(page).toHaveURL(new RegExp(`/wishlist/song/${id}$`));
    });
  });
});
