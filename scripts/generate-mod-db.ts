/**
 * Regenerates `data/mod-db.json` from the community RePoE data export.
 *
 *   node scripts/generate-mod-db.ts            # use cached downloads if present
 *   node scripts/generate-mod-db.ts --refresh  # re-download first
 *
 * The output is committed so that builds never depend on the network.
 */
import { mkdir, readFile, stat, writeFile } from 'node:fs/promises';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

import { buildModDb, type RawBaseItem, type RawMod } from './lib/mod-db.ts';

const SOURCE = 'https://repoe-fork.github.io';
const ROOT = join(dirname(fileURLToPath(import.meta.url)), '..');
const CACHE_DIR = join(ROOT, '.cache', 'repoe');
const OUTPUT = join(ROOT, 'data', 'mod-db.json');

async function exists(path: string): Promise<boolean> {
  try {
    await stat(path);
    return true;
  } catch {
    return false;
  }
}

async function load<T>(file: string, refresh: boolean): Promise<T> {
  const cached = join(CACHE_DIR, file);

  if (refresh || !(await exists(cached))) {
    const url = `${SOURCE}/${file}`;
    console.log(`Downloading ${url}`);
    const response = await fetch(url);

    if (!response.ok) {
      throw new Error(`GET ${url} failed: ${String(response.status)} ${response.statusText}`);
    }

    await mkdir(CACHE_DIR, { recursive: true });
    await writeFile(cached, Buffer.from(await response.arrayBuffer()));
  }

  return JSON.parse(await readFile(cached, 'utf8')) as T;
}

async function main(): Promise<void> {
  const refresh = process.argv.includes('--refresh');
  const mods = await load<Record<string, RawMod>>('mods.min.json', refresh);
  const baseItems = await load<Record<string, RawBaseItem>>('base_items.min.json', refresh);

  const db = buildModDb(mods, baseItems, SOURCE);
  await mkdir(dirname(OUTPUT), { recursive: true });
  await writeFile(OUTPUT, `${JSON.stringify(db, null, 2)}\n`);

  for (const base of db.bases) {
    const tiers = base.families.reduce((sum, family) => sum + family.tiers.length, 0);
    console.log(`${base.name}: ${String(base.families.length)} modifiers, ${String(tiers)} tiers`);
  }

  console.log(`Wrote ${OUTPUT}`);
}

await main();
