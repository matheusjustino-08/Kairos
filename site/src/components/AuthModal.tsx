"use client";

import { useState } from "react";
import type { SiteDictionary } from "@/locales/types";
import {
  buildGoogleOAuthUrl,
  requestPasswordRecovery,
  signInAsGuest,
  signInWithEmail,
  signUpWithEmail,
  type KairosAuthUser,
} from "@/lib/supabaseAuth";

interface AuthModalProps {
  open: boolean;
  onClose: () => void;
  dict: SiteDictionary["auth"];
  onAuthenticated: (user: KairosAuthUser) => void;
}

type AuthTab = "signin" | "signup" | "recover";

export function AuthModal({ open, onClose, dict, onAuthenticated }: AuthModalProps) {
  const [tab, setTab] = useState<AuthTab>("signin");
  const [email, setEmail] = useState("");
  const [password, setPassword] = useState("");
  const [displayName, setDisplayName] = useState("");
  const [favoriteFighter, setFavoriteFighter] = useState("kuro");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);

  if (!open) return null;

  const googleUrl = buildGoogleOAuthUrl();

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    setError(null);
    setNotice(null);
    setBusy(true);
    try {
      if (tab === "signin") {
        const res = await signInWithEmail({ email, password });
        onAuthenticated(res.user);
        onClose();
      } else if (tab === "signup") {
        const res = await signUpWithEmail({
          email,
          password,
          displayName,
          favoriteFighter,
        });
        onAuthenticated(res.user);
        onClose();
      } else {
        await requestPasswordRecovery(email);
        setNotice(dict.recoverySent);
      }
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setBusy(false);
    }
  };

  const handleGuest = () => {
    const user = signInAsGuest(displayName || "Guest");
    onAuthenticated(user);
    onClose();
  };

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/80 px-4 py-8 backdrop-blur-sm">
      <div className="w-full max-w-[460px] border border-[#242832] bg-[#111318] text-[#F4F3EF]">
        <div className="flex items-center justify-between border-b border-[#242832] px-5 py-3.5">
          <div className="flex items-center gap-2.5">
            <span className="inline-block h-4 w-1 bg-[#FF4F17]" />
            <h2 className="font-mono text-xs uppercase tracking-[0.18em]">
              {dict.modalTitle}
            </h2>
          </div>
          <button
            type="button"
            onClick={onClose}
            className="border border-[#242832] px-2.5 py-1 font-mono text-[10px] uppercase tracking-[0.14em] text-[#8A919E] hover:border-[#FF4F17] hover:text-[#F4F3EF] cursor-pointer"
          >
            {dict.close}
          </button>
        </div>

        <div className="grid grid-cols-3 border-b border-[#242832] font-mono text-[11px] uppercase tracking-[0.12em]">
          {(
            [
              ["signin", dict.tabSignIn],
              ["signup", dict.tabSignUp],
              ["recover", dict.tabRecover],
            ] as const
          ).map(([id, label]) => (
            <button
              key={id}
              type="button"
              onClick={() => {
                setTab(id);
                setError(null);
                setNotice(null);
              }}
              className={`border-r last:border-r-0 border-[#242832] py-2.5 cursor-pointer transition-colors ${
                tab === id
                  ? "bg-[#FF4F17] font-bold text-[#090A0C]"
                  : "text-[#8A919E] hover:text-[#F4F3EF]"
              }`}
            >
              {label}
            </button>
          ))}
        </div>

        <form onSubmit={handleSubmit} className="space-y-4 p-5">
          {tab === "signup" && (
            <div className="grid grid-cols-2 gap-3">
              <div>
                <label className="mb-1.5 block font-mono text-[10px] uppercase tracking-[0.14em] text-[#8A919E]">
                  {dict.displayNameLabel}
                </label>
                <input
                  type="text"
                  required
                  value={displayName}
                  onChange={(e) => setDisplayName(e.target.value)}
                  placeholder="Challenger"
                  className="w-full border border-[#242832] bg-[#090A0C] px-3 py-2 font-mono text-xs text-[#F4F3EF] outline-none focus:border-[#FF4F17]"
                />
              </div>
              <div>
                <label className="mb-1.5 block font-mono text-[10px] uppercase tracking-[0.14em] text-[#8A919E]">
                  {dict.favoriteFighterLabel}
                </label>
                <select
                  value={favoriteFighter}
                  onChange={(e) => setFavoriteFighter(e.target.value)}
                  className="w-full border border-[#242832] bg-[#090A0C] px-3 py-2 font-mono text-xs text-[#F4F3EF] outline-none focus:border-[#FF4F17]"
                >
                  <option value="kuro">Kuro</option>
                  <option value="kaze">Kaze</option>
                  <option value="tetsuo">Tetsuo</option>
                  <option value="vex">Vex</option>
                </select>
              </div>
            </div>
          )}

          <div>
            <label className="mb-1.5 block font-mono text-[10px] uppercase tracking-[0.14em] text-[#8A919E]">
              {dict.emailLabel}
            </label>
            <input
              type="email"
              required
              value={email}
              onChange={(e) => setEmail(e.target.value)}
              placeholder="player@kairos-arena.org"
              className="w-full border border-[#242832] bg-[#090A0C] px-3 py-2 font-mono text-xs text-[#F4F3EF] outline-none focus:border-[#FF4F17]"
            />
          </div>

          {tab !== "recover" && (
            <div>
              <label className="mb-1.5 block font-mono text-[10px] uppercase tracking-[0.14em] text-[#8A919E]">
                {dict.passwordLabel}
              </label>
              <input
                type="password"
                required
                minLength={6}
                value={password}
                onChange={(e) => setPassword(e.target.value)}
                className="w-full border border-[#242832] bg-[#090A0C] px-3 py-2 font-mono text-xs text-[#F4F3EF] outline-none focus:border-[#FF4F17]"
              />
            </div>
          )}

          {error && (
            <div className="border border-[#FF4F17] bg-[#FF4F17]/10 px-3 py-2 font-mono text-[11px] text-[#FF4F17]">
              {error}
            </div>
          )}
          {notice && (
            <div className="border border-[#18D26E] bg-[#18D26E]/10 px-3 py-2 font-mono text-[11px] text-[#18D26E]">
              {notice}
            </div>
          )}

          <button
            type="submit"
            disabled={busy}
            className="w-full border border-[#FF4F17] bg-[#FF4F17] py-2.5 font-mono text-xs font-bold uppercase tracking-[0.16em] text-[#090A0C] hover:bg-[#F4F3EF] hover:border-[#F4F3EF] cursor-pointer transition-colors disabled:opacity-60"
          >
            {tab === "signin"
              ? dict.submitSignIn
              : tab === "signup"
              ? dict.submitSignUp
              : dict.submitRecover}
          </button>

          <div className="border-t border-[#242832] pt-3 space-y-2.5">
            {googleUrl ? (
              <a
                href={googleUrl}
                className="block w-full border border-[#242832] bg-[#090A0C] py-2.5 text-center font-mono text-[11px] uppercase tracking-[0.14em] text-[#F4F3EF] hover:border-[#FF4F17]"
              >
                {dict.continueWithGoogle}
              </a>
            ) : (
              <button
                type="button"
                onClick={() => setNotice(dict.googleNotConfigured)}
                className="w-full border border-[#242832] bg-[#090A0C] py-2.5 font-mono text-[11px] uppercase tracking-[0.14em] text-[#8A919E] hover:border-[#F4F3EF] hover:text-[#F4F3EF] cursor-pointer"
              >
                {dict.continueWithGoogle}
              </button>
            )}

            <button
              type="button"
              onClick={handleGuest}
              className="w-full border border-[#242832] py-2 font-mono text-[11px] uppercase tracking-[0.14em] text-[#8A919E] hover:border-[#18D26E] hover:text-[#18D26E] cursor-pointer"
            >
              {dict.continueAsGuest}
            </button>
          </div>
        </form>
      </div>
    </div>
  );
}
