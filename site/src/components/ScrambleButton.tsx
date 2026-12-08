"use client";

import { useEffect, useRef, useState } from "react";

const GLYPHS = "ABCDEFGHJKLMNPQRSTUVWXYZ0123456789/_#";

interface ScrambleButtonProps {
  label: string;
  onClick?: () => void;
  href?: string;
  target?: string;
  rel?: string;
  variant?: "primary" | "secondary" | "active";
  className?: string;
}

export function ScrambleButton({
  label,
  onClick,
  href,
  target,
  rel,
  variant = "secondary",
  className = "",
}: ScrambleButtonProps) {
  const [display, setDisplay] = useState(label);
  const timerRef = useRef<number | null>(null);

  useEffect(() => {
    setDisplay(label);
  }, [label]);

  const stop = () => {
    if (timerRef.current !== null) {
      window.clearInterval(timerRef.current);
      timerRef.current = null;
    }
  };

  const triggerScramble = () => {
    if (window.matchMedia("(prefers-reduced-motion: reduce)").matches) return;
    stop();
    let frame = 0;
    const targetText = label;
    timerRef.current = window.setInterval(() => {
      frame += 1;
      const revealed = Math.floor(frame / 2);
      const next = targetText
        .split("")
        .map((ch, idx) => {
          if (ch === " ") return " ";
          if (idx < revealed) return ch;
          return GLYPHS[(frame * 7 + idx * 13) % GLYPHS.length];
        })
        .join("");
      setDisplay(next);
      if (revealed >= targetText.length) {
        stop();
        setDisplay(targetText);
      }
    }, 18);
  };

  useEffect(() => stop, []);

  const base =
    "kairos-wipe-btn kairos-chamfer inline-flex items-center justify-center gap-2 border px-4 py-2.5 font-mono text-[11px] font-bold uppercase tracking-[0.16em] cursor-pointer select-none";

  const tone =
    variant === "primary"
      ? "border-[#FF4F17] bg-[#FF4F17] text-[#090A0C] [--wipe-bg:#F4F3EF] hover:border-[#F4F3EF] hover:text-[#090A0C]"
      : variant === "active"
        ? "border-[#18D26E] bg-[#18D26E]/12 text-[#18D26E] [--wipe-bg:#18D26E] hover:text-[#090A0C]"
        : "border-[#2A303D] bg-[#111318] text-[#F4F3EF] [--wipe-bg:#FF4F17] hover:border-[#FF4F17] hover:text-[#090A0C]";

  const content = (
    <>
      <span className="inline-block h-1.5 w-1.5 bg-current opacity-85" aria-hidden="true" />
      <span>{display}</span>
    </>
  );

  if (href) {
    return (
      <a
        href={href}
        target={target}
        rel={rel}
        onClick={onClick}
        onMouseEnter={triggerScramble}
        onFocus={triggerScramble}
        className={`${base} ${tone} ${className}`}
      >
        {content}
      </a>
    );
  }

  return (
    <button
      type="button"
      onClick={onClick}
      onMouseEnter={triggerScramble}
      onFocus={triggerScramble}
      className={`${base} ${tone} ${className}`}
    >
      {content}
    </button>
  );
}
