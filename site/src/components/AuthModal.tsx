"use client";

import { useEffect, useState } from "react";
import type { SiteDictionary, SiteLocale } from "@/locales/types";
import {
  classifyAuthError,
  getSupabaseConfig,
  requestPasswordRecovery,
  signInAsGuest,
  signInWithEmail,
  signInWithGoogle,
  signUpWithEmail,
  type KairosAuthUser,
} from "@/lib/supabaseAuth";

interface AuthModalProps {
  open: boolean;
  onClose: () => void;
  dict: SiteDictionary["auth"];
  locale?: SiteLocale;
  onAuthenticated: (user: KairosAuthUser) => void;
}

type AuthTab = "signin" | "signup" | "recover";

export function AuthModal({
  open,
  onClose,
  dict,
  locale = "en",
  onAuthenticated,
}: AuthModalProps) {
  const [tab, setTab] = useState<AuthTab>("signin");
  const [email, setEmail] = useState("");
  const [password, setPassword] = useState("");
  const [displayName, setDisplayName] = useState("");
  const [favoriteFighter, setFavoriteFighter] = useState("kuro");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);

  useEffect(() => {
    if (!open) {
      setBusy(false);
      setError(null);
      setNotice(null);
    }
  }, [open]);

  if (!open) return null;

  const supabaseConfigured = getSupabaseConfig().configured;

  const translateError = (err: unknown): string => {
    const code = classifyAuthError(err);
    switch (code) {
      case "invalid_credentials":
        return dict.errors.invalid_credentials;
      case "email_not_confirmed":
        return dict.errors.email_not_confirmed;
      case "email_already_registered":
        return dict.errors.email_already_registered;
      case "google_disabled":
        return dict.errors.google_disabled;
      case "weak_password":
        return dict.errors.weak_password;
      case "rate_limited":
        return dict.errors.rate_limited;
      case "network_error":
        return dict.errors.network_error;
      case "session_expired":
        return dict.errors.session_expired;
      case "timeout":
        return dict.errors.timeout;
      default:
        return dict.errors.unknown;
    }
  };

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (busy) return;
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
          locale,
        });
        if (res.requiresEmailConfirmation || !res.user) {
          setNotice(dict.confirmEmailNotice);
        } else {
          onAuthenticated(res.user);
          onClose();
        }
      } else {
        await requestPasswordRecovery(email, locale);
        setNotice(dict.recoverySent);
      }
    } catch (err) {
      setError(translateError(err));
    } finally {
      setBusy(false);
    }
  };

  const handleGoogleClick = async () => {
    if (busy) return;
    setError(null);
    setNotice(null);
    if (!supabaseConfigured) {
      setNotice(dict.googleNotConfigured);
      return;
    }
    setBusy(true);
    try {
      await signInWithGoogle(locale);
    } catch (err) {
      setError(translateError(err));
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
                  maxLength={24}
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
            {busy
              ? dict.submitting
              : tab === "signin"
              ? dict.submitSignIn
              : tab === "signup"
              ? dict.submitSignUp
              : dict.submitRecover}
          </button>

          <div className="border-t border-[#242832] pt-3 space-y-2.5">
            <button
              type="button"
              disabled={busy}
              onClick={handleGoogleClick}
              className={`w-full border border-[#242832] bg-[#090A0C] py-2.5 font-mono text-[11px] uppercase tracking-[0.14em] cursor-pointer disabled:opacity-60 ${
                supabaseConfigured
                  ? "text-[#F4F3EF] hover:border-[#FF4F17]"
                  : "text-[#8A919E] hover:border-[#F4F3EF] hover:text-[#F4F3EF]"
              }`}
            >
              {dict.continueWithGoogle}
            </button>

            <button
              type="button"
              disabled={busy}
              onClick={handleGuest}
              className="w-full border border-[#242832] py-2 font-mono text-[11px] uppercase tracking-[0.14em] text-[#8A919E] hover:border-[#18D26E] hover:text-[#18D26E] cursor-pointer disabled:opacity-60"
            >
              {dict.continueAsGuest}
            </button>
          </div>
        </form>
      </div>
    </div>
  );
}
