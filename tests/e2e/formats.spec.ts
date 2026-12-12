import { expect, test } from "@playwright/test";

test("reads text and Markdown while isolating a bad file in the same batch", async ({
  page,
}) => {
  const remote: string[] = [];
  page.on("request", (request) => {
    if (request.url().includes("example.invalid")) remote.push(request.url());
  });
  await page.goto("/");
  const chooser = page.waitForEvent("filechooser");
  await page
    .getByRole("button", { name: "Open file (Ctrl+O)", exact: true })
    .click();
  await (
    await chooser
  ).setFiles([
    {
      name: "notes-日本語.txt",
      mimeType: "text/plain",
      buffer: Buffer.from("First line\n[needle]\n[needle]"),
    },
    {
      name: "unsupported.exe",
      mimeType: "application/octet-stream",
      buffer: Buffer.from("sample"),
    },
    {
      name: "readme.md",
      mimeType: "text/markdown",
      buffer: Buffer.from(
        "# Markdown preview\n\n![Outside](https://example.invalid/photo.png)\n\n<script>window.markdownExecuted = true</script>",
      ),
    },
  ]);
  await expect(
    page.getByRole("heading", { name: "Markdown preview" }),
  ).toBeVisible();
  await expect(page.getByText("[Image: Outside]")).toBeVisible();
  await expect(
    page.getByText(/unsupported\.exe: Unsupported file type/),
  ).toBeVisible();
  expect(
    await page.evaluate(
      () =>
        (window as Window & { markdownExecuted?: boolean }).markdownExecuted,
    ),
  ).toBeUndefined();
  expect(remote).toEqual([]);
  await page.getByRole("tab", { name: /notes-日本語/ }).click();
  await page.keyboard.press("Control+f");
  await page
    .getByRole("textbox", { name: "Find in text", exact: true })
    .fill("[needle]");
  await expect(page.getByText("1 / 2")).toBeVisible();
  await page.keyboard.press("Enter");
  await expect(page.getByText("2 / 2")).toBeVisible();
  await page.getByRole("button", { name: "Wrap text" }).click();
  await expect(page.getByRole("button", { name: "Wrap text" })).toHaveAttribute(
    "aria-pressed",
    "false",
  );
});

test("opens an image and offers image-specific zoom and rotation", async ({
  page,
}) => {
  await page.goto("/");
  const chooser = page.waitForEvent("filechooser");
  await page
    .getByRole("button", { name: "Open file (Ctrl+O)", exact: true })
    .click();
  await (
    await chooser
  ).setFiles({
    name: "sample.gif",
    mimeType: "image/gif",
    buffer: Buffer.from(
      "R0lGODlhAQABAAAAACH5BAEKAAEALAAAAAABAAEAAAICTAEAOw==",
      "base64",
    ),
  });
  const image = page.getByRole("img", { name: "sample.gif", exact: true });
  await expect(image).toBeVisible();
  await expect
    .poll(() =>
      image.evaluate((element: HTMLImageElement) => element.naturalWidth),
    )
    .toBe(1);
  await page
    .getByRole("button", { name: "Rotate clockwise", exact: true })
    .click();
  await expect(image).toHaveAttribute("style", /rotate\(90deg\)/);
  await page.getByRole("button", { name: "Zoom in", exact: true }).click();
  await expect(page.getByText("125%")).toBeVisible();
});
