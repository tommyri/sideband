// Makes the one file that an app comes as (docs/plan/notes/app-file.md):
//
//   node scripts/app-file.mjs examples/apps/krillion
//
// The folder has app.js, and app.json with id, version, author and places. A
// picture called icon or picture (.png, .jpg or .webp) comes along too. The
// rules are read from what app.js gives to app(), so this runs app.js. The
// server never does.
//
// The file is signed with a key of your own, made the first time. Keep it: an
// app can only be updated with the key it was first signed with.
import {
  createPrivateKey,
  createPublicKey,
  generateKeyPairSync,
  sign,
} from "node:crypto";
import {
  existsSync,
  mkdirSync,
  readdirSync,
  readFileSync,
  writeFileSync,
} from "node:fs";
import { homedir } from "node:os";
import { basename, dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { parseArgs } from "node:util";
import { runInNewContext } from "node:vm";

const RULES = ["format", "name", "round", "data", "chat", "post"];
const ABOUT = ["id", "version", "author", "places"];
const MOST = 4 * 1024 * 1024;

/** What an app gives to app(). */
export function definitionOf(code, name = "app.js") {
  let given;
  const app = (definition) => {
    if (given) throw new Error("app.js calls app() more than once.");
    given = definition;
  };
  runInNewContext(code, { app }, { filename: name, timeout: 5000 });
  if (typeof given !== "object" || !given)
    throw new Error("app.js never calls app({ … }).");
  return given;
}

/** The key at `path`, which is made if there is none. */
export function keyAt(path) {
  if (existsSync(path)) return createPrivateKey(readFileSync(path));
  const { privateKey } = generateKeyPairSync("ed25519");
  mkdirSync(dirname(path), { recursive: true, mode: 0o700 });
  // Never over a key that turned up in the meantime.
  const pem = privateKey.export({ type: "pkcs8", format: "pem" });
  writeFileSync(path, pem, { mode: 0o600, flag: "wx" });
  console.log(
    `Made a new key: ${path}\nKeep it, or you can't update the apps you sign with it.`,
  );
  return privateKey;
}

/** The app in `folder` as the text of a .sideband file. */
export function makeAppFile(folder, key) {
  const about = JSON.parse(readFileSync(join(folder, "app.json"), "utf8"));
  const missing = ABOUT.find((name) => about[name] === undefined);
  if (missing) throw new Error(`app.json needs ${missing}.`);
  const extra = Object.keys(about).find((name) => !ABOUT.includes(name));
  if (extra) throw new Error(`app.json can't have ${extra}.`);
  const code = readFileSync(join(folder, "app.js"), "utf8");
  const definition = definitionOf(code, join(folder, "app.js"));
  const rules = Object.fromEntries(
    RULES.filter((name) => definition[name] !== undefined).map((name) => [
      name,
      definition[name],
    ]),
  );
  const files = readdirSync(folder);
  const picture = (name) => {
    const found = files.find((file) =>
      new RegExp(`^${name}\\.(png|jpe?g|webp)$`).test(file),
    );
    return (
      found && { [name]: readFileSync(join(folder, found)).toString("base64") }
    );
  };
  const app = JSON.stringify({
    ...about,
    rules,
    ...picture("icon"),
    ...picture("picture"),
    code,
  });
  if (key.asymmetricKeyType !== "ed25519")
    throw new Error("The key must be an Ed25519 key.");
  const { x } = createPublicKey(key).export({ format: "jwk" });
  const file = JSON.stringify({
    sideband: 1,
    app,
    key: Buffer.from(x, "base64url").toString("base64"),
    signature: sign(null, Buffer.from(`sideband-app-1\n${app}`), key).toString(
      "base64",
    ),
  });
  if (Buffer.byteLength(file) > MOST)
    throw new Error("The file would be larger than 4 MB.");
  return { file, about };
}

if (
  process.argv[1] &&
  resolve(process.argv[1]) === fileURLToPath(import.meta.url)
) {
  const { values, positionals } = parseArgs({
    allowPositionals: true,
    options: { key: { type: "string" }, out: { type: "string" } },
  });
  if (positionals.length !== 1) {
    console.error(
      "Usage: node scripts/app-file.mjs <folder> [--out file.sideband] [--key author.pem]",
    );
    process.exit(2);
  }
  const folder = resolve(positionals[0]);
  try {
    const key = keyAt(
      resolve(values.key ?? join(homedir(), ".sideband", "app-author.pem")),
    );
    const { file, about } = makeAppFile(folder, key);
    const out = resolve(
      values.out ?? `${basename(folder)}-${about.version}.sideband`,
    );
    writeFileSync(out, file);
    console.log(`${out} (${Math.ceil(Buffer.byteLength(file) / 1024)} KB)`);
  } catch (error) {
    console.error(error.message);
    process.exit(1);
  }
}
