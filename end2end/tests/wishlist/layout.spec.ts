import { expect, test } from "@playwright/test";
import {
  ADMIN_FILE,
  gotoHydrated,
  MEMBER_FILE,
  reloadHydrated,
} from "../helpers";
import { createCategory } from "../program-helpers";
import {
  baseURL,
  createSong,
  testRunId,
  type CreatedSong,
} from "../wishlist-fixtures";
import { openSongDetails } from "../detail/ui";
import {
  createWishlistFixtures,
  deleteWishlistFixtures,
  watchCreatedSongs,
  type WishlistFixtures,
} from "../wishlist-support";
import {
  expectInCategory,
  getSongRow,
  openAddSongPage,
  visibleColumnDropPoint,
} from "./ui";

test.describe("Wishlist layout", () => {
  test.describe("Metadata picker", () => {
    test.use({ storageState: MEMBER_FILE });
    const songs: CreatedSong[] = [];
    const createdResponses: Promise<{ id?: string }>[] = [];
    let fixtures: WishlistFixtures | undefined;

    test.beforeAll(async ({ browser }) => {
      fixtures = await createWishlistFixtures(browser, "layout", "Member", {
        heavyCross: false,
      });
    });

    test.beforeEach(async ({ page }) => {
      watchCreatedSongs(page, createdResponses);
      await gotoHydrated(page, "/wishlist");
    });

    test.afterAll(async ({ browser }) => {
      await deleteWishlistFixtures(browser, fixtures, songs, createdResponses);
    });

    test("add dialogs are responsive and the medley picker is searchable", async ({
      page,
    }) => {
      await page.setViewportSize({ width: 390, height: 844 });
      await openAddSongPage(page);
      const createPage = page.getByTestId("wishlist-song-create");
      await expect(createPage).toBeVisible();
      const songBounds = await createPage.boundingBox();
      expect(songBounds).not.toBeNull();
      expect(songBounds!.x).toBeGreaterThanOrEqual(0);
      expect(songBounds!.x + songBounds!.width).toBeLessThanOrEqual(390);
      await page.getByTestId("wishlist-detail-back").click();
      await expect(page).toHaveURL(/\/wishlist$/);

      await page.getByTestId("wishlist-create-medley").click();
      const createMedleyPage = page.getByTestId("wishlist-medley-create");
      await expect(createMedleyPage).toBeVisible();
      const medleyBounds = await createMedleyPage.boundingBox();
      expect(medleyBounds).not.toBeNull();
      expect(medleyBounds!.x).toBeGreaterThanOrEqual(0);
      expect(medleyBounds!.x + medleyBounds!.width).toBeLessThanOrEqual(390);
      const search = createMedleyPage.getByTestId("wishlist-song-search");
      await search.fill(`missing song ${testRunId}`);
      await expect(createMedleyPage.getByRole("status")).toBeVisible();
      await page.getByTestId("wishlist-detail-back").click();
      await expect(page).toHaveURL(/\/wishlist$/);
    });

    test("fits the mobile viewport", async ({ page }) => {
      await page.setViewportSize({ width: 390, height: 844 });
      await openAddSongPage(page);
      const createPage = page.getByTestId("wishlist-song-create");
      await expect(createPage).toBeVisible();

      const bounds = await createPage.boundingBox();
      const viewportWidth = await page.evaluate(() => window.innerWidth);
      expect(bounds).not.toBeNull();
      expect(bounds!.x).toBeGreaterThanOrEqual(0);
      expect(bounds!.x + bounds!.width).toBeLessThanOrEqual(viewportWidth);
    });

    test("song details remain usable on mobile-sized screens", async ({
      page,
    }) => {
      await page.setViewportSize({ width: 390, height: 844 });
      const title = `Detail viewport ${testRunId}`;
      songs.push(await createSong(page.request, { title }));
      await gotoHydrated(page, "/wishlist");
      const songRow = getSongRow(page, title);
      await expect(songRow).toBeVisible();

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
    test.describe.configure({ mode: "serial" });
    test.use({ storageState: MEMBER_FILE });
    const songs: CreatedSong[] = [];
    const createdResponses: Promise<{ id?: string }>[] = [];
    let fixtures: WishlistFixtures | undefined;

    test.beforeAll(async ({ browser }) => {
      fixtures = await createWishlistFixtures(browser, "layout", "Member", {
        heavyCross: false,
      });
    });

    test.afterAll(async ({ browser }) => {
      await deleteWishlistFixtures(browser, fixtures, songs, createdResponses);
    });

    test.beforeEach(async ({ page }) => {
      watchCreatedSongs(page, createdResponses);
      await gotoHydrated(page, "/wishlist");
    });

    test(
      "category columns stay side by side on desktop and stack on mobile",
      { tag: "@mobile" },
      async ({ page }) => {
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
      },
    );

    test("mobile category changes happen on the song detail page", async ({
      page,
    }) => {
      const { categoryId, categoryName } = requiredFixtures();
      await page.setViewportSize({ width: 390, height: 844 });
      const title = `Move menu ${testRunId}`;
      songs.push(await createSong(page.request, { title }));
      await gotoHydrated(page, "/wishlist");
      const song = getSongRow(page, title);
      await expect(song).toBeVisible();
      await expect(song.getByTestId("wishlist-move-category")).toHaveCount(0);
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
      const { categoryId } = requiredFixtures();
      await page.setViewportSize({ width: 390, height: 844 });
      const title = `Mobile drag ${testRunId}`;
      songs.push(await createSong(page.request, { title }));
      await gotoHydrated(page, "/wishlist");
      const song = getSongRow(page, title);
      const card = song.getByTestId("wishlist-item");
      const target = page.locator(`[data-category-id="${categoryId}"]`);
      await target.scrollIntoViewIfNeeded();
      await card.scrollIntoViewIfNeeded();
      await card.dragTo(target);
      await expect(page.locator(".is-pointer-dragging")).toHaveCount(0);
      await expectInCategory(page, song, "", "Uncategorized");
    });

    test("desktop drag stays disabled at 899px", async ({ page }) => {
      test.skip(test.info().project.name === "mobile");
      const { categoryId } = requiredFixtures();
      await page.setViewportSize({ width: 899, height: 800 });
      const title = `Drag move narrow ${testRunId}`;
      songs.push(await createSong(page.request, { title }));
      await gotoHydrated(page, "/wishlist");
      const song = getSongRow(page, title);
      const card = song.getByTestId("wishlist-item");
      const target = page.locator(`[data-category-id="${categoryId}"]`);
      await card.scrollIntoViewIfNeeded();
      const box = await card.boundingBox();
      if (!box) throw new Error("Could not measure the wishlist song");
      await page.mouse.move(box.x + 8, box.y + 8);
      await page.mouse.down();
      await page.mouse.move(box.x + 32, box.y + 8, { steps: 3 });
      await expect(page.locator(".is-pointer-dragging")).toHaveCount(0);
      await page.mouse.up();
      await gotoHydrated(page, "/wishlist");
      await expectInCategory(page, song, "", "Uncategorized");
      await expect(target.getByText(title, { exact: true })).toHaveCount(0);
    });

    test("desktop drag and drop moves a song between columns", async ({
      page,
    }) => {
      test.skip(test.info().project.name === "mobile");
      const { categoryId, categoryName } = requiredFixtures();
      await page.emulateMedia({ reducedMotion: "no-preference" });
      await page.setViewportSize({ width: 1280, height: 1200 });
      const title = `Drag move ${testRunId}`;
      const created = await createSong(page.request, { title });
      songs.push(created);
      await gotoHydrated(page, "/wishlist");
      const song = getSongRow(page, title);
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
      await expect(categoryGroups).toHaveCSS("overflow-x", "auto");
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
      if (!outsideBox) {
        throw new Error("Could not measure the dragged wishlist song");
      }
      expect(outsideBox.y).toBeGreaterThan(
        categoryGroupsBox.y + categoryGroupsBox.height,
      );
      await expect(categoryGroups).toHaveClass(/is-pointer-dragging/);
      await expect(categoryGroups).toHaveCSS("overflow-x", "auto");
      await expect(card).toHaveCSS("visibility", "visible");
      await expect(card).toHaveCSS("position", "fixed");
      const dropPoint = await visibleColumnDropPoint(page, target);
      const firstColumnBox = await page
        .getByTestId("wishlist-category-group")
        .nth(0)
        .boundingBox();
      const secondColumnBox = await page
        .getByTestId("wishlist-category-group")
        .nth(1)
        .boundingBox();
      if (!firstColumnBox || !secondColumnBox) {
        throw new Error("Could not measure the wishlist column gap");
      }
      await page.mouse.move(
        (firstColumnBox.x + firstColumnBox.width + secondColumnBox.x) / 2,
        dropPoint.y,
        { steps: 4 },
      );
      await expect(
        page.locator(".wishlist-category-group.is-pointer-drop-target"),
      ).toHaveCount(1);
      await page.mouse.move(dropPoint.x, dropPoint.y, { steps: 8 });
      await expect(target).toHaveClass(/is-pointer-drop-target/);
      await page.route("**/api/wishlist_move_category", async (route) => {
        await new Promise((resolve) => setTimeout(resolve, 300));
        await route.continue();
      });
      await page.mouse.up();
      await expect(categoryGroups).not.toHaveClass(/is-pointer-dragging/);
      await expect(page.getByTestId("topbar")).toHaveCSS("cursor", "auto");
      await expect(page).toHaveURL(/\/wishlist$/);
      await expectInCategory(page, song, "", "Uncategorized");
      await expectInCategory(page, song, categoryId, categoryName);
      await page.unroute("**/api/wishlist_move_category");
      const categoryTitles = await target
        .locator(
          ".wishlist-medley-song > [data-song-name], .wishlist-items > [data-medley-name]",
        )
        .evaluateAll((elements) =>
          elements.map(
            (element) =>
              element.getAttribute("data-song-name") ??
              element.getAttribute("data-medley-name") ??
              "",
          ),
        );
      expect(categoryTitles).toEqual(
        [...categoryTitles].sort((left, right) =>
          left.toLowerCase().localeCompare(right.toLowerCase()),
        ),
      );
      await reloadHydrated(page);
      await expectInCategory(page, song, categoryId, categoryName);
      const cardBox = await card.boundingBox();
      if (!cardBox) throw new Error("Could not measure the wishlist song card");
      await card.click({ position: { x: 3, y: cardBox.height / 2 } });
      await expect(page).toHaveURL(new RegExp(`/song/${created.id}$`));
    });

    test("desktop drag keeps a scrolled category board under the pointer", async ({
      page,
      browser,
    }) => {
      test.skip(test.info().project.name === "mobile");
      const { categoryId, categoryName } = requiredFixtures();
      await page.setViewportSize({ width: 960, height: 900 });
      const title = `Drag move scrolled ${testRunId}`;
      songs.push(await createSong(page.request, { title }));
      const admin = await browser.newContext({
        storageState: ADMIN_FILE,
        baseURL,
      });
      const extraCategoryIds = await Promise.all(
        [0, 1, 2].map((index) =>
          createCategory(admin.request, `Drag preview ${testRunId} ${index}`),
        ),
      );
      try {
        await gotoHydrated(page, "/wishlist");
        await page.getByTestId("filter-all-songs").click();
        const song = getSongRow(page, title);
        const card = song.getByTestId("wishlist-item");
        const categoryGroups = page.locator(".wishlist-category-groups");
        const uncategorized = page.locator('[data-category-id=""]');
        await uncategorized.scrollIntoViewIfNeeded();
        await card.scrollIntoViewIfNeeded();
        const scrollLeft = await categoryGroups.evaluate(
          (element) => element.scrollLeft,
        );
        expect(scrollLeft).toBeGreaterThan(0);
        const sourceBox = await card.boundingBox();
        if (!sourceBox) throw new Error("Could not measure the wishlist song");
        const startX = sourceBox.x + 24;
        const startY = sourceBox.y + sourceBox.height / 2;
        await page.mouse.move(startX, startY);
        await page.mouse.down();
        await page.mouse.move(startX + 24, startY, { steps: 3 });
        await expect(card).toHaveClass(/is-pointer-dragging/);
        await expect(card).toHaveCSS("position", "fixed");
        expect(
          await categoryGroups.evaluate((element) => element.scrollLeft),
        ).toBe(scrollLeft);
        const movingBox = await card.boundingBox();
        if (!movingBox) throw new Error("Could not measure the dragged song");
        expect(startX + 24).toBeGreaterThanOrEqual(movingBox.x);
        expect(startX + 24).toBeLessThanOrEqual(movingBox.x + movingBox.width);
        expect(startY).toBeGreaterThanOrEqual(movingBox.y);
        expect(startY).toBeLessThanOrEqual(movingBox.y + movingBox.height);
        const target = page.locator(`[data-category-id="${categoryId}"]`);
        const dropPoint = await visibleColumnDropPoint(page, target);
        await page.mouse.move(dropPoint.x, dropPoint.y, { steps: 8 });
        await expect(target).toHaveClass(/is-pointer-drop-target/);
        await page.mouse.up();
        await expectInCategory(page, song, categoryId, categoryName);
      } finally {
        await Promise.all(
          extraCategoryIds.map((id) =>
            admin.request.post("/api/admin_delete_song_category", {
              form: { id },
            }),
          ),
        );
        await admin.close();
      }
    });

    function requiredFixtures(): WishlistFixtures {
      if (!fixtures) throw new Error("Layout fixtures are not ready");
      return fixtures;
    }
  });
});
