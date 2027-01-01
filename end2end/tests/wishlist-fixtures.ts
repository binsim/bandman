import { expect, type APIRequestContext } from "@playwright/test";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { ADMIN_FILE, MEMBER_FILE, PARTICIPANT_FILE } from "./helpers";

const fixtureDir = join(__dirname, "../playwright");
export const testRunId = readFileSync(
  join(fixtureDir, ".e2e-run-id"),
  "utf8",
).trim();
export const baseURL =
  process.env.PLAYWRIGHT_BASE_URL ?? "http://127.0.0.1:3000";

export const wishlistRoles = [
  ["Member", MEMBER_FILE],
  ["Participant", PARTICIPANT_FILE],
  ["Admin", ADMIN_FILE],
] as const;

export type WishlistRole = (typeof wishlistRoles)[number][0];

export type CreatedSong = { id: string; title: string; role?: WishlistRole };

export const testSongTitlePattern =
  /^(?:Heavy Cross .+|Medley Song (?:Member|Participant|Admin) .+|TestSong (?:Member|Participant|Admin) .+|Metadata song (?:Member|Participant|Admin) .+|Column song (?:Member|Participant|Admin) .+|Existing category song (?:Member|Participant|Admin) .+|Editable metadata (?:Member|Participant|Admin) .+|A very long formatted song title that must stay inside its card (?:Member|Participant|Admin) .+|Medley source (?:Member|Participant|Admin) .+|Medley addition (?:Member|Participant|Admin) .+|Uncategorized group (?:Member|Participant|Admin) .+|Dummy Title (?:Member|Participant|Admin) .+|Detail title (?:Member|Participant|Admin) .+|Detail info (?:Member|Participant|Admin) .+|Detail field (?:Member|Participant|Admin) .+|Detail feedback (?:Member|Participant|Admin) .+|Detail delete (?:Member|Participant|Admin) .+|Detail category (?:Member|Participant|Admin) .+|Medley candidate (?:Member|Participant|Admin) .+|Medley edit candidate (?:Member|Participant|Admin) .+|Medley label (?:song|partner) (?:Member|Participant|Admin) .+|Detail viewport .+|Move menu .+|Drag move .+|Mobile drag .+|Medley created song (?:Member|Participant|Admin) .+|Program song (?:mobile |layout |link |link edited |preview |cancel |scroll |round |partial )?\d{13}b?|Program medley [AB] (?:layout |link )?\d{13}|Plan song (?:.+\s)?\d{13}[a-z]?|Plan special (?:.+\s)?\d{13}|Plan medley [AB] \d{13}|Medley preview [AB] \d{13}|Medley phone [AB] \d{13})$/;

export const testMedleyNamePattern =
  /^(?:(?:Test Medley|Edit medley|Details medley|Detail medley labels) (?:Member|Participant|Admin) .+|A medley title that should wrap safely within its column .+|Program medley (?:layout |link )?\d{13}|Plan medley (?:link |drag )?\d{13}|Medley preview \d{13}|Medley phone \d{13})$/;

const testCategoryNamePattern =
  /^(?:Party (?:board|detail|medley|medleys|layout) (?:Member|Participant|Admin) \d{13}|Party \d{13}|Program (?:mobile |layout |columns |link |partial |preview(?: cancel| scroll)? )?\d{13}(?: \d+)?|Plan (?:link |drag |preview )?\d{13}|Drag preview(?: hold)? \d{13}(?: \d+)?)$/;

const testLabelNamePattern =
  /^(?:(?:Short|Zed) (?:board|detail|medley|medleys|layout) (?:Member|Participant|Admin) \d{13}|(?:Short|Two guitars) \d{13})$/;

export async function createSong(
  request: APIRequestContext,
  songInfo: {
    title: string;
    artist?: string;
    link?: string;
    tempo?: string;
    musical_key?: string;
  },
  role?: WishlistRole,
): Promise<CreatedSong> {
  const response = await request.post("/api/wishlist_create_with_metadata", {
    form: {
      title: songInfo.title,
      artist: songInfo.artist ?? "",
      link: songInfo.link ?? "",
      tempo: songInfo.tempo ?? "",
      musical_key: songInfo.musical_key ?? "",
    },
  });
  if (!response.ok()) {
    throw new Error(
      `Could not create song: ${JSON.stringify(songInfo)} due to ${await response.text()}`,
    );
  }
  const song = (await response.json()) as { id: string };
  return { id: song.id, title: songInfo.title, ...(role && { role }) };
}

export async function moveSongToCategory(
  request: APIRequestContext,
  itemId: string,
  categoryId: string,
): Promise<void> {
  const moved = await request.post("/api/wishlist_move_category", {
    form: { item_id: itemId, category_id: categoryId },
  });
  if (!moved.ok()) {
    throw new Error(
      `Could not move song ${itemId} to category ${categoryId}: ${await moved.text()}`,
    );
  }
}

export async function deleteSong(
  request: APIRequestContext,
  itemId: string,
): Promise<void> {
  const response = await request.post("/api/wishlist_delete", {
    form: { item_id: itemId },
  });
  if (!response.ok()) {
    throw new Error(
      `Could not delete song ${itemId}: ${await response.text()}`,
    );
  }
}

export async function createMedley(
  request: APIRequestContext,
  itemIds: string[],
  name: string,
  categoryId: string,
): Promise<string> {
  const body = new URLSearchParams();
  itemIds.forEach((id, index) => body.append(`item_ids[${index}]`, id));
  body.set("name", name);
  body.set("category_id", categoryId);
  const response = await request.post("/api/wishlist_create_medley", {
    headers: { "content-type": "application/x-www-form-urlencoded" },
    data: body.toString(),
  });
  expect(response.ok(), await response.text()).toBeTruthy();
  return (await response.json()) as string;
}

type CleanupSong = {
  id: string;
  title: string;
  medley_id: string | null;
  medley_name: string | null;
  plan_only?: boolean;
};

async function listCleanupData(request: APIRequestContext): Promise<{
  items: CleanupSong[];
  programItems: CleanupSong[];
  rounds: { id: string; category_id: string | null }[];
  categories: { id: string; name: string }[];
  labels: { id: string; name: string }[];
}> {
  const [wishlistResponse, programResponse, planResponse] = await Promise.all([
    request.post("/api/wishlist_list"),
    request.post("/api/program_list"),
    request.post("/api/plan_list"),
  ]);
  if (!wishlistResponse.ok()) {
    throw new Error(
      `Could not list wishlist for cleanup: ${await wishlistResponse.text()}`,
    );
  }
  if (!programResponse.ok()) {
    throw new Error(
      `Could not list program for cleanup: ${await programResponse.text()}`,
    );
  }
  if (!planResponse.ok()) {
    throw new Error(
      `Could not list plan for cleanup: ${await planResponse.text()}`,
    );
  }
  const wishlist = (await wishlistResponse.json()) as {
    items: CleanupSong[];
    metadata: {
      categories: { id: string; name: string }[];
      labels: { id: string; name: string }[];
    };
  };
  const program = (await programResponse.json()) as {
    items: CleanupSong[];
    rounds: { id: string; category_id: string | null }[];
  };
  const plan = (await planResponse.json()) as {
    catalog: Array<CleanupSong & { plan_only: boolean }>;
  };
  const songs = new Map<string, CleanupSong>();
  for (const item of [
    ...wishlist.items,
    ...program.items,
    ...plan.catalog.filter((song) => song.plan_only),
  ]) {
    songs.set(item.id, item);
  }
  return {
    items: [...songs.values()],
    programItems: program.items,
    rounds: program.rounds,
    categories: wishlist.metadata.categories,
    labels: wishlist.metadata.labels,
  };
}

export async function cleanupWishlistTestData(
  request: APIRequestContext,
): Promise<void> {
  const listed = await listCleanupData(request);
  const items = listed.items;

  const medleyIds = new Set(
    items
      .filter(
        (item) =>
          item.medley_id &&
          ((item.medley_name && testMedleyNamePattern.test(item.medley_name)) ||
            testSongTitlePattern.test(item.title)),
      )
      .map((item) => item.medley_id as string),
  );
  const programMedleyIds = new Set(
    listed.programItems
      .filter(
        (item) =>
          item.medley_id &&
          ((item.medley_name && testMedleyNamePattern.test(item.medley_name)) ||
            testSongTitlePattern.test(item.title)),
      )
      .map((item) => item.medley_id as string),
  );
  await Promise.all(
    [...medleyIds]
      .filter((medleyId) => !programMedleyIds.has(medleyId))
      .map(async (medleyId) => {
        const disband = await request.post("/api/wishlist_disband_medley", {
          form: { medley_id: medleyId },
        });
        if (!disband.ok()) {
          throw new Error(
            `Could not disband test medley ${medleyId}: ${await disband.text()}`,
          );
        }
      }),
  );

  for (const item of items.filter(({ title }) =>
    testSongTitlePattern.test(title),
  )) {
    if ("plan_only" in item && item.plan_only) {
      const disposed = await request.post("/api/plan_dispose_item", {
        form: { item_id: item.id, delete_song: true },
      });
      if (!disposed.ok()) {
        throw new Error(
          `Could not dispose leftover plan song "${item.title}": ${await disposed.text()}`,
        );
      }
      continue;
    }
    const deleted = await request.post("/api/wishlist_delete", {
      form: { item_id: item.id },
    });
    if (!deleted.ok()) {
      throw new Error(
        `Could not delete leftover test song "${item.title}": ${await deleted.text()}`,
      );
    }
  }

  const testCategories = listed.categories.filter(({ name }) =>
    testCategoryNamePattern.test(name),
  );
  const testCategoryIds = new Set(testCategories.map(({ id }) => id));
  for (const round of listed.rounds.filter(
    (round) => round.category_id && testCategoryIds.has(round.category_id),
  )) {
    const deleted = await request.post("/api/program_delete_round", {
      form: { round_id: round.id },
    });
    if (!deleted.ok()) {
      throw new Error(
        `Could not delete leftover test round ${round.id}: ${await deleted.text()}`,
      );
    }
  }
  for (const category of testCategories) {
    const deleted = await request.post("/api/admin_delete_song_category", {
      form: { id: category.id },
    });
    if (!deleted.ok()) {
      throw new Error(
        `Could not delete test category "${category.name}": ${await deleted.text()}`,
      );
    }
  }
  for (const label of listed.labels.filter(({ name }) =>
    testLabelNamePattern.test(name),
  )) {
    const deleted = await request.post("/api/admin_delete_song_label", {
      form: { id: label.id },
    });
    if (!deleted.ok()) {
      throw new Error(
        `Could not delete test label "${label.name}": ${await deleted.text()}`,
      );
    }
  }
}
