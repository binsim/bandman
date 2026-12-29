import { expect, test } from "@playwright/test";
import { gotoHydrated, MEMBER_FILE } from "../helpers";
import { createSong, testRunId, type CreatedSong } from "../wishlist-fixtures";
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
  openAddSongDialog,
  visibleColumnDropPoint,
} from "./ui";

test.describe("Wishlist layout", () => {
  test.describe("Metadata picker", () => {
    test.use({ storageState: MEMBER_FILE });
    const songs: CreatedSong[] = [];
    const createdResponses: Promise<{ id?: string }>[] = [];

    test.beforeEach(async ({ page }) => {
      watchCreatedSongs(page, createdResponses);
      await gotoHydrated(page, "/wishlist");
    });

    test.afterAll(async ({ browser }) => {
      await deleteWishlistFixtures(browser, undefined, songs, createdResponses);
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
      await expectInCategory(page, song, "", "Uncategorized");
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
      if (!outsideBox) {
        throw new Error("Could not measure the dragged wishlist song");
      }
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
      await card.click({ position: { x: 3, y: cardBox.height / 2 } });
      await expect(page).toHaveURL(new RegExp(`/song/${created.id}$`));
    });

    function requiredFixtures(): WishlistFixtures {
      if (!fixtures) throw new Error("Layout fixtures are not ready");
      return fixtures;
    }
  });
});
