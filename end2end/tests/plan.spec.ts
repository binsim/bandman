import { expect, test, type Page } from "@playwright/test";
import {
  ADMIN_FILE,
  ADMIN_PASSWORD,
  ADMIN_USERNAME,
  MEMBER_FILE,
  gotoHydrated,
  reloadHydrated,
} from "./helpers";
import {
  addCatalogEntry,
  addPlanEntry,
  addPlanSpecial,
  addSpecialWish,
  cleanupPlanSongs,
  deleteSongs,
  dragPlanEntry,
  expectProgramHasTitle,
  planAddCandidate,
  planEntry,
  planSection,
  settledBox,
  startPlanDrag,
  type PlanSectionName,
} from "./plan-helpers";
import {
  cleanupProgramFixture,
  createCategory,
  moveSongToProgram,
} from "./program-helpers";
import {
  baseURL,
  createMedley,
  createSong,
  moveSongToCategory,
  testRunId,
} from "./wishlist-fixtures";
import { stubSongLookup } from "./song-lookup-stub";

test.use({ storageState: ADMIN_FILE, baseURL });

test("songs and special wishes can be planned for rehearsal", async ({
  page,
  request,
}) => {
  await stubSongLookup(page);
  const songTitle = `Plan song ${testRunId}`;
  const specialTitle = `Plan special ${testRunId}`;
  const editedTitle = `Plan special edited ${testRunId}`;
  const song = await createSong(request, { title: songTitle });
  let specialId = "";
  try {
    await gotoHydrated(page, "/plan");
    await expect(
      page.getByRole("heading", { name: "Plan", exact: true }),
    ).toBeVisible();
    await expect(planSection(page, "preparing")).toBeVisible();
    await expect(planSection(page, "next")).toBeVisible();
    await expect(planSection(page, "repeat")).toBeVisible();
    await expectPlanSectionOrder(page, ["preparing", "next", "repeat"]);

    await addCatalogEntry(page, "preparing", songTitle);
    await addSpecialWish(page, "next", {
      title: specialTitle,
      artist: "Guest Band",
      link: "https://example.com/special",
    });
    await expect(
      planEntry(page, specialTitle).locator(".wishlist-artist"),
    ).toHaveText("Guest Band");

    await planEntry(page, specialTitle)
      .getByTestId("wishlist-open-details")
      .click();
    await expect(page).toHaveURL(/\/song\/.+\?from=plan/);
    specialId = new URL(page.url()).pathname.split("/").pop() ?? "";
    await expect(page.getByTestId("wishlist-song-detail")).toBeVisible();
    await expect(
      page.getByRole("heading", { name: specialTitle, exact: true }),
    ).toBeVisible();
    await expect(page.getByTestId("wishlist-detail-artist")).toHaveText(
      "Guest Band",
    );
    await expect(page.getByTestId("wishlist-song-link")).toHaveAttribute(
      "href",
      "https://example.com/special",
    );
    await expect(
      page.getByTestId("wishlist-song-information-panel"),
    ).toBeVisible();
    await page.getByTestId("wishlist-detail-edit").click();
    await expect(page.getByTestId("wishlist-song-edit-form")).toBeVisible();
    await page.getByTestId("add-song-name").fill(editedTitle);
    await page.getByTestId("add-song-name").press("Enter");
    await expect(page.getByTestId("wishlist-song-edit-form")).toBeHidden();
    await expect(
      page.getByRole("heading", { name: editedTitle, exact: true }),
    ).toBeVisible();
    await page.getByTestId("wishlist-detail-back").click();
    await expect(page).toHaveURL(/\/plan$/);
    await expect(
      planSection(page, "next").getByText(editedTitle, { exact: true }),
    ).toBeVisible();

    const note = planEntry(page, songTitle).getByTestId("plan-entry-note");
    await note.fill("  Bridge üben  ");
    await Promise.all([
      page.waitForResponse((response) =>
        response.url().includes("/api/plan_set_note"),
      ),
      note.blur(),
    ]);

    await expect(note).toHaveValue("Bridge üben");
    await reloadHydrated(page);
    await expect(
      planEntry(page, songTitle).getByTestId("plan-entry-note"),
    ).toHaveValue("Bridge üben");

    const plan = await request.post("/api/plan_list");
    expect(plan.ok()).toBeTruthy();
    const planData = (await plan.json()) as {
      entries: { note: string | null; kind: { Song?: string } }[];
      catalog: { id: string; title: string }[];
    };
    const noted = planData.catalog.find((item) => item.title === songTitle);
    expect(noted).toBeTruthy();
    expect(
      planData.entries.find((entry) => entry.kind.Song === noted!.id)?.note,
    ).toBe("Bridge üben");
    expect(planData.catalog.some((item) => item.title === editedTitle)).toBe(
      true,
    );
  } finally {
    if (specialId) {
      await cleanupPlanSongs(request, [specialId]);
    }
    await deleteSongs(request, [song.id]);
  }
});

test("the add dialog distinguishes songs with the same title", async ({
  page,
  request,
}) => {
  const songTitle = `Plan song same title ${testRunId}`;
  const [first, second] = await Promise.all([
    createSong(request, { title: songTitle, artist: "First Band" }),
    createSong(request, { title: songTitle, artist: "Second Band" }),
  ]);
  try {
    await gotoHydrated(page, "/plan");
    await planSection(page, "preparing").getByTestId("plan-add").click();
    await expect(page.getByTestId("plan-add-search")).toBeFocused();
    await expect(page.getByTestId("plan-add-hint")).toBeVisible();
    await expect(page.getByTestId("plan-add-special")).toHaveCount(0);
    await expect(page.getByTestId("plan-add-candidate")).toHaveCount(0);
    await page.getByTestId("plan-add-search").fill(songTitle);
    const candidates = planAddCandidate(page, songTitle);
    await expect(candidates).toHaveCount(2);
    await expect(candidates.filter({ hasText: "First Band" })).toBeVisible();
    await expect(candidates.filter({ hasText: "Second Band" })).toBeVisible();
    await page.getByTestId("plan-add-search").fill("Second Band");
    await expect(candidates).toHaveCount(1);
    await expect(candidates.getByText("Second Band")).toBeVisible();
    await candidates.click();
    await expect(
      planSection(page, "preparing").getByText("Second Band"),
    ).toBeVisible();
    await expect(
      planSection(page, "preparing").getByText("First Band"),
    ).toHaveCount(0);
  } finally {
    await deleteSongs(request, [first.id, second.id]);
  }
});

test("plan entries can be dragged between sections", async ({
  page,
  request,
  isMobile,
}) => {
  test.skip(isMobile, "Drag is disabled on small and touch screens");
  const songTitle = `Plan song drag ${testRunId}`;
  const song = await createSong(request, { title: songTitle });
  try {
    await addPlanEntry(request, { song: song.id }, "preparing");
    await gotoHydrated(page, "/plan");
    await expect(
      planEntry(page, songTitle).getByTestId("plan-entry-up"),
    ).toBeHidden();
    await expect(
      planEntry(page, songTitle).getByTestId("plan-entry-move"),
    ).toBeHidden();
    await expect(
      planEntry(page, songTitle).getByTestId("plan-entry-remove"),
    ).toBeHidden();
    await dragPlanEntry(
      page,
      planEntry(page, songTitle),
      planSection(page, "repeat"),
    );
    await expect(
      planSection(page, "repeat").getByText(songTitle, { exact: true }),
    ).toBeVisible();
    await expect(
      planSection(page, "preparing").getByText(songTitle, { exact: true }),
    ).toHaveCount(0);
  } finally {
    await deleteSongs(request, [song.id]);
  }
});

test("plan section drag keeps neighbors from jumping above their slot", async ({
  page,
  request,
  isMobile,
}) => {
  test.skip(isMobile, "Drag is disabled on small and touch screens");
  const titles = [
    `Plan song jump ${testRunId}`,
    `Plan song jump ${testRunId}a`,
    `Plan song jump ${testRunId}b`,
  ];
  const songs = await Promise.all(
    titles.map((title) => createSong(request, { title })),
  );
  try {
    await addPlanEntry(request, { song: songs[0].id }, "preparing");
    await addPlanEntry(request, { song: songs[1].id }, "next");
    await addPlanEntry(request, { song: songs[2].id }, "next");
    await gotoHydrated(page, "/plan");
    const nextA = planEntry(page, titles[1]);
    const nextB = planEntry(page, titles[2]);
    const startA = await settledBox(nextA);
    const startB = await settledBox(nextB);
    const entryIds = [
      (await nextA.getAttribute("data-plan-entry")) ?? "",
      (await nextB.getAttribute("data-plan-entry")) ?? "",
    ];
    await page.evaluate((ids) => {
      const state = window as Window & {
        __planJumpMin?: number;
        __planJumpRaf?: number;
      };
      const samples: number[] = [];
      const tick = () => {
        for (const id of ids) {
          const item = document.querySelector(`[data-plan-entry="${id}"]`);
          if (item) samples.push(item.getBoundingClientRect().top);
        }
        state.__planJumpMin = Math.min(...samples);
        state.__planJumpRaf = requestAnimationFrame(tick);
      };
      tick();
    }, entryIds);
    await startPlanDrag(page, planEntry(page, titles[0]));
    const nextBox = await planSection(page, "next").boundingBox();
    expect(nextBox).not.toBeNull();
    await page.mouse.move(nextBox!.x + nextBox!.width / 2, startA.y + 8, {
      steps: 16,
    });
    await expect(
      planSection(page, "next").getByText(titles[0], { exact: true }),
    ).toBeVisible();
    await page.waitForTimeout(250);
    const minTop = await page.evaluate(
      () =>
        (window as Window & { __planJumpMin?: number }).__planJumpMin ??
        Number.POSITIVE_INFINITY,
    );
    expect(minTop).toBeGreaterThan(Math.min(startA.y, startB.y) - 12);
    await page.mouse.move(0, 0);
    await page.mouse.up();
    await expect(
      planSection(page, "preparing").getByText(titles[0], { exact: true }),
    ).toBeVisible();
    await expect(
      planSection(page, "next").getByText(titles[1], { exact: true }),
    ).toBeVisible();
    await expect(
      planSection(page, "next").getByText(titles[2], { exact: true }),
    ).toBeVisible();
    await expect(page.locator("[data-drag-placeholder]")).toHaveCount(0);
  } finally {
    await page.evaluate(() => {
      const state = window as Window & { __planJumpRaf?: number };
      if (state.__planJumpRaf) cancelAnimationFrame(state.__planJumpRaf);
    });
    await deleteSongs(
      request,
      songs.map((song) => song.id),
    );
  }
});

test("two plan moves keep the same order after a reload", async ({
  page,
  request,
  isMobile,
}) => {
  test.skip(isMobile, "Drag is disabled on small and touch screens");
  const titles = [
    `Plan song reorder ${testRunId}a`,
    `Plan song reorder ${testRunId}b`,
    `Plan song reorder ${testRunId}c`,
  ];
  const songs = await Promise.all(
    titles.map((title) => createSong(request, { title })),
  );
  try {
    for (const song of songs) {
      await addPlanEntry(request, { song: song.id }, "preparing");
    }
    await gotoHydrated(page, "/plan");
    const visible = async () => {
      const headings = await planSection(page, "preparing")
        .getByRole("heading", { level: 3 })
        .allTextContents();
      return headings.filter((title) => titles.includes(title));
    };
    const before = await visible();
    await dragPlanEntry(
      page,
      planEntry(page, before[2]),
      planEntry(page, before[0]),
    );
    await expect.poll(visible).toEqual([before[2], before[0], before[1]]);
    const afterFirst = await visible();
    await dragPlanEntry(
      page,
      planEntry(page, afterFirst[0]),
      planEntry(page, afterFirst[2]),
    );
    await expect
      .poll(visible)
      .toEqual([afterFirst[1], afterFirst[0], afterFirst[2]]);
    const afterMoves = await visible();
    await reloadHydrated(page);
    await expect.poll(visible).toEqual(afterMoves);
  } finally {
    await deleteSongs(
      request,
      songs.map((song) => song.id),
    );
  }
});

test("dropping a plan entry outside the board returns it home", async ({
  page,
  request,
  isMobile,
}) => {
  test.skip(isMobile, "Drag is disabled on small and touch screens");
  const songTitle = `Plan song outside ${testRunId}`;
  const song = await createSong(request, { title: songTitle });
  try {
    await addPlanEntry(request, { song: song.id }, "repeat");
    await gotoHydrated(page, "/plan");
    await expect(planSection(page, "repeat")).toBeVisible();
    const source = planEntry(page, songTitle);
    await source.evaluate((element) =>
      element.scrollIntoView({ block: "end" }),
    );
    const sectionBox = (await planSection(page, "repeat").boundingBox())!;
    const startBox = (await source.boundingBox())!;
    const startOffset = startBox.y - sectionBox.y;
    const boardBox = (await page.locator(".plan-board").boundingBox())!;
    await startPlanDrag(page, source);
    await page.mouse.move(boardBox.x + 40, boardBox.y - 24, { steps: 10 });
    await page.mouse.up();
    await expect
      .poll(async () => {
        const box = await source.boundingBox();
        const currentSection = await planSection(page, "repeat").boundingBox();
        return box && currentSection
          ? Math.abs(box.y - currentSection.y - startOffset)
          : Number.POSITIVE_INFINITY;
      })
      .toBeLessThan(8);
    await expect(
      planSection(page, "repeat").getByText(songTitle, { exact: true }),
    ).toBeVisible();
    await expect(
      planSection(page, "preparing").getByText(songTitle, { exact: true }),
    ).toHaveCount(0);
  } finally {
    await deleteSongs(request, [song.id]);
  }
});

test(
  "plan sections follow rehearsal priority on a phone",
  { tag: "@mobile" },
  async ({ page, isMobile }) => {
    test.skip(!isMobile, "Stacked sections use the phone order");
    await gotoHydrated(page, "/plan");
    await expect(planSection(page, "next")).toBeVisible();
    await expect(planSection(page, "repeat")).toBeVisible();
    await expect(planSection(page, "preparing")).toBeVisible();
    await expectPlanSectionOrder(page, ["next", "repeat", "preparing"]);
  },
);

test(
  "plan entries can be moved with buttons on a phone",
  { tag: "@mobile" },
  async ({ page, request, isMobile }) => {
    test.skip(!isMobile, "Order buttons are shown on small and touch screens");
    const firstTitle = `Plan song mobile ${testRunId}`;
    const secondTitle = `Plan song mobile ${testRunId}b`;
    const [first, second] = await Promise.all([
      createSong(request, { title: firstTitle }),
      createSong(request, { title: secondTitle }),
    ]);
    try {
      await addPlanEntry(request, { song: first.id }, "preparing");
      await addPlanEntry(request, { song: second.id }, "preparing");
      await gotoHydrated(page, "/plan");
      const heading = planSection(page, "preparing").getByRole("heading", {
        name: "In preparation",
      });
      const add = planSection(page, "preparing").getByTestId("plan-add");
      await expect(add).toBeVisible();
      const headingBox = (await heading.boundingBox())!;
      const addBox = (await add.boundingBox())!;
      expect(Math.abs(headingBox.y - addBox.y)).toBeLessThan(12);
      expect(addBox.x).toBeGreaterThan(headingBox.x);
      await expect(
        planEntry(page, firstTitle).getByTestId("plan-entry-down"),
      ).toBeVisible();
      await expect(
        planEntry(page, firstTitle).getByTestId("plan-entry-remove"),
      ).toBeVisible();
      const preparingTitlesBefore = await planSection(page, "preparing")
        .getByRole("heading", { level: 3 })
        .allTextContents();
      const startIndex = preparingTitlesBefore.indexOf(firstTitle);
      expect(startIndex).toBeGreaterThanOrEqual(0);
      if (startIndex === 0) {
        await expect(
          planEntry(page, firstTitle).getByTestId("plan-entry-up"),
        ).toBeDisabled();
      }
      await expect(
        planEntry(page, firstTitle).getByTestId("plan-entry-down"),
      ).toBeEnabled();

      await Promise.all([
        page.waitForResponse((response) =>
          response.url().includes("/api/plan_move_entry"),
        ),
        planEntry(page, firstTitle).getByTestId("plan-entry-down").click(),
      ]);
      await expect(
        planEntry(page, firstTitle).getByTestId("plan-entry-up"),
      ).toBeEnabled();
      await expect(
        planEntry(page, firstTitle).getByTestId("plan-entry-down"),
      ).not.toBeFocused();
      await expect
        .poll(async () => {
          const titles = await planSection(page, "preparing")
            .getByRole("heading", { level: 3 })
            .allTextContents();
          return titles.indexOf(firstTitle);
        })
        .toBe(startIndex + 1);

      await planEntry(page, firstTitle).getByTestId("plan-entry-move").click();
      await expect(page.getByTestId("plan-place-dialog")).toBeVisible();
      await expect(page.getByTestId("plan-place-section")).toHaveCount(2);
      await expect(
        page
          .getByTestId("plan-place-section")
          .filter({ hasText: "In preparation" }),
      ).toHaveCount(0);
      await Promise.all([
        page.waitForResponse((response) =>
          response.url().includes("/api/plan_move_entry"),
        ),
        page
          .getByTestId("plan-place-section")
          .filter({ hasText: "Repeat" })
          .click(),
      ]);
      await expect(
        planSection(page, "repeat").getByText(firstTitle, { exact: true }),
      ).toBeVisible();
      const repeatTitles = await planSection(page, "repeat")
        .getByRole("heading", { level: 3 })
        .allTextContents();
      if (repeatTitles.at(-1) === firstTitle) {
        await expect(
          planEntry(page, firstTitle).getByTestId("plan-entry-down"),
        ).toBeDisabled();
      }
    } finally {
      await deleteSongs(request, [first.id, second.id]);
    }
  },
);

test(
  "plan entries can be removed with the button on a phone",
  { tag: "@mobile" },
  async ({ page, request, isMobile }) => {
    test.skip(!isMobile, "Remove buttons are shown on small and touch screens");
    const songTitle = `Plan song mobile remove ${testRunId}`;
    const specialTitle = `Plan special mobile remove ${testRunId}`;
    const song = await createSong(request, { title: songTitle });
    const special = await addPlanSpecial(request, "preparing", {
      title: specialTitle,
    });
    try {
      await addPlanEntry(request, { song: song.id }, "preparing");
      await gotoHydrated(page, "/plan");
      await Promise.all([
        page.waitForResponse((response) =>
          response.url().includes("/api/plan_remove_entry"),
        ),
        planEntry(page, songTitle).getByTestId("plan-entry-remove").click(),
      ]);
      await expect(planEntry(page, songTitle)).toHaveCount(0);
      await planEntry(page, specialTitle)
        .getByTestId("plan-entry-remove")
        .click();
      await expect(page.getByTestId("plan-song-leave-dialog")).toBeVisible();
      await Promise.all([
        page.waitForResponse((response) =>
          response.url().includes("/api/plan_dispose_item"),
        ),
        page.getByTestId("plan-song-leave-delete").click(),
      ]);
      await expect(planEntry(page, specialTitle)).toHaveCount(0);
    } finally {
      await cleanupPlanSongs(request, [special.songId]);
      await deleteSongs(request, [song.id]);
    }
  },
);

test("plan entries can be removed by dropping them on the trash", async ({
  page,
  request,
  isMobile,
}) => {
  test.skip(isMobile, "Drag is disabled on small and touch screens");
  const songTitle = `Plan song remove ${testRunId}`;
  const song = await createSong(request, { title: songTitle });
  try {
    await addPlanEntry(request, { song: song.id }, "preparing");
    await gotoHydrated(page, "/plan");
    const entry = planEntry(page, songTitle);
    const startBox = await entry.boundingBox();
    expect(startBox).not.toBeNull();
    await startPlanDrag(page, entry);
    const trash = page.getByTestId("plan-remove-drop");
    await expect(trash).toBeVisible();
    const startTrash = await trash.boundingBox();
    expect(startTrash).not.toBeNull();
    await page.mouse.move(
      startTrash!.x + startTrash!.width / 2,
      startTrash!.y + startTrash!.height / 2,
      { steps: 12 },
    );
    await expect(trash).toHaveClass(/is-approaching/);
    await expect
      .poll(async () => (await trash.boundingBox())?.width ?? 0)
      .toBeGreaterThan(startTrash!.width + 40);
    const trashBox = await trash.boundingBox();
    expect(trashBox).not.toBeNull();
    await page.mouse.move(
      trashBox!.x + trashBox!.width / 2,
      trashBox!.y + trashBox!.height / 2,
    );
    await expect(entry).toHaveClass(/is-pointer-removing/);
    await expect
      .poll(async () => (await entry.boundingBox())?.width ?? startBox!.width)
      .toBeLessThan(startBox!.width * 0.8);
    const removingBox = await entry.boundingBox();
    expect(removingBox).not.toBeNull();
    const pointerX = trashBox!.x + trashBox!.width / 2;
    const pointerY = trashBox!.y + trashBox!.height / 2;
    expect(pointerX).toBeGreaterThanOrEqual(removingBox!.x);
    expect(pointerX).toBeLessThanOrEqual(removingBox!.x + removingBox!.width);
    expect(pointerY).toBeGreaterThanOrEqual(removingBox!.y);
    expect(pointerY).toBeLessThanOrEqual(removingBox!.y + removingBox!.height);
    const [response] = await Promise.all([
      page.waitForResponse((response) =>
        response.url().includes("/api/plan_remove_entry"),
      ),
      page.mouse.up(),
    ]);
    expect(response.ok()).toBeTruthy();
    await expect(planEntry(page, songTitle)).toHaveCount(0);
  } finally {
    await deleteSongs(request, [song.id]);
  }
});

test("dropping a special wish on the trash asks how to leave the plan", async ({
  page,
  request,
  isMobile,
}) => {
  test.skip(isMobile, "Drag is disabled on small and touch screens");
  const specialTitle = `Plan special trash ${testRunId}`;
  const special = await addPlanSpecial(request, "preparing", {
    title: specialTitle,
  });
  try {
    await gotoHydrated(page, "/plan");
    await dragPlanEntry(
      page,
      planEntry(page, specialTitle),
      page.getByTestId("plan-remove-drop"),
      null,
    );
    await expect(page.getByTestId("plan-song-leave-dialog")).toBeVisible();
    await page.getByTestId("plan-song-leave-cancel").click();
    await expect(page.getByTestId("plan-song-leave-dialog")).toBeHidden();
    await expect(planEntry(page, specialTitle)).toBeVisible();
  } finally {
    await cleanupPlanSongs(request, [special.songId]);
  }
});

test("finishing a wishlist song moves it into the program", async ({
  page,
  request,
}) => {
  const songTitle = `Plan song finish ${testRunId}`;
  const song = await createSong(request, { title: songTitle });
  try {
    await addPlanEntry(request, { song: song.id }, "repeat");
    await gotoHydrated(page, "/plan");
    await planEntry(page, songTitle).getByTestId("plan-entry-finish").click();
    await expect(page.getByTestId("plan-finish-dialog")).toBeVisible();
    await Promise.all([
      page.waitForResponse((response) =>
        response.url().includes("/api/plan_finish_entry"),
      ),
      page.getByTestId("plan-confirm-finish").click(),
    ]);
    await expect(planEntry(page, songTitle)).toHaveCount(0);
    await expectProgramHasTitle(request, songTitle);
  } finally {
    await deleteSongs(request, [song.id]);
  }
});

test("finishing a program song removes it from the plan without a dialog", async ({
  page,
  request,
}) => {
  const songTitle = `Plan song finish program ${testRunId}`;
  const song = await createSong(request, { title: songTitle });
  try {
    await moveSongToProgram(request, song.id);
    await addPlanEntry(request, { song: song.id }, "repeat");
    await gotoHydrated(page, "/plan");
    await Promise.all([
      page.waitForResponse((response) =>
        response.url().includes("/api/plan_finish_entry"),
      ),
      planEntry(page, songTitle).getByTestId("plan-entry-finish").click(),
    ]);
    await expect(page.getByTestId("plan-finish-dialog")).toHaveCount(0);
    await expect(planEntry(page, songTitle)).toHaveCount(0);
    await expectProgramHasTitle(request, songTitle);
    await reloadHydrated(page);
    await expect(planEntry(page, songTitle)).toHaveCount(0);
    await expectProgramHasTitle(request, songTitle);
  } finally {
    await deleteSongs(request, [song.id]);
  }
});

test("finishing a special wish asks whether to delete it or move it to the program", async ({
  page,
  request,
}) => {
  const deletedTitle = `Plan special finish ${testRunId}`;
  const programmedTitle = `Plan special program ${testRunId}`;
  const [deleted, programmed] = await Promise.all([
    addPlanSpecial(request, "repeat", { title: deletedTitle }),
    addPlanSpecial(request, "repeat", { title: programmedTitle }),
  ]);
  try {
    await gotoHydrated(page, "/plan");
    await planEntry(page, deletedTitle)
      .getByTestId("plan-entry-finish")
      .click();
    await expect(page.getByTestId("plan-song-leave-dialog")).toBeVisible();
    await Promise.all([
      page.waitForResponse((response) =>
        response.url().includes("/api/plan_dispose_item"),
      ),
      page.getByTestId("plan-song-leave-delete").click(),
    ]);
    await expect(planEntry(page, deletedTitle)).toHaveCount(0);

    await planEntry(page, programmedTitle)
      .getByTestId("plan-entry-finish")
      .click();
    await Promise.all([
      page.waitForResponse((response) =>
        response.url().includes("/api/plan_dispose_item"),
      ),
      page.getByTestId("plan-song-leave-program").click(),
    ]);
    await expect(planEntry(page, programmedTitle)).toHaveCount(0);
    await expectProgramHasTitle(request, deletedTitle, false);
    await expectProgramHasTitle(request, programmedTitle);
  } finally {
    await cleanupPlanSongs(request, [deleted.songId, programmed.songId]);
  }
});

test("a planned song leaves the plan when it joins a medley", async ({
  page,
  request,
}) => {
  const firstTitle = `Plan song medley ${testRunId}`;
  const secondTitle = `Plan song medley ${testRunId}b`;
  const medleyName = `Plan medley ${testRunId}`;
  const categoryName = `Plan ${testRunId}`;
  const categoryId = await createCategory(request, categoryName);
  const [first, second] = await Promise.all([
    createSong(request, { title: firstTitle }),
    createSong(request, { title: secondTitle }),
  ]);
  try {
    await Promise.all([
      moveSongToCategory(request, first.id, categoryId),
      moveSongToCategory(request, second.id, categoryId),
    ]);
    await addPlanEntry(request, { song: first.id }, "preparing");
    await createMedley(request, [first.id, second.id], medleyName, categoryId);
    await gotoHydrated(page, "/plan");
    await expect(planEntry(page, firstTitle)).toHaveCount(0);

    await planSection(page, "preparing").getByTestId("plan-add").click();
    await page.getByTestId("plan-add-search").fill(firstTitle);
    await expect(planAddCandidate(page, firstTitle)).toHaveCount(0);
    await page.getByTestId("plan-add-search").fill(medleyName);
    await expect(planAddCandidate(page, medleyName)).toBeVisible();
    await planAddCandidate(page, medleyName).click();
    await expect(page.getByTestId("plan-add-dialog")).toBeHidden();
    await expect(
      planSection(page, "preparing").getByText(medleyName, { exact: true }),
    ).toBeVisible();
    await reloadHydrated(page);
    await expect(
      planSection(page, "preparing").getByText(medleyName, { exact: true }),
    ).toBeVisible();
  } finally {
    await cleanupProgramFixture(request, categoryId, categoryName, [
      first.id,
      second.id,
    ]);
  }
});

test("a planned medley can be dragged to another section", async ({
  page,
  request,
  isMobile,
}) => {
  test.skip(isMobile, "Drag is disabled on small and touch screens");
  const firstTitle = `Plan song medley drag ${testRunId}`;
  const secondTitle = `Plan song medley drag ${testRunId}b`;
  const medleyName = `Plan medley drag ${testRunId}`;
  const categoryName = `Plan drag ${testRunId}`;
  const categoryId = await createCategory(request, categoryName);
  const [first, second] = await Promise.all([
    createSong(request, { title: firstTitle }),
    createSong(request, { title: secondTitle }),
  ]);
  try {
    await Promise.all([
      moveSongToCategory(request, first.id, categoryId),
      moveSongToCategory(request, second.id, categoryId),
    ]);
    const medleyId = await createMedley(
      request,
      [first.id, second.id],
      medleyName,
      categoryId,
    );
    await addPlanEntry(request, { medley: medleyId }, "preparing");
    await gotoHydrated(page, "/plan");
    await dragPlanEntry(
      page,
      planEntry(page, medleyName),
      planSection(page, "next"),
    );
    await expect(
      planSection(page, "next").getByText(medleyName, { exact: true }),
    ).toBeVisible();
    await reloadHydrated(page);
    await expect(
      planSection(page, "next").getByText(medleyName, { exact: true }),
    ).toBeVisible();
  } finally {
    await cleanupProgramFixture(request, categoryId, categoryName, [
      first.id,
      second.id,
    ]);
  }
});

test("plan cards open song details and return to the plan", async ({
  page,
  request,
}) => {
  const wishlistTitle = `Plan song link ${testRunId}`;
  const programTitle = `Plan song program ${testRunId}`;
  const medleySongA = `Plan medley A ${testRunId}`;
  const medleySongB = `Plan medley B ${testRunId}`;
  const medleyName = `Plan medley link ${testRunId}`;
  const categoryName = `Plan link ${testRunId}`;
  const categoryId = await createCategory(request, categoryName);
  const createdSongIds: string[] = [];
  try {
    const [wishlistSong, programSong, songA, songB] = await Promise.all([
      createSong(request, { title: wishlistTitle }),
      createSong(request, { title: programTitle }),
      createSong(request, { title: medleySongA }),
      createSong(request, { title: medleySongB }),
    ]);
    createdSongIds.push(wishlistSong.id, programSong.id, songA.id, songB.id);
    await Promise.all([
      moveSongToCategory(request, songA.id, categoryId),
      moveSongToCategory(request, songB.id, categoryId),
    ]);
    const medleyId = await createMedley(
      request,
      [songA.id, songB.id],
      medleyName,
      categoryId,
    );
    await moveSongToProgram(request, programSong.id);
    await Promise.all([
      addPlanEntry(request, { song: wishlistSong.id }, "preparing"),
      addPlanEntry(request, { song: programSong.id }, "preparing"),
      addPlanEntry(request, { medley: medleyId }, "preparing"),
    ]);
    await gotoHydrated(page, "/plan");

    await planEntry(page, wishlistTitle).getByTestId("plan-entry-note").click();
    await expect(page).toHaveURL(/\/plan$/);

    await planEntry(page, wishlistTitle)
      .getByTestId("wishlist-open-details")
      .click();
    await expect(page).toHaveURL(
      new RegExp(`/song/${wishlistSong.id}\\?from=plan`),
    );
    await expect(page.getByTestId("wishlist-detail-back")).toHaveText(
      "Back to plan",
    );
    await page.getByTestId("wishlist-detail-back").click();
    await expect(page).toHaveURL(/\/plan$/);

    await planEntry(page, programTitle).click({ position: { x: 12, y: 12 } });
    await expect(page).toHaveURL(
      new RegExp(`/song/${programSong.id}\\?from=plan`),
    );
    await expect(page.getByTestId("wishlist-reviews-panel")).toHaveCount(0);
    await expect(page.getByTestId("wishlist-move-to-program")).toHaveCount(0);
    await expect(
      page.getByTestId("wishlist-create-medley-from-song"),
    ).toHaveCount(0);
    await page.getByTestId("wishlist-detail-back").click();
    await expect(page).toHaveURL(/\/plan$/);

    await planEntry(page, medleyName)
      .getByTestId("wishlist-open-medley-details")
      .click();
    await expect(page).toHaveURL(new RegExp(`/medley/${medleyId}\\?from=plan`));
    await page.getByTestId("wishlist-detail-back").click();
    await expect(page).toHaveURL(/\/plan$/);
  } finally {
    await cleanupProgramFixture(
      request,
      categoryId,
      categoryName,
      createdSongIds,
    );
  }
});

test("wishlist songs can move into the program and stay on the plan", async ({
  page,
  request,
}) => {
  const songTitle = `Plan song to program ${testRunId}`;
  const song = await createSong(request, { title: songTitle });
  try {
    await addPlanEntry(request, { song: song.id }, "preparing");
    await gotoHydrated(page, "/plan");
    await expect(
      planEntry(page, songTitle).getByTestId("plan-entry-program"),
    ).toHaveCount(0);
    await planEntry(page, songTitle)
      .getByTestId("wishlist-open-details")
      .click();
    await expect(page.getByTestId("wishlist-move-to-program")).toBeVisible();
    await page.getByTestId("wishlist-move-to-program").click();
    await expect(
      page.getByTestId("wishlist-move-to-program-dialog"),
    ).toBeVisible();
    await Promise.all([
      page.waitForResponse((response) =>
        response.url().includes("/api/wishlist_move_to_program"),
      ),
      page.getByTestId("wishlist-confirm-move-to-program").click(),
    ]);
    await expect(page).toHaveURL(/\/plan$/);
    await expect(
      planSection(page, "preparing").getByText(songTitle, { exact: true }),
    ).toBeVisible();
    await expectProgramHasTitle(request, songTitle);
    const wishlist = await request.post("/api/wishlist_list");
    expect(wishlist.ok()).toBeTruthy();
    const wishlistData = (await wishlist.json()) as {
      items: { title: string }[];
    };
    expect(wishlistData.items.some((item) => item.title === songTitle)).toBe(
      false,
    );
  } finally {
    await deleteSongs(request, [song.id]);
  }
});

test(
  "program song details keep a single line under the title on a phone",
  { tag: "@mobile" },
  async ({ page, request, isMobile }) => {
    test.skip(!isMobile, "The stacked detail layout is used on small screens");
    const songTitle = `Plan song detail line ${testRunId}`;
    const song = await createSong(request, { title: songTitle });
    try {
      await moveSongToProgram(request, song.id);
      await addPlanEntry(request, { song: song.id }, "next");
      await gotoHydrated(page, `/song/${song.id}?from=plan`);
      const heading = page.locator(".wishlist-issue-heading");
      const labels = page.getByTestId("wishlist-song-labels-panel");
      await expect(heading).toBeVisible();
      await expect(labels).toBeVisible();
      expect(
        await heading.evaluate(
          (element) => getComputedStyle(element).borderBottomWidth,
        ),
      ).toBe("1px");
      expect(
        await labels.evaluate(
          (element) => getComputedStyle(element).borderTopWidth,
        ),
      ).toBe("0px");
      expect(
        await page
          .getByTestId("wishlist-song-information-panel")
          .evaluate((element) => getComputedStyle(element).borderTopWidth),
      ).toBe("1px");
      expect(
        await page
          .locator(".wishlist-issue-timeline-row")
          .evaluate((element) => getComputedStyle(element).borderTopWidth),
      ).toBe("1px");
    } finally {
      await deleteSongs(request, [song.id]);
    }
  },
);

test(
  "special wish details keep a line before the discussion on a phone",
  { tag: "@mobile" },
  async ({ page, request, isMobile }) => {
    test.skip(!isMobile, "The stacked detail layout is used on small screens");
    const specialTitle = `Plan special detail line ${testRunId}`;
    const special = await addPlanSpecial(request, "next", {
      title: specialTitle,
      artist: "Guest Band",
      link: "https://example.com/special-line",
    });
    try {
      await gotoHydrated(page, `/song/${special.songId}?from=plan`);
      await expect(page.getByTestId("wishlist-song-detail")).toBeVisible();
      await expect(page.getByTestId("wishlist-move-to-program")).toHaveCount(0);
      await expect(
        page.getByTestId("wishlist-create-medley-from-song"),
      ).toHaveCount(0);
      const blocked = await request.post("/api/wishlist_move_to_program", {
        form: { item_id: special.songId },
      });
      expect(blocked.ok()).toBeFalsy();
      await page.getByTestId("wishlist-delete").click();
      await expect(page.getByTestId("plan-song-leave-dialog")).toBeVisible();
      await page.getByTestId("plan-song-leave-cancel").click();
      await expect(page.getByTestId("plan-song-leave-dialog")).toBeHidden();
      expect(
        await page
          .getByTestId("wishlist-song-information-panel")
          .evaluate((element) => getComputedStyle(element).borderTopWidth),
      ).toBe("1px");
      expect(
        await page
          .getByTestId("wishlist-reviews-panel")
          .evaluate((element) => getComputedStyle(element).borderBottomWidth),
      ).toBe("1px");
      await page.getByTestId("wishlist-detail-edit").click();
      await expect(page.getByTestId("wishlist-song-edit-form")).toBeVisible();
      await expect(page.getByTestId("plan-special-form")).toHaveCount(0);
    } finally {
      await cleanupPlanSongs(request, [special.songId]);
    }
  },
);

async function expectPlanSectionOrder(page: Page, expected: PlanSectionName[]) {
  const positions = await Promise.all(
    expected.map(async (section) => {
      const box = await planSection(page, section).boundingBox();
      expect(box).not.toBeNull();
      return { section, y: box!.y, x: box!.x };
    }),
  );
  const sameRow = positions.every(
    (item) => Math.abs(item.y - positions[0].y) < 8,
  );
  const visualOrder = [...positions]
    .sort((left, right) =>
      sameRow ? left.x - right.x : left.y - right.y || left.x - right.x,
    )
    .map((item) => item.section);
  expect(visualOrder).toEqual(expected);
}

test.describe("Plan access", () => {
  test.use({ storageState: { cookies: [], origins: [] }, baseURL });

  test("guests are asked to sign in", async ({ page }) => {
    await gotoHydrated(page, "/plan");
    await expect(page).toHaveURL(/\/login\?next=\/plan/);
    await expect(page.getByTestId("login-form")).toBeVisible();
    await expect(page.getByText(/unauthenticated/i)).toHaveCount(0);
  });

  test("login returns to the song detail that asked for it", async ({
    page,
    browser,
  }) => {
    const admin = await browser.newContext({
      baseURL,
      storageState: ADMIN_FILE,
    });
    const song = await createSong(admin.request, {
      title: `Plan song login ${testRunId}`,
    });
    try {
      await gotoHydrated(page, `/song/${song.id}?from=plan`);
      await expect(page).toHaveURL(
        new RegExp(`/login\\?next=/song/${song.id}%3Ffrom%3Dplan`),
      );
      await expect(page.getByTestId("login-form")).toBeVisible();
      await page.getByTestId("login-name").fill(ADMIN_USERNAME);
      await page.getByTestId("login-password").fill(ADMIN_PASSWORD);
      await page.getByTestId("login-submit").click();
      await expect(page).toHaveURL(new RegExp(`/song/${song.id}\\?from=plan$`));
      await expect(page.getByTestId("wishlist-song-detail")).toBeVisible();
      await expect(page.getByTestId("wishlist-detail-back")).toHaveText(
        "Back to plan",
      );
    } finally {
      await deleteSongs(admin.request, [song.id]);
      await admin.close();
    }
  });
});

test.describe("Plan member", () => {
  test.use({ storageState: MEMBER_FILE, baseURL });

  test("members can add a song and save a plan note", async ({
    page,
    request,
  }) => {
    const songTitle = `Plan song member ${testRunId}`;
    const song = await createSong(request, { title: songTitle }, "Member");
    try {
      await gotoHydrated(page, "/plan");
      await addCatalogEntry(page, "preparing", songTitle);
      const note = planEntry(page, songTitle).getByTestId("plan-entry-note");
      await note.fill("Member note");
      await Promise.all([
        page.waitForResponse((response) =>
          response.url().includes("/api/plan_set_note"),
        ),
        note.blur(),
      ]);
      await expect(note).toHaveValue("Member note");
      await reloadHydrated(page);
      await expect(
        planSection(page, "preparing").getByText(songTitle, { exact: true }),
      ).toBeVisible();
      await expect(note).toHaveValue("Member note");
    } finally {
      await deleteSongs(request, [song.id]);
    }
  });
});
