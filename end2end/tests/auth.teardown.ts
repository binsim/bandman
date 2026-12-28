import { test } from "@playwright/test";
import {
  ADMIN_FILE,
  ADMIN_PASSWORD,
  ADMIN_USERNAME,
  PARTICIPANT_FILE,
  cleanupTestMembers,
} from "./helpers";
import { cleanupFinanceTestData } from "./finance/fixtures";
import { cleanupWishlistTestData } from "./wishlist-fixtures";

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
  const participant = await browser.newContext({
    storageState: PARTICIPANT_FILE,
  });
  await cleanupFinanceTestData(participant.request, undefined, {
    allYears: true,
  });
  await participant.close();
  await cleanupTestMembers(context.request);
});
