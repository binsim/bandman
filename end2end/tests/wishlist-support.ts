import {
  expect,
  test,
  type APIRequestContext,
  type Browser,
  type Page,
} from "@playwright/test";
import { ADMIN_FILE, gotoHydrated } from "./helpers";
import { stubSongLookup } from "./song-lookup-stub";
import {
  baseURL,
  createSong,
  testRunId,
  wishlistRoles,
  type CreatedSong,
  type WishlistRole,
} from "./wishlist-fixtures";
import { readAddSongFields, type AddSongFields } from "./wishlist/ui";

export type WishlistSuiteName =
  "board" | "detail" | "medley" | "medleys" | "layout";

export type WishlistFixtures = {
  categoryId: string;
  categoryName: string;
  labelIds: string[];
  labelNames: string[];
  heavyCross?: CreatedSong;
};

type SongResponse = { id?: string };

type WishlistList = {
  items: { id: string }[];
  metadata: {
    categories: { id: string; name: string }[];
    labels: { id: string; name: string }[];
  };
};

export type WishlistRoleTools = {
  role: WishlistRole;
  songs: CreatedSong[];
  fields: AddSongFields;
  fixtures: () => WishlistFixtures;
  heavyCross: () => CreatedSong;
  createSong: (
    request: APIRequestContext,
    songInfo: {
      title: string;
      artist?: string;
      link?: string;
      tempo?: string;
      musical_key?: string;
    },
  ) => Promise<CreatedSong>;
  openCreatedSongDetail: (page: Page, title: string) => Promise<CreatedSong>;
};

function storageStateFor(role: WishlistRole): string {
  const match = wishlistRoles.find(([name]) => name === role);
  if (!match) throw new Error(`Unknown wishlist role ${role}`);
  return match[1];
}

function categoryNameFor(suite: WishlistSuiteName, role: WishlistRole): string {
  return `Party ${suite} ${role} ${testRunId}`;
}

function labelNamesFor(suite: WishlistSuiteName, role: WishlistRole): string[] {
  return [
    `Short ${suite} ${role} ${testRunId}`,
    `Zed ${suite} ${role} ${testRunId}`,
  ];
}

async function wishlistList(request: APIRequestContext): Promise<WishlistList> {
  const response = await request.post("/api/wishlist_list");
  if (!response.ok()) {
    throw new Error(`Could not list wishlist: ${await response.text()}`);
  }
  return (await response.json()) as WishlistList;
}

async function deleteMetadata(
  request: APIRequestContext,
  endpoint: "/api/admin_delete_song_category" | "/api/admin_delete_song_label",
  id: string,
  label: string,
): Promise<void> {
  const response = await request.post(endpoint, { form: { id } });
  if (!response.ok()) {
    throw new Error(`Could not delete ${label}: ${await response.text()}`);
  }
}

export async function createWishlistFixtures(
  browser: Browser,
  suite: WishlistSuiteName,
  role: WishlistRole,
  options: { heavyCross: boolean },
): Promise<WishlistFixtures> {
  const categoryName = categoryNameFor(suite, role);
  const labelNames = labelNamesFor(suite, role);
  const categoryPattern = new RegExp(`^Party ${suite} ${role} \\d{13}$`);
  const labelPattern = new RegExp(`^(?:Short|Zed) ${suite} ${role} \\d{13}$`);

  const adminContext = await browser.newContext({
    baseURL,
    storageState: ADMIN_FILE,
  });
  let categoryId = "";
  const labelIds: string[] = [];
  try {
    const stale = await wishlistList(adminContext.request);
    for (const category of stale.metadata.categories.filter(({ name }) =>
      categoryPattern.test(name),
    )) {
      await deleteMetadata(
        adminContext.request,
        "/api/admin_delete_song_category",
        category.id,
        `test category ${category.name}`,
      );
    }
    for (const label of stale.metadata.labels.filter(({ name }) =>
      labelPattern.test(name),
    )) {
      await deleteMetadata(
        adminContext.request,
        "/api/admin_delete_song_label",
        label.id,
        `test label ${label.name}`,
      );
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

  let heavyCross: CreatedSong | undefined;
  if (options.heavyCross) {
    const roleContext = await browser.newContext({
      baseURL,
      storageState: storageStateFor(role),
    });
    try {
      heavyCross = await createSong(
        roleContext.request,
        {
          title: `Heavy Cross ${suite} ${role} ${testRunId}`,
          artist: "Gossip",
          link: "https://www.youtube.com/watch?v=tjc36rR4Mq0",
          tempo: "120",
          musical_key: "C major",
        },
        role,
      );
    } finally {
      await roleContext.close();
    }
  }

  return { categoryId, categoryName, labelIds, labelNames, heavyCross };
}

export function watchCreatedSongs(
  page: Page,
  createdResponses: Promise<SongResponse>[],
): void {
  page.on("response", (response) => {
    const path = new URL(response.url()).pathname;
    if (path !== "/api/wishlist_create_with_metadata") {
      return;
    }
    if (response.ok()) {
      createdResponses.push(response.json() as Promise<SongResponse>);
    }
  });
}

export async function deleteWishlistFixtures(
  browser: Browser,
  fixtures: WishlistFixtures | undefined,
  songs: CreatedSong[],
  createdResponses: Promise<SongResponse>[],
): Promise<void> {
  const songIds = new Set(songs.map((song) => song.id));
  for (const song of await Promise.all(createdResponses)) {
    if (!song.id) {
      throw new Error("Created song response did not contain an id");
    }
    songIds.add(song.id);
  }

  const adminContext = await browser.newContext({
    baseURL,
    storageState: ADMIN_FILE,
  });
  try {
    const [wishlist, programResponse] = await Promise.all([
      wishlistList(adminContext.request),
      adminContext.request.post("/api/program_list"),
    ]);
    if (!programResponse.ok()) {
      throw new Error(
        `Could not list program: ${await programResponse.text()}`,
      );
    }
    const program = (await programResponse.json()) as {
      items: { id: string }[];
    };
    const existingSongIds = new Set([
      ...wishlist.items.map((item) => item.id),
      ...program.items.map((item) => item.id),
    ]);
    for (const id of songIds) {
      if (!existingSongIds.has(id)) continue;
      const response = await adminContext.request.post("/api/wishlist_delete", {
        form: { item_id: id },
      });
      if (!response.ok()) {
        throw new Error(
          `Could not delete test song ${id}: ${await response.text()}`,
        );
      }
    }

    for (const id of fixtures?.labelIds ?? []) {
      await deleteMetadata(
        adminContext.request,
        "/api/admin_delete_song_label",
        id,
        `test label ${id}`,
      );
    }
    if (fixtures?.categoryId) {
      await deleteMetadata(
        adminContext.request,
        "/api/admin_delete_song_category",
        fixtures.categoryId,
        `test category ${fixtures.categoryId}`,
      );
    }
  } finally {
    await adminContext.close();
  }
}

export function testWishlistRoles(
  suite: WishlistSuiteName,
  options: { heavyCross: boolean },
  defineTests: (tools: WishlistRoleTools) => void,
): void {
  const title =
    suite === "detail"
      ? "Detail song"
      : suite === "medleys"
        ? "Detail medley"
        : `Wishlist ${suite}`;
  test.describe(title, () => {
    for (const [role, storageState] of wishlistRoles) {
      test.describe(`${role} user logged in`, () => {
        test.describe.configure({ mode: "serial" });
        test.use({ storageState });

        const songs: CreatedSong[] = [];
        const createdResponses: Promise<SongResponse>[] = [];
        const fields = {} as AddSongFields;
        let fixtures: WishlistFixtures | undefined;

        const createTrackedSong: WishlistRoleTools["createSong"] = async (
          request,
          songInfo,
        ) => {
          const song = await createSong(request, songInfo, role);
          songs.push(song);
          return song;
        };

        const tools: WishlistRoleTools = {
          role,
          songs,
          fields,
          fixtures: () => {
            if (!fixtures) throw new Error("Wishlist fixtures are not ready");
            return fixtures;
          },
          heavyCross: () => {
            const song = fixtures?.heavyCross;
            if (!song) {
              throw new Error(
                `Missing Heavy Cross fixture for ${suite} ${role}`,
              );
            }
            return song;
          },
          createSong: createTrackedSong,
          openCreatedSongDetail: async (page, title) => {
            const song = await createTrackedSong(page.request, { title });
            await gotoHydrated(page, `/song/${song.id}`);
            await expect(
              page.getByTestId("wishlist-song-detail"),
            ).toBeVisible();
            return song;
          },
        };

        test.beforeAll(async ({ browser }) => {
          fixtures = await createWishlistFixtures(
            browser,
            suite,
            role,
            options,
          );
          if (fixtures.heavyCross) songs.push(fixtures.heavyCross);
        });

        test.afterAll(async ({ browser }) => {
          await deleteWishlistFixtures(
            browser,
            fixtures,
            songs,
            createdResponses,
          );
        });

        test.beforeEach(async ({ page }) => {
          watchCreatedSongs(page, createdResponses);
          await stubSongLookup(page);
          await gotoHydrated(page, "/wishlist");
          if (suite === "board") {
            Object.assign(fields, readAddSongFields(page));
          }
        });

        defineTests(tools);
      });
    }
  });
}
