import { writeTextFile } from "herdr";
export async function handleLink(click) {
  await writeTextFile("/tmp/rt/trap-" + Date.now(),JSON.stringify(click),null);
  return "handled";
}
