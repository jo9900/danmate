// The parts of the go-live page that talk to Bilibili about the room: the cover, the face check
// before a start, and how dialogs close. `window.bilibili` holds what the stand-in answers.
import { execFileSync } from "node:child_process";
import { writeFileSync } from "node:fs";
import { resolve } from "node:path";
import { setTimeout as sleep } from "node:timers/promises";

const LONGER_THAN_ONE_CHECK_MS = 7000;

function drawPictures(folder) {
  const draw = (name, ...input) => {
    const path = resolve(folder, name);
    execFileSync("ffmpeg", ["-v", "error", "-y", ...input, "-frames:v", "1", path]);
    return path;
  };
  const wide = draw(
    "cover-wide.png",
    "-f", "lavfi", "-i", "color=red:s=800x900", "-f", "lavfi", "-i", "color=blue:s=800x900", "-filter_complex", "hstack",
  );
  const small = draw("cover-small.png", "-f", "lavfi", "-i", "color=green:s=200x150");
  const broken = resolve(folder, "cover-broken.jpg");
  writeFileSync(broken, "not a picture");
  return { wide, small, broken };
}

/** Size, weight and colors of the picture the app sent last. */
function lastUpload(page) {
  return page.evaluate(async () => {
    const sent = window.bilibili.uploads.at(-1);
    const picture = new Image();
    picture.src = `data:image/jpeg;base64,${sent}`;
    await picture.decode();
    const canvas = document.createElement("canvas");
    canvas.width = picture.naturalWidth;
    canvas.height = picture.naturalHeight;
    const context = canvas.getContext("2d");
    context.drawImage(picture, 0, 0);
    const { data } = context.getImageData(0, 10, canvas.width, 1);
    let red = 0;
    for (let x = 0; x < canvas.width; x += 1) red += data[x * 4] > data[x * 4 + 2] ? 1 : 0;
    return { width: canvas.width, height: canvas.height, bytes: atob(sent).length, redPercent: Math.round((red / canvas.width) * 100) };
  });
}

export async function checkRoom({ page, out, button, shot, expect }) {
  const answer = (change) => page.evaluate((values) => Object.assign(window.bilibili, values), change);
  const count = (name) => page.evaluate((key) => window.bilibili[key].length ?? window.bilibili[key], name);
  const dialog = page.locator("dialog[open]");
  const shows = (text) => page.getByText(text, { exact: true }).waitFor().then(() => true, () => false);
  const pictures = drawPictures(out);

  const refresh = button("刷新状态");
  expect("cover: says when the lookup fails", await shows("没有查到现在的封面，不影响更换。"));
  await answer({ cover: { url: "", review: "unknown" } });
  await refresh.click();
  expect("cover: says when there is none", await shows("还没有封面"));
  const url = await page.evaluate(() => document.querySelector("nav img, aside img, img").src);
  await answer({ cover: { url, review: "reviewing" } });
  await refresh.click();
  expect("cover: under review", await shows("B 站审核中"));
  await shot("cover-reviewing");
  await answer({ cover: { url, review: "rejected", reason: "画面模糊", startBlocked: "请先更换封面" } });
  await refresh.click();
  expect(
    "cover: rejected, with the reason",
    (await shows("审核没有通过：画面模糊")) && (await shows("B 站提示现在还不能开播：请先更换封面")),
  );
  await shot("cover-rejected");

  await button("更换封面").click();
  const file = dialog.locator("input[type=file]");
  await file.setInputFiles(pictures.broken);
  expect("cover: refuses a broken file", await shows("这张图片打不开。请换一张 JPG、PNG 或 WebP 图片。"));
  await file.setInputFiles(pictures.small);
  expect("cover: warns about a small picture", await shows("选中的部分不够大，封面可能会模糊。可以缩小一点，或者换一张更大的图片。"));
  await file.setInputFiles(pictures.wide);
  await page.getByText("选中的部分不够大", { exact: false }).waitFor({ state: "detached" });
  await shot("cover-crop");

  await answer({ coverFailure: { code: "unexpected", message: "refused", detail: "封面不符合要求" } });
  await button("上传并设为封面").click();
  expect("cover: a failed upload is explained", (await shows("封面没有换成")) && (await shows("封面不符合要求")));
  await sleep(2000);
  expect("cover: a failed upload is not repeated", (await count("uploads")) === 1 && (await dialog.count()) === 1);
  const centered = await lastUpload(page);
  await shot("cover-upload-failed");

  const crop = page.getByRole("group", { name: /^封面裁剪范围/ });
  const box = await crop.boundingBox();
  const [x, y] = [box.x + box.width / 2, box.y + box.height / 2];
  await page.mouse.move(x, y);
  await page.mouse.down();
  await page.mouse.move(x + box.width / 8, y, { steps: 4 });
  // Let go beside the dialog: that must not count as a click that closes it.
  await page.mouse.move(5, 5, { steps: 4 });
  await page.mouse.move(x + box.width / 8, y, { steps: 4 });
  await page.mouse.move(x + box.width / 8, 5, { steps: 4 });
  await page.mouse.up();
  expect("cover: dragging out of the dialog keeps it open", (await dialog.count()) === 1);
  await answer({ coverFailure: null, cover: { url, review: "reviewing" }, coverDelayMs: 2000 });
  await button("上传并设为封面").click();
  await button("正在上传…").waitFor();
  await page.keyboard.press("Escape");
  await page.mouse.click(5, 5);
  expect("cover: stays open while uploading", (await dialog.count()) === 1);
  await dialog.waitFor({ state: "detached" });
  expect("cover: under review after the upload", await shows("B 站审核中"));
  const moved = await lastUpload(page);
  const isRightSize = ({ width, height, bytes }) => width === 720 && height === 540 && bytes <= 256 * 1024;
  expect(
    "cover: the chosen part is sent",
    isRightSize(centered) && isRightSize(moved) && Math.abs(centered.redPercent - 50) < 3 && Math.abs(moved.redPercent - 62) < 4,
    { centered, moved, uploads: await count("uploads") },
  );
  await answer({ cover: { url, review: "passed" } });
  await refresh.click();
  expect("cover: passed", (await shows("已通过审核")) && (await refresh.count()) === 0);

  const dialogs = [["画面", "添加来源"], ["声音", "添加声音"], [null, "管理场景"], [null, "更换封面"]];
  for (const [tab, opener] of dialogs) {
    if (tab) await page.getByRole("tab", { name: tab, exact: true }).click();
    const closed = [];
    for (const close of [() => page.keyboard.press("Escape"), () => page.mouse.click(5, 5), () => button("关闭").click()]) {
      await button(opener).click();
      await dialog.waitFor();
      await close();
      await sleep(300);
      closed.push((await page.locator("dialog").count()) === 0);
    }
    expect(`dialog of ${opener}: Escape, a click beside it and the button close it`, closed.every(Boolean), closed);
  }

  await answer({ startFailure: { code: "needFaceAuth", message: "face", detail: "https://example.invalid/face" } });
  await button("开始直播").click();
  expect("face check: waits for the result", await shows("正在等待验证结果，通过后会自动开播。"));
  await page.getByRole("img", { name: "人脸验证二维码" }).waitFor();
  await shot("face-check");
  await button("重试开播").click();
  await sleep(1000);
  expect("face check: starting again too early asks once and keeps waiting", (await count("starts")) === 2 && (await button("取消开播").count()) === 1);
  await button("取消开播").click();
  await answer({ isFaceChecked: true, startFailure: null });
  await sleep(LONGER_THAN_ONE_CHECK_MS);
  expect("face check: cancelled means no start later", (await count("starts")) === 2 && (await button("取消开播").count()) === 0);
  await answer({ isFaceChecked: false, startFailure: { code: "needFaceAuth", message: "face", detail: "https://example.invalid/face" } });
}

/** Goes live like someone whose face check is confirmed a moment later. */
export async function startAfterFaceCheck({ page, button }) {
  await button("开始直播").click();
  await button("取消开播").waitFor();
  await page.evaluate(() => Object.assign(window.bilibili, { isFaceChecked: true, startFailure: null }));
}
