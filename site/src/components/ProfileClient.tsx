"use client";

import { useEffect, useMemo, useState } from "react";
import { withBasePath } from "@/lib/basePath";
import {
  deleteCloudModpack,
  fetchProfileBundle,
  getSavedSession,
  updatePlayerProfile,
  type CloudModpackItem,
  type KairosAuthUser,
  type MatchHistoryItem,
  type PlayerProfileData,
  type PlayerStatsData,
} from "@/lib/supabaseAuth";
import { getDictionary } from "@/locales";
import type { SiteLocale } from "@/locales/types";
import { AuthModal } from "./AuthModal";
import { SiteFooter } from "./SiteFooter";
import { SiteHeader } from "./SiteHeader";

interface ProfileClientProps {
  initialLocale: SiteLocale;
  localizedRoutePrefix?: boolean;
}

const FIGHTERS = ["kuro", "kaze", "tetsuo", "vex"] as const;

export function ProfileClient({
  initialLocale,
  localizedRoutePrefix = false,
}: ProfileClientProps) {
  const [locale, setLocale] = useState<SiteLocale>(initialLocale);
  const [user, setUser] = useState<KairosAuthUser | null>(null);
  const [authOpen, setAuthOpen] = useState(false);

  const [profile, setProfile] = useState<PlayerProfileData | null>(null);
  const [stats, setStats] = useState<PlayerStatsData>({
    wins: 0,
    losses: 0,
    tournaments_won: 0,
    elo_rating: 1200,
  });
  const [matches, setMatches] = useState<MatchHistoryItem[]>([]);
  const [modpacks, setModpacks] = useState<CloudModpackItem[]>([]);
  const [editing, setEditing] = useState(false);

  const [editName, setEditName] = useState("");
  const [editBadge, setEditBadge] = useState("");
  const [editFighter, setEditFighter] = useState("kuro");
  const [editLang, setEditLang] = useState("en");
  const [saving, setSaving] = useState(false);
  const [saveNotice, setSaveNotice] = useState<string | null>(null);
  const [copiedPackId, setCopiedPackId] = useState<string | null>(null);

  const dict = useMemo(() => getDictionary(locale), [locale]);
  const pf = dict.profilePage;
  const homeHref = withBasePath(locale === "en" ? "/" : `/${locale}/`);

  const loadForUser = async (current: KairosAuthUser) => {
    const bundle = await fetchProfileBundle(current);
    setProfile(bundle.profile);
    setStats(bundle.stats);
    setMatches(bundle.matches);
    setModpacks(bundle.modpacks);
    setEditName(bundle.profile.display_name);
    setEditBadge(bundle.profile.avatar_badge);
    setEditFighter(bundle.profile.favorite_fighter);
    setEditLang(bundle.profile.preferred_lang);
  };

  useEffect(() => {
    const saved = getSavedSession();
    setUser(saved);
    if (saved) {
      void loadForUser(saved);
    }
  }, []);

  const handleSaveProfile = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!user) return;
    setSaving(true);
    setSaveNotice(null);
    try {
      const updatedUser = await updatePlayerProfile(user, {
        display_name: editName,
        avatar_badge: editBadge,
        favorite_fighter: editFighter,
        preferred_lang: editLang,
      });
      setUser(updatedUser);
      setProfile((prev) =>
        prev
          ? {
              ...prev,
              display_name: updatedUser.displayName,
              avatar_badge: updatedUser.avatarBadge || "CHALLENGER",
              favorite_fighter: updatedUser.favoriteFighter,
              preferred_lang: updatedUser.preferredLang || locale,
            }
          : null
      );
      setEditing(false);
      setSaveNotice(pf.savedNote);
    } finally {
      setSaving(false);
    }
  };

  const handleCopyModpack = async (item: CloudModpackItem) => {
    try {
      await navigator.clipboard.writeText(`${item.profile_name}:${item.logic_blake3}`);
      setCopiedPackId(item.id);
      window.setTimeout(() => setCopiedPackId((cur) => (cur === item.id ? null : cur)), 1500);
    } catch {
      setCopiedPackId(null);
    }
  };

  const handleRemoveModpack = async (id: string) => {
    if (!user) return;
    try {
      await deleteCloudModpack(user, id);
      setModpacks((prev) => prev.filter((m) => m.id !== id));
    } catch {
      // keep state unchanged on failure
    }
  };

  const totalMatches = stats.wins + stats.losses;
  const winRate = totalMatches > 0 ? Math.round((stats.wins / totalMatches) * 100) : 0;
  const initial = (profile?.display_name || user?.displayName || "K").charAt(0).toUpperCase();

  return (
    <div className="min-h-screen bg-[#090A0C] text-[#F4F3EF]">
      <SiteHeader
        dict={dict}
        locale={locale}
        onLocaleChange={setLocale}
        localizedPrefix={localizedRoutePrefix}
      />

      <main className="mx-auto max-w-[1440px] border-x border-[#242832]">
        <section className="border-b border-[#242832] bg-[#111318] px-5 sm:px-10 py-12">
          <div className="flex flex-wrap items-center justify-between gap-4">
            <span className="font-mono text-[11px] uppercase tracking-[0.2em] text-[#FF4F17]">
              {pf.badge}
            </span>
            <a
              href={homeHref}
              className="font-mono text-xs uppercase tracking-[0.14em] text-[#8A919E] hover:text-[#FF4F17]"
            >
              ← {pf.backHome}
            </a>
          </div>
          <h1 className="mt-3 font-display text-[clamp(2.2rem,5vw,4.5rem)] uppercase leading-[0.92] text-[#F4F3EF]">
            {pf.heading}
          </h1>
          <p className="mt-3 max-w-2xl text-sm sm:text-base text-[#A8AFBC]">{pf.sub}</p>
        </section>

        {!user ? (
          <section className="px-5 sm:px-10 py-16">
            <div className="mx-auto max-w-xl border border-[#242832] bg-[#111318] p-8 text-center space-y-5">
              <h2 className="font-display text-3xl uppercase text-[#F4F3EF]">
                {pf.loggedOutTitle}
              </h2>
              <p className="text-sm leading-relaxed text-[#A8AFBC]">{pf.loggedOutBody}</p>
              <button
                type="button"
                onClick={() => setAuthOpen(true)}
                className="border border-[#FF4F17] bg-[#FF4F17] px-6 py-3 font-mono text-xs font-bold uppercase tracking-[0.14em] text-[#090A0C] hover:bg-[#F4F3EF] transition-colors cursor-pointer"
              >
                {pf.signInBtn}
              </button>
            </div>
          </section>
        ) : (
          <div className="divide-y divide-[#242832]">
            {user.provider === "offline" && (
              <div className="bg-[#111318] px-5 sm:px-10 py-3 font-mono text-xs text-[#F59E0B]">
                {pf.offlineModeNote}
              </div>
            )}

            {/* Player Card + Stats */}
            <section className="grid grid-cols-1 lg:grid-cols-12">
              <div className="min-w-0 lg:col-span-5 border-b lg:border-b-0 lg:border-r border-[#242832] p-5 sm:p-8 bg-[#090A0C]">
                <div className="flex items-center justify-between gap-3 mb-5">
                  <h2 className="font-display text-2xl uppercase text-[#F4F3EF]">
                    {pf.playerCardTitle}
                  </h2>
                  {!editing && (
                    <button
                      type="button"
                      onClick={() => setEditing(true)}
                      className="border border-[#242832] bg-[#111318] px-3 py-1.5 font-mono text-[10px] uppercase tracking-[0.12em] text-[#F4F3EF] hover:border-[#FF4F17] cursor-pointer"
                    >
                      {pf.editProfileBtn}
                    </button>
                  )}
                </div>

                {!editing ? (
                  <div className="space-y-4">
                    <div className="flex items-center gap-4">
                      <div className="flex h-16 w-16 shrink-0 items-center justify-center border border-[#FF4F17] bg-[#FF4F17]/15 font-display text-4xl text-[#FF4F17]">
                        {initial}
                      </div>
                      <div className="min-w-0">
                        <div className="font-display text-3xl uppercase text-[#F4F3EF] truncate">
                          {profile?.display_name || user.displayName}
                        </div>
                        <div className="font-mono text-xs text-[#8A919E] truncate">
                          @{profile?.username || user.username} ·{" "}
                          <span className="text-[#18D26E]">
                            {profile?.avatar_badge || "CHALLENGER"}
                          </span>
                        </div>
                      </div>
                    </div>

                    <div className="grid grid-cols-2 gap-3 border-t border-[#242832] pt-4 text-xs">
                      <div>
                        <div className="font-mono text-[10px] uppercase text-[#8A919E]">
                          {pf.favoriteFighterLabel}
                        </div>
                        <div className="mt-1 font-display text-xl uppercase text-[#F4F3EF]">
                          {profile?.favorite_fighter || user.favoriteFighter}
                        </div>
                      </div>
                      <div>
                        <div className="font-mono text-[10px] uppercase text-[#8A919E]">
                          {pf.preferredLangLabel}
                        </div>
                        <div className="mt-1 font-mono text-sm uppercase text-[#F4F3EF]">
                          {profile?.preferred_lang || locale}
                        </div>
                      </div>
                    </div>

                    {saveNotice && (
                      <div className="border border-[#18D26E] bg-[#18D26E]/10 px-3 py-2 text-xs text-[#18D26E]">
                        {saveNotice}
                      </div>
                    )}
                  </div>
                ) : (
                  <form onSubmit={handleSaveProfile} className="space-y-3">
                    <div>
                      <label className="mb-1 block font-mono text-[10px] uppercase text-[#8A919E]">
                        {pf.displayNameLabel}
                      </label>
                      <input
                        type="text"
                        required
                        maxLength={24}
                        value={editName}
                        onChange={(e) => setEditName(e.target.value)}
                        className="w-full border border-[#242832] bg-[#111318] px-3 py-2 text-sm text-[#F4F3EF]"
                      />
                    </div>
                    <div>
                      <label className="mb-1 block font-mono text-[10px] uppercase text-[#8A919E]">
                        {pf.avatarBadgeLabel}
                      </label>
                      <input
                        type="text"
                        maxLength={24}
                        value={editBadge}
                        onChange={(e) => setEditBadge(e.target.value)}
                        className="w-full border border-[#242832] bg-[#111318] px-3 py-2 text-sm text-[#F4F3EF]"
                      />
                    </div>
                    <div className="grid grid-cols-2 gap-3">
                      <div>
                        <label className="mb-1 block font-mono text-[10px] uppercase text-[#8A919E]">
                          {pf.favoriteFighterLabel}
                        </label>
                        <select
                          value={editFighter}
                          onChange={(e) => setEditFighter(e.target.value)}
                          className="w-full border border-[#242832] bg-[#111318] px-3 py-2 text-sm text-[#F4F3EF]"
                        >
                          {FIGHTERS.map((f) => (
                            <option key={f} value={f}>
                              {f.toUpperCase()}
                            </option>
                          ))}
                        </select>
                      </div>
                      <div>
                        <label className="mb-1 block font-mono text-[10px] uppercase text-[#8A919E]">
                          {pf.preferredLangLabel}
                        </label>
                        <select
                          value={editLang}
                          onChange={(e) => setEditLang(e.target.value)}
                          className="w-full border border-[#242832] bg-[#111318] px-3 py-2 text-sm text-[#F4F3EF]"
                        >
                          <option value="en">EN</option>
                          <option value="pt-BR">PT-BR</option>
                          <option value="es">ES</option>
                        </select>
                      </div>
                    </div>
                    <div className="flex gap-2 pt-2">
                      <button
                        type="submit"
                        disabled={saving}
                        className="flex-1 border border-[#FF4F17] bg-[#FF4F17] py-2 font-mono text-xs font-bold uppercase text-[#090A0C] cursor-pointer"
                      >
                        {saving ? pf.savingBtn : pf.saveProfileBtn}
                      </button>
                      <button
                        type="button"
                        onClick={() => setEditing(false)}
                        className="border border-[#242832] bg-[#111318] px-4 py-2 font-mono text-xs uppercase text-[#8A919E] cursor-pointer"
                      >
                        {pf.cancelEditBtn}
                      </button>
                    </div>
                  </form>
                )}
              </div>

              <div className="min-w-0 lg:col-span-7 p-5 sm:p-8 bg-[#0B0C0F]">
                <h2 className="font-display text-2xl uppercase text-[#F4F3EF] mb-5">
                  {pf.statsTitle}
                </h2>
                <div className="grid grid-cols-2 sm:grid-cols-5 gap-3">
                  {[
                    { label: pf.eloLabel, value: String(stats.elo_rating), accent: "#FF4F17" },
                    { label: pf.winsLabel, value: String(stats.wins), accent: "#18D26E" },
                    { label: pf.lossesLabel, value: String(stats.losses), accent: "#EF4444" },
                    { label: pf.winRateLabel, value: `${winRate}%`, accent: "#F4F3EF" },
                    {
                      label: pf.tournamentsLabel,
                      value: String(stats.tournaments_won),
                      accent: "#F59E0B",
                    },
                  ].map((card) => (
                    <div
                      key={card.label}
                      className="min-w-0 border border-[#242832] bg-[#111318] p-4"
                    >
                      <div className="font-mono text-[10px] uppercase text-[#8A919E] truncate">
                        {card.label}
                      </div>
                      <div
                        className="mt-2 font-display text-3xl sm:text-4xl leading-none tabular-nums"
                        style={{ color: card.accent }}
                      >
                        {card.value}
                      </div>
                    </div>
                  ))}
                </div>
              </div>
            </section>

            {/* Recent Match History & Cloud Modpacks */}
            <section className="grid grid-cols-1 lg:grid-cols-2 divide-y lg:divide-y-0 lg:divide-x divide-[#242832]">
              <div className="min-w-0 p-5 sm:p-8">
                <h2 className="font-display text-2xl uppercase text-[#F4F3EF] mb-4">
                  {pf.historyTitle}
                </h2>
                {matches.length === 0 ? (
                  <p className="border border-[#242832] bg-[#111318] p-5 text-xs text-[#8A919E]">
                    {pf.emptyHistory}
                  </p>
                ) : (
                  <div className="divide-y divide-[#242832] border border-[#242832] bg-[#111318]">
                    {matches.map((m) => {
                      const isP1 = m.p1_user_id === user.id;
                      const won =
                        (isP1 && m.winner_side === 0) || (!isP1 && m.winner_side === 1);
                      const opp = isP1 ? m.p2_name : m.p1_name;
                      const fighter = isP1 ? m.p1_fighter : m.p2_fighter;
                      const delta = isP1 ? m.elo_delta_p1 : -m.elo_delta_p1;
                      return (
                        <div
                          key={m.id}
                          className="flex flex-wrap items-center justify-between gap-2 px-4 py-3 text-xs"
                        >
                          <div className="min-w-0">
                            <span
                              className={`mr-2 font-mono text-[10px] font-bold uppercase ${
                                won ? "text-[#18D26E]" : "text-[#EF4444]"
                              }`}
                            >
                              {won ? pf.victoryLabel : pf.defeatLabel}
                            </span>
                            <span className="text-[#F4F3EF] font-bold">{fighter}</span>
                            <span className="text-[#8A919E]"> vs {opp}</span>
                          </div>
                          <div className="font-mono text-[11px] text-[#8A919E]">
                            {m.p1_rounds}-{m.p2_rounds} · {delta >= 0 ? `+${delta}` : delta} ELO ·{" "}
                            {new Date(m.played_at).toLocaleDateString()}
                          </div>
                        </div>
                      );
                    })}
                  </div>
                )}
              </div>

              <div className="min-w-0 p-5 sm:p-8">
                <h2 className="font-display text-2xl uppercase text-[#F4F3EF] mb-4">
                  {pf.modpacksTitle}
                </h2>
                {modpacks.length === 0 ? (
                  <p className="border border-[#242832] bg-[#111318] p-5 text-xs text-[#8A919E]">
                    {pf.emptyModpacks}
                  </p>
                ) : (
                  <div className="space-y-3">
                    {modpacks.map((pack) => (
                      <div
                        key={pack.id}
                        className="border border-[#242832] bg-[#111318] p-4 flex flex-wrap items-center justify-between gap-3"
                      >
                        <div className="min-w-0">
                          <div className="font-display text-2xl uppercase text-[#F4F3EF] truncate">
                            {pack.profile_name}
                          </div>
                          <div className="font-mono text-[10px] text-[#8A919E] truncate">
                            {Array.isArray(pack.mods_json) ? pack.mods_json.length : 0} mods
                          </div>
                        </div>
                        <div className="flex gap-2">
                          <button
                            type="button"
                            onClick={() => handleCopyModpack(pack)}
                            className="border border-[#242832] bg-[#090A0C] px-3 py-1.5 font-mono text-[10px] uppercase text-[#F4F3EF] hover:border-[#FF4F17] cursor-pointer"
                          >
                            {copiedPackId === pack.id ? pf.copiedLabel : pf.copyLinkBtn}
                          </button>
                          <button
                            type="button"
                            onClick={() => handleRemoveModpack(pack.id)}
                            className="border border-[#242832] bg-[#090A0C] px-3 py-1.5 font-mono text-[10px] uppercase text-[#8A919E] hover:border-[#EF4444] hover:text-[#EF4444] cursor-pointer"
                          >
                            {pf.removeModpackBtn}
                          </button>
                        </div>
                      </div>
                    ))}
                  </div>
                )}
              </div>
            </section>
          </div>
        )}
      </main>

      <AuthModal
        open={authOpen}
        onClose={() => setAuthOpen(false)}
        dict={dict.auth}
        onAuthenticated={(u) => {
          setUser(u);
          void loadForUser(u);
        }}
      />

      <SiteFooter dict={dict} locale={locale} localizedPrefix={localizedRoutePrefix} />
    </div>
  );
}
