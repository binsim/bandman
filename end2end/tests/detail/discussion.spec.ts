import { expect, test, type Page } from "@playwright/test";
import { ADMIN_FILE, gotoHydrated, waitForHydration } from "../helpers";
import {
  baseURL,
  createSong,
  deleteSong,
  testRunId,
} from "../wishlist-fixtures";
import { getSongRow } from "../wishlist/ui";
import { openSongDetails } from "./ui";

const pdfFile = {
  name: "score.pdf",
  mimeType: "application/pdf",
  buffer: Buffer.from("%PDF-1.4 discussion"),
};
const docxFile = {
  name: "notes.docx",
  mimeType:
    "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
  buffer: Buffer.from("PK\u0003\u0004discussion"),
};

test.use({ storageState: ADMIN_FILE });

test("members can discuss a song and attach files", async ({
  page,
  browser,
}) => {
  const title = `Discussion song ${testRunId}`;
  const song = await createSong(page.request, { title });
  await gotoHydrated(page, "/wishlist");
  await openSongDetails(page, getSongRow(page, title));
  const panel = page.getByTestId("wishlist-discussion-panel");
  await expect(panel).toBeVisible();
  await expect(panel).not.toContainText(
    /No discussion yet|Noch keine Diskussion/,
  );
  await expect(panel.getByTestId("wishlist-discussion-attach")).toHaveCount(0);
  const filesPanel = page.getByTestId("wishlist-files-panel");
  await expect(filesPanel.getByTestId("wishlist-files-attach")).toBeVisible();
  await expect(filesPanel.getByTestId("wishlist-files-input")).toHaveClass(
    /sr-only/,
  );

  const composer = panel.locator("form.wishlist-discussion-form").last();
  await expect(page.getByTestId("wishlist-issue-status")).toHaveText(
    /Open|Offen/,
  );
  await composer.getByTestId("wishlist-discussion-input").fill("Hello band");
  await composer.getByTestId("wishlist-discussion-submit").click();
  const comment = panel.getByTestId("wishlist-discussion-comment").first();
  await expect(comment).toContainText("Hello band");
  await expect(comment.locator(":scope > .wishlist-issue-avatar")).toBeVisible();
  await expect(
    comment.locator(".wishlist-issue-comment-header .wishlist-issue-avatar"),
  ).toHaveCount(0);
  await expect(page.getByTestId("wishlist-issue-status")).toHaveText(
    /In progress|In Bearbeitung/,
  );
  await expect(
    comment.getByTestId("wishlist-discussion-replies-toggle"),
  ).toHaveCount(0);
  await expect(comment.getByTestId("wishlist-discussion-input")).toHaveCount(0);
  await comment.getByTestId("wishlist-comment-reply-open").click();

  await comment.getByTestId("wishlist-discussion-input").fill("A reply");
  await comment.getByTestId("wishlist-discussion-submit").click();
  const thread = panel.getByTestId("wishlist-discussion-thread").first();
  await expect(
    thread.getByTestId("wishlist-discussion-replies-toggle"),
  ).toContainText(/Collapse replies|Antworten einklappen/);
  await expect(thread.getByTestId("wishlist-discussion-comment")).toHaveCount(
    1,
  );
  await expect(thread.locator(":scope > .wishlist-issue-avatar")).toBeVisible();
  await expect(panel).toContainText("A reply");
  await page.reload();
  await waitForHydration(page);
  await expect(thread.getByTestId("wishlist-discussion-comment")).toHaveCount(
    1,
  );
  await expect(
    thread.getByTestId("wishlist-discussion-replies-toggle"),
  ).toContainText(/Collapse replies|Antworten einklappen/);

  await thread.getByTestId("wishlist-discussion-replies-toggle").click();
  await expect(thread.getByTestId("wishlist-discussion-comment")).toHaveCount(
    0,
  );
  await expect(
    thread.getByTestId("wishlist-discussion-replies-toggle"),
  ).toContainText(/1 reply|1 Antwort/);
  await expect(thread.getByTestId("wishlist-discussion-input")).toHaveCount(0);
  await thread.getByTestId("wishlist-discussion-replies-toggle").click();

  await thread.getByTestId("wishlist-comment-edit").first().click();
  await thread.getByTestId("wishlist-comment-edit-body").fill("Hello edited");
  await thread.getByTestId("wishlist-comment-save").click();
  await expect(panel).toContainText("Hello edited");
  await expect(thread.getByTestId("wishlist-discussion-input")).toBeVisible();

  await composer.getByTestId("wishlist-discussion-input").fill("A thread");
  await composer.getByTestId("wishlist-discussion-more").click();
  await expect(
    composer.getByTestId("wishlist-discussion-comment-action"),
  ).toBeVisible();
  await expect(
    composer.getByTestId("wishlist-discussion-start-thread"),
  ).toBeVisible();
  await composer.getByTestId("wishlist-discussion-start-thread").click();
  const emptyThread = panel.getByTestId("wishlist-discussion-thread").nth(1);
  await expect(panel.getByTestId("wishlist-discussion-thread")).toHaveCount(2);
  await expect(panel).toContainText("A thread");
  await expect(
    emptyThread.getByTestId("wishlist-discussion-input"),
  ).toBeVisible();
  await expect(
    emptyThread.getByTestId("wishlist-comment-reply-open"),
  ).toHaveCount(0);
  await expect(
    panel.getByTestId("wishlist-discussion-open-threads"),
  ).toHaveText("2");
  await expect(
    panel.getByTestId("wishlist-discussion-open-threads"),
  ).toHaveAttribute("aria-label", /2.*open threads|2.*offene Threads/);
  await expect(page.getByTestId("wishlist-issue-close")).toBeEnabled();
  await emptyThread
    .getByTestId("wishlist-discussion-input")
    .fill("Closing note");
  await emptyThread
    .locator("button.btn")
    .filter({ hasText: /Resolve thread|Thread schließen/ })
    .click();
  await expect(emptyThread).toContainText(/Resolved|Geschlossen/);
  await emptyThread.getByTestId("wishlist-discussion-replies-toggle").click();
  await expect(panel).toContainText("Closing note");
  await expect(
    emptyThread.getByTestId("wishlist-discussion-submit"),
  ).toHaveText(/Reopen thread|Thread neu öffnen/);
  await thread.getByTestId("wishlist-thread-resolve").first().click();
  await expect(
    thread.getByTestId("wishlist-discussion-replies-toggle"),
  ).toContainText(/1 reply|1 Antwort/);
  await expect(
    panel.getByTestId("wishlist-discussion-open-threads"),
  ).toHaveCount(0);
  await thread.getByTestId("wishlist-discussion-replies-toggle").click();
  await expect(thread.getByTestId("wishlist-discussion-submit")).toHaveText(
    /Reopen thread|Thread neu öffnen/,
  );
  await thread.getByTestId("wishlist-discussion-input").fill("Reopened");
  await thread.getByTestId("wishlist-discussion-submit").click();
  await expect(panel).toContainText("Reopened");
  await expect(
    panel.getByTestId("wishlist-discussion-open-threads"),
  ).toHaveText("1");
  await expect(
    panel.getByTestId("wishlist-discussion-open-threads"),
  ).toHaveAttribute("aria-label", /1.*open thread|1.*offener Thread/);
  await thread.getByTestId("wishlist-thread-resolve").first().click();
  await expect(
    panel.getByTestId("wishlist-discussion-open-threads"),
  ).toHaveCount(0);

  await filesPanel
    .getByTestId("wishlist-files-input")
    .setInputFiles([pdfFile, docxFile]);
  await expect(filesPanel.getByTestId("wishlist-files-item")).toHaveCount(2);

  const pdfLink = filesPanel.getByTestId("wishlist-files-item").filter({
    hasText: "score.pdf",
  });
  const href = await pdfLink.getAttribute("href");
  expect(href).toBeTruthy();
  const downloaded = await page.request.get(href!);
  expect(downloaded.ok()).toBeTruthy();
  expect(downloaded.headers()["content-disposition"]).toContain("score.pdf");
  expect(await downloaded.body()).toEqual(pdfFile.buffer);

  const anonymous = await browser.newContext({
    baseURL,
    storageState: { cookies: [], origins: [] },
  });
  try {
    const denied = await anonymous.request.get(href!);
    expect(denied.status()).toBe(401);
  } finally {
    await anonymous.close();
  }

  await thread.getByTestId("wishlist-comment-delete").first().click();
  await expect(panel).toContainText(/Comment deleted|Kommentar gelöscht/);

  await deleteSong(page.request, song.id);
});

test("scrolling keeps the compact title and sidebar readable", async ({
  page,
}) => {
  const title = `Sticky heading song ${testRunId}`;
  const song = await createSong(page.request, { title });
  await gotoHydrated(page, `/song/${song.id}`);
  const heading = page.getByTestId("wishlist-issue-heading");
  const panel = page.getByTestId("wishlist-discussion-panel");
  const composer = panel.locator("form.wishlist-discussion-form").last();
  await expect(heading).not.toHaveClass(/is-stuck/);
  await expect(heading.locator(".wishlist-issue-byline")).toBeVisible();

  for (let index = 1; index <= 8; index += 1) {
    await composer
      .getByTestId("wishlist-discussion-input")
      .fill(`Kommentar ${index}`);
    await composer.getByTestId("wishlist-discussion-submit").click();
    await expect(panel).toContainText(`Kommentar ${index}`);
  }
  await composer.getByTestId("wishlist-discussion-input").fill("Open thread");
  await composer.getByTestId("wishlist-discussion-more").click();
  await composer.getByTestId("wishlist-discussion-start-thread").click();
  await expect(
    panel.getByTestId("wishlist-discussion-open-threads"),
  ).toHaveText("1");

  await page.evaluate(() => window.scrollTo(0, 0));
  const discussionTop = await panel.evaluate(
    (element) => element.getBoundingClientRect().top,
  );
  let stuckAt = 0;
  for (let y = 10; y <= 240; y += 10) {
    await page.evaluate((scrollY) => window.scrollTo(0, scrollY), y);
    if (
      await heading.evaluate((element) =>
        element.classList.contains("is-stuck"),
      )
    ) {
      stuckAt = y;
      break;
    }
  }
  expect(stuckAt).toBeGreaterThan(0);
  const discussionTopAfterStick = await panel.evaluate(
    (element) => element.getBoundingClientRect().top,
  );
  expect(
    Math.abs(discussionTopAfterStick - (discussionTop - stuckAt)),
  ).toBeLessThan(8);

  await page.evaluate(() => window.scrollTo(0, document.body.scrollHeight));
  await expect(heading).toHaveClass(/is-stuck/);
  await expect(page.getByTestId("wishlist-issue-status")).toBeVisible();
  await expect(heading.locator("h1")).toHaveText(title);
  await expect(heading.locator(".wishlist-issue-byline")).toBeHidden();
  await expect(heading.getByTestId("wishlist-issue-open-threads")).toHaveText(
    "1",
  );
  await expect(page.getByTestId("wishlist-files-panel")).toBeVisible();
  await expect(page.getByTestId("wishlist-move-to-program")).toBeVisible();

  await heading.getByTestId("wishlist-issue-open-threads").click();
  await expect(panel.locator("[data-open-thread='true']")).toBeInViewport();

  await deleteSong(page.request, song.id);
});

test("metadata changes appear in the discussion history", async ({ page }) => {
  const title = `History song ${testRunId}`;
  const renamed = `History renamed ${testRunId}`;
  const song = await createSong(page.request, { title });
  await gotoHydrated(page, `/song/${song.id}`);
  const panel = page.getByTestId("wishlist-discussion-panel");

  await page.getByTestId("wishlist-detail-edit").click();
  await page.getByTestId("add-song-name").fill(renamed);
  await page.getByTestId("add-song-name").press("Enter");
  await expect(panel.getByTestId("wishlist-discussion-event")).toContainText(
    renamed,
  );

  const songInformation = page.getByTestId("wishlist-song-information-panel");
  await songInformation.getByTestId("wishlist-song-information-add").click();
  await songInformation.getByTestId("wishlist-tempo").fill("120");
  await songInformation.getByTestId("wishlist-tempo").press("Enter");
  await expect(panel).toContainText(/120.*BPM/);
  await expect(panel).toContainText(/changed the tempo|hat das Tempo/);
  await expect(
    panel.locator(".wishlist-badge.wishlist-music-detail"),
  ).toContainText(/120.*BPM/);

  await deleteSong(page.request, song.id);
});

test("label changes keep the scroll position stable", async ({ page }) => {
  const title = `History label scroll ${testRunId}`;
  const song = await createSong(page.request, { title });
  await gotoHydrated(page, `/song/${song.id}`);
  const panel = page.getByTestId("wishlist-discussion-panel");
  const composer = panel.locator("form.wishlist-discussion-form").last();
  for (let index = 1; index <= 8; index += 1) {
    await composer
      .getByTestId("wishlist-discussion-input")
      .fill(`Kommentar ${index}`);
    await composer.getByTestId("wishlist-discussion-submit").click();
    await expect(panel).toContainText(`Kommentar ${index}`);
  }

  await toggleFirstLabel(page);
  await expect(panel.getByTestId("wishlist-discussion-event")).toHaveCount(2);

  await page.evaluate(() => window.scrollTo(0, 0));
  await toggleFirstLabel(page);
  await expect(panel.getByTestId("wishlist-discussion-event")).toHaveCount(1);
  expect(await page.evaluate(() => window.scrollY)).toBe(0);

  await page.evaluate(() => window.scrollTo(0, 400));
  const middleBefore = await page.evaluate(() => window.scrollY);
  expect(middleBefore).toBeGreaterThan(0);
  await toggleFirstLabel(page);
  await expect(panel.getByTestId("wishlist-discussion-event")).toHaveCount(2);
  expect(await page.evaluate(() => window.scrollY)).toBe(middleBefore);

  await page.evaluate(() => window.scrollTo(0, document.body.scrollHeight));
  const before = await page.evaluate(() => ({
    scrollY: window.scrollY,
    maxScroll: document.documentElement.scrollHeight - window.innerHeight,
  }));
  expect(Math.abs(before.scrollY - before.maxScroll)).toBeLessThan(8);

  await toggleFirstLabel(page);
  await expect(panel.getByTestId("wishlist-discussion-event")).toHaveCount(1);
  const afterRemove = await page.evaluate(() => ({
    scrollY: window.scrollY,
    maxScroll: document.documentElement.scrollHeight - window.innerHeight,
  }));
  expect(Math.abs(afterRemove.scrollY - afterRemove.maxScroll)).toBeLessThan(8);

  await toggleFirstLabel(page);
  await expect(panel.getByTestId("wishlist-discussion-event")).toHaveCount(2);
  const afterAdd = await page.evaluate(() => ({
    scrollY: window.scrollY,
    maxScroll: document.documentElement.scrollHeight - window.innerHeight,
  }));
  expect(Math.abs(afterAdd.scrollY - afterAdd.maxScroll)).toBeLessThan(8);

  await composer.getByTestId("wishlist-discussion-input").fill("Kommentar 9");
  await composer.getByTestId("wishlist-discussion-submit").click();
  await expect(panel).toContainText("Kommentar 9");
  const afterComment = await page.evaluate(() => ({
    scrollY: window.scrollY,
    maxScroll: document.documentElement.scrollHeight - window.innerHeight,
  }));
  expect(Math.abs(afterComment.scrollY - afterComment.maxScroll)).toBeLessThan(
    8,
  );

  await deleteSong(page.request, song.id);
});

test("label changes show the affected label in the history", async ({
  page,
}) => {
  const title = `History label ${testRunId}`;
  const song = await createSong(page.request, { title });
  await gotoHydrated(page, `/song/${song.id}`);
  const panel = page.getByTestId("wishlist-discussion-panel");

  await page.getByTestId("wishlist-label-picker-open").click();
  await page
    .getByTestId("wishlist-label-picker-panel")
    .locator(".label-picker-option")
    .first()
    .click();
  await page.keyboard.press("Escape");
  await expect(panel.getByTestId("wishlist-discussion-event")).toContainText(
    /added the label|hat das Label hinzugefügt/,
  );
  await expect(
    panel
      .getByTestId("wishlist-discussion-event")
      .locator(".wishlist-label-badge"),
  ).toBeVisible();

  await page.getByTestId("wishlist-label-picker-open").click();
  await page
    .getByTestId("wishlist-label-picker-panel")
    .locator(".label-picker-option")
    .first()
    .click();
  await expect(page.getByTestId("wishlist-song-labels-panel")).toHaveAttribute(
    "aria-busy",
    "false",
  );
  await page.keyboard.press("Escape");
  await expect(panel.getByTestId("wishlist-discussion-event")).toHaveCount(0);

  await deleteSong(page.request, song.id);
});

test("uploading a file moves an open song to in progress", async ({ page }) => {
  const title = `Upload status song ${testRunId}`;
  const song = await createSong(page.request, { title });
  await gotoHydrated(page, `/song/${song.id}`);
  await expect(page.getByTestId("wishlist-issue-status")).toHaveText(
    /Open|Offen/,
  );
  await page.getByTestId("wishlist-files-input").setInputFiles(pdfFile);
  await expect(page.getByTestId("wishlist-files-item")).toHaveCount(1);
  await expect(page.getByTestId("wishlist-issue-status")).toHaveText(
    /In progress|In Bearbeitung/,
  );
  await deleteSong(page.request, song.id);
});

async function toggleFirstLabel(page: Page) {
  await page.getByTestId("wishlist-label-picker-open").click();
  await page
    .getByTestId("wishlist-label-picker-panel")
    .locator(".label-picker-option")
    .first()
    .evaluate((element: HTMLElement) => element.click());
  await expect(page.getByTestId("wishlist-song-labels-panel")).toHaveAttribute(
    "aria-busy",
    "false",
  );
  await page.keyboard.press("Escape");
}
