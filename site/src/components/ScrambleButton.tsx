"use client";

import { useEffect, useRef, useState } from "react";

const GLYPHS = "0123456789ABCDEF#@/+";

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

  useEffect(() => {
    return () => {
      if (timerRef.current !== null) {
        window.clearInterval(timerRef.current);
      }
    };
  }, []);

  const triggerScramble = () => {
    if (
      typeof window !== "undefined" &&
      window.matchMedia("(prefers-reduced-motion: reduce)").matches
    ) {
      return;
    }
    if (timerRef.current !== null) {
      window.clearInterval(timerRef.current);
    }
    let iter = 0;
    timerRef.current = window.setInterval(() => {
      const next = label
        .split("")
        .map((ch, idx) => {
          if (ch === " ") return " ";
          if (idx < iter) return label[idx] ?? ch;
          return GLYPHS[Math.floor(Math.random() * GLYPHS.length)] ?? ch;
        })
        .join("");
      setDisplay(next);
      iter += 1.5;
      if (iter >= label.length + 1) {
        if (timerRef.current !== null) {
          window.clearInterval(timerRef.current);
          timerRef.current = null;
        }
        setDisplay(label);
      }
    }, 18);
  };

  const baseStyles =
    "group relative inline-flex items-center justify-center gap-2 rounded-none border px-4 py-2.5 font-mono text-xs uppercase tracking-[0.14em] transition-transform duration-100 active:translate-x-[1px] active:translate-y-[1px] overflow-hidden cursor-pointer select-none";
  const variantStyles =
    variant === "primary"
      ? "border-[#FF3B1D] bg-[#FF3B1D] text-[#090A0D] font-bold hover:bg-[#F3F1EC] hover:border-[#F3F1EC]"
      : variant === "active"
        ? "border-[#18D26E] bg-[#18D26E]/15 text-[#18D26E]"
        : "border-[#2D333F] bg-[#0D1015] text-[#F3F1EC] hover:border-[#F3F1EC] hover:bg-[#F3F1EC] hover:text-[#090A0D]";

  const content = (
    <span className="relative z-10 whitespace-nowrap">{display}</span>
  );

  if (href) {
    return (
      <a
        href={href}
        target={target}
        rel={rel}
        onMouseEnter={triggerScramble}
        className={`${baseStyles} ${variantStyles} ${className}`}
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
      className={`${baseStyles} ${variantStyles} ${className}`}
    >
      {content}
    </button>
  );
}
