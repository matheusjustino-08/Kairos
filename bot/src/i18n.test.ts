import test from "node:test";
import assert from "node:assert/strict";
import { collectAllKeys, resolveLocale, t } from "./i18n.js";

test("all bot locales have exact key parity with en", () => {
  const enKeys = collectAllKeys("en");
  const ptKeys = collectAllKeys("pt-BR");
  const esKeys = collectAllKeys("es");

  assert.ok(enKeys.length > 50, "expected full trilingual key catalog");
  assert.deepEqual(ptKeys, enKeys, "pt-BR keys must match en keys exactly");
  assert.deepEqual(esKeys, enKeys, "es keys must match en keys exactly");
});

test("resolveLocale maps Discord locale strings cleanly with en fallback", () => {
  assert.equal(resolveLocale("pt-BR"), "pt-BR");
  assert.equal(resolveLocale("pt-PT"), "pt-BR");
  assert.equal(resolveLocale("es-ES"), "es");
  assert.equal(resolveLocale("es-419"), "es");
  assert.equal(resolveLocale("en-US"), "en");
  assert.equal(resolveLocale("ja"), "en");
  assert.equal(resolveLocale(undefined), "en");
});

test("t falls back to en and formats placeholders without leaving raw tokens", () => {
  const msg = t("pt-BR", "commands.ranking.row", {
    rank: 1,
    elo: 1420,
    name: "KuroPro",
    wins: 12,
    losses: 2,
    winrate: 86,
  });
  assert.match(msg, /#1.*1420 ELO.*KuroPro/);
  assert.equal(/\{[a-zA-Z0-9_]+\}/.test(msg), false);

  const fallback = t("es", "nonexistent.key.example");
  assert.equal(fallback, "nonexistent.key.example");
});
