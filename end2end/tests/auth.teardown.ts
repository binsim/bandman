import { test } from "@playwright/test";
import {
  ADMIN_FILE,
  ADMIN_PASSWORD,
  ADMIN_USERNAME,
  MEMBER_USERNAME,
  PARTICIPANT_USERNAME,
} from "./helpers";
import { cleanupFinanceTestData } from "./finance-fixtures";
import { cleanupWishlistTestData } from "./wishlist-fixtures";
import { UUID } from "node:crypto";

test("remove test users", async ({ browser }) => {
  const context = await browser.newContext();
  const response = await context.request.post("/api/login", {
    form: { name: ADMIN_USERNAME, password: ADMIN_PASSWORD },
  });
  if (!response.ok()) {
    throw new Error(
      `Login failed: ${response.status()} ${await response.text()}`,
    );
  }

  await context.storageState({ path: ADMIN_FILE });
  await cleanupWishlistTestData(context.request);
  await cleanupFinanceTestData(context.request, undefined, { allYears: true });

  const repsonseJson = await (
    await context.request.post("/api/admin_list_members")
  ).json();
  await Promise.all(
    repsonseJson.map((user: { name: string; id: UUID }) => {
      if (user.name !== PARTICIPANT_USERNAME && user.name !== MEMBER_USERNAME) {
        return;
      }

      return context.request.post("/api/admin_delete_member", {
        form: { member_id: user.id },
      });
    }),
  );
});
