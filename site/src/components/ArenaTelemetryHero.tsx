"use client";

import { useEffect, useRef, useState } from "react";
import type { SiteDictionary } from "@/locales/types";
import { ScrambleButton } from "./ScrambleButton";

interface ArenaTelemetryHeroProps {
  labels: SiteDictionary["arenaLab"];
}

type PhaseKey =
  | "phaseIdle"
  | "phaseStartup"
  | "phaseActive"
  | "phaseHitstop"
  | "phaseRecovery"
  | "phaseDash"
  | "phaseRollback";

interface SimSnapshot {
  frame: number;
  phaseKey: PhaseKey;
  stamina: number;
  guardGauge: number;
  lockDeg: number;
  hashHex: string;
  history: PhaseKey[];
}

function phaseColor(key: PhaseKey): string {
  switch (key) {
    case "phaseStartup":
      return "#E5A91A";
    case "phaseActive":
      return "#FF4F17";
    case "phaseHitstop":
      return "#F4F3EF";
    case "phaseRecovery":
      return "#5D7A99";
    case "phaseDash":
      return "#18D26E";
    case "phaseRollback":
      return "#FF2E4D";
    default:
      return "#242832";
  }
}

function pseudoBlake3(frame: number, p1x: number, p1z: number, guard: number): string {
  let h = (0x811c9dc5 ^ frame) >>> 0;
  const qx = Math.round(p1x * 65536);
  const qz = Math.round(p1z * 65536);
  h = Math.imul(h ^ qx, 0x01000193) >>> 0;
  h = Math.imul(h ^ qz, 0x01000193) >>> 0;
  h = Math.imul(h ^ guard, 0x01000193) >>> 0;
  const hexA = h.toString(16).padStart(8, "0");
  const hexB = ((h ^ 0x9e3779b9) >>> 0).toString(16).padStart(8, "0");
  return `${hexA}${hexB}`;
}

export function ArenaTelemetryHero({ labels }: ArenaTelemetryHeroProps) {
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const aimRef = useRef({ x: 0.48, y: 0.52 });
  const actionRef = useRef<{
    kind: "idle" | "melee" | "dash" | "projectile" | "rollback";
    tick: number;
  }>({ kind: "idle", tick: 0 });
  const simRef = useRef({
    frame: 1200,
    p1x: -0.34,
    p1z: 0.08,
    p2x: 0.34,
    p2z: -0.06,
    stamina: 1000,
    guard: 500,
    projActive: false,
    projT: 0,
    projStartX: -0.34,
    projStartZ: 0.08,
    history: Array<PhaseKey>(48).fill("phaseIdle"),
  });

  const [telemetry, setTelemetry] = useState<SimSnapshot>({
    frame: 1200,
    phaseKey: "phaseIdle",
    stamina: 1000,
    guardGauge: 500,
    lockDeg: -14,
    hashHex: "f82ddcb8c6d178b7",
    history: Array<PhaseKey>(48).fill("phaseIdle"),
  });

  const triggerAction = (kind: "melee" | "dash" | "projectile" | "rollback") => {
    actionRef.current = { kind, tick: 0 };
    if (kind === "dash") {
      simRef.current.stamina = Math.max(0, simRef.current.stamina - 220);
    } else if (kind === "projectile") {
      simRef.current.projActive = true;
      simRef.current.projT = 0;
      simRef.current.projStartX = simRef.current.p1x;
      simRef.current.projStartZ = simRef.current.p1z;
    }
  };

  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    const ctx = canvas.getContext("2d");
    if (!ctx) return;

    const prefersReduced = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
    let rafId = 0;
    let lastTs = performance.now();
    let acc = 0;
    const STEP_MS = 1000 / 60;

    const handleResize = () => {
      const parent = canvas.parentElement;
      if (!parent) return;
      const dpr = Math.min(window.devicePixelRatio || 1, 2);
      canvas.width = Math.max(320, Math.floor(parent.clientWidth * dpr));
      canvas.height = Math.max(240, Math.floor(parent.clientHeight * dpr));
    };
    handleResize();
    window.addEventListener("resize", handleResize);

    const step60Hz = () => {
      const s = simRef.current;
      const act = actionRef.current;

      const aimX = (aimRef.current.x - 0.5) * 0.9;
      const aimZ = (aimRef.current.y - 0.5) * 0.7;

      if (act.kind === "idle") {
        s.p1x += (aimX * 0.45 - 0.32 - s.p1x) * 0.08;
        s.p1z += (aimZ * 0.55 - s.p1z) * 0.08;
        s.stamina = Math.min(1000, s.stamina + 3);
        s.guard = Math.min(500, s.guard + 2);
      }

      let phaseKey: PhaseKey = "phaseIdle";

      if (act.kind === "melee") {
        if (act.tick < 7) {
          phaseKey = "phaseStartup";
          s.p1x += (s.p2x - s.p1x) * 0.09;
          s.p1z += (s.p2z - s.p1z) * 0.09;
        } else if (act.tick < 10) {
          phaseKey = "phaseActive";
        } else if (act.tick < 16) {
          phaseKey = "phaseHitstop";
          if (act.tick === 10) {
            s.guard = Math.max(0, s.guard - 180);
            if (s.guard === 0) s.guard = 500;
          }
        } else if (act.tick < 28) {
          phaseKey = "phaseRecovery";
          s.p1x += (-0.34 - s.p1x) * 0.1;
        } else {
          actionRef.current = { kind: "idle", tick: 0 };
        }
        act.tick += 1;
      } else if (act.kind === "dash") {
        phaseKey = "phaseDash";
        s.p1x += (s.p2x - 0.18 - s.p1x) * 0.22;
        s.p1z += (s.p2z - s.p1z) * 0.22;
        act.tick += 1;
        if (act.tick >= 12) {
          actionRef.current = { kind: "idle", tick: 0 };
        }
      } else if (act.kind === "projectile") {
        phaseKey = act.tick < 10 ? "phaseStartup" : "phaseRecovery";
        act.tick += 1;
        if (act.tick >= 24) {
          actionRef.current = { kind: "idle", tick: 0 };
        }
      } else if (act.kind === "rollback") {
        phaseKey = "phaseRollback";
        act.tick += 1;
        if (act.tick >= 18) {
          actionRef.current = { kind: "idle", tick: 0 };
        }
      }

      if (s.projActive) {
        s.projT += 0.065;
        if (s.projT >= 1) {
          s.projActive = false;
          s.guard = Math.max(0, s.guard - 160);
          if (s.guard === 0) s.guard = 500;
        }
      }

      s.frame += 1;
      s.history = [...s.history.slice(1), phaseKey];
      const dx = s.p2x - s.p1x;
      const dz = s.p2z - s.p1z;
      const lockDeg = Math.round((Math.atan2(dz, dx) * 180) / Math.PI);

      if (s.frame % 2 === 0 || act.kind !== "idle") {
        setTelemetry({
          frame: s.frame,
          phaseKey,
          stamina: s.stamina,
          guardGauge: s.guard,
          lockDeg,
          hashHex: pseudoBlake3(s.frame, s.p1x, s.p1z, s.guard),
          history: s.history,
        });
      }
    };

    const draw = () => {
      const w = canvas.width;
      const h = canvas.height;
      ctx.clearRect(0, 0, w, h);

      // Architectural drafting lines
      ctx.strokeStyle = "#161920";
      ctx.lineWidth = 1;
      const gridStep = Math.max(24, Math.round(w / 12));
      for (let x = 0; x <= w; x += gridStep) {
        ctx.beginPath();
        ctx.moveTo(x + 0.5, 0);
        ctx.lineTo(x + 0.5, h);
        ctx.stroke();
      }
      for (let y = 0; y <= h; y += gridStep) {
        ctx.beginPath();
        ctx.moveTo(0, y + 0.5);
        ctx.lineTo(w, y + 0.5);
        ctx.stroke();
      }

      const cx = w * 0.5;
      const cy = h * 0.55;
      const rx = w * 0.37;
      const ry = h * 0.28;

      const project = (nx: number, ny: number, nz: number): [number, number] => [
        cx + nx * rx,
        cy + nz * ry - ny * (h * 0.25),
      ];

      // Concentric calibrated octagonal rings
      const oct: [number, number][] = [
        [0.95, 0.39],
        [0.39, 0.95],
        [-0.39, 0.95],
        [-0.95, 0.39],
        [-0.95, -0.39],
        [-0.39, -0.95],
        [0.39, -0.95],
        [0.95, -0.39],
      ];

      [1.0, 0.62].forEach((scale, ringIdx) => {
        ctx.beginPath();
        oct.forEach(([ox, oz], idx) => {
          const [px, py] = project(ox * scale, 0, oz * scale);
          if (idx === 0) ctx.moveTo(px, py);
          else ctx.lineTo(px, py);
        });
        ctx.closePath();
        if (ringIdx === 0) {
          ctx.fillStyle = "rgba(17, 19, 24, 0.84)";
          ctx.fill();
          ctx.strokeStyle = "#2E3442";
          ctx.lineWidth = 1.5;
        } else {
          ctx.strokeStyle = "#1E222B";
          ctx.lineWidth = 1;
        }
        ctx.stroke();
      });

      // Radial compass ticks
      oct.forEach(([ox, oz]) => {
        const [x0, y0] = project(ox * 0.62, 0, oz * 0.62);
        const [x1, y1] = project(ox, 0, oz);
        ctx.beginPath();
        ctx.moveTo(x0, y0);
        ctx.lineTo(x1, y1);
        ctx.strokeStyle = "#1E222B";
        ctx.lineWidth = 1;
        ctx.stroke();
      });

      const s = simRef.current;
      const act = actionRef.current;
      const [p1BaseX, p1BaseY] = project(s.p1x, 0, s.p1z);
      const [p1TopX, p1TopY] = project(s.p1x, 0.54, s.p1z);
      const [p2BaseX, p2BaseY] = project(s.p2x, 0, s.p2z);
      const [p2TopX, p2TopY] = project(s.p2x, 0.54, s.p2z);

      // Lock-on reticle vector
      ctx.save();
      ctx.setLineDash([5, 5]);
      ctx.strokeStyle = act.kind === "rollback" ? "#FF4F17" : "#4A5263";
      ctx.beginPath();
      ctx.moveTo(p1BaseX, p1BaseY);
      ctx.lineTo(p2BaseX, p2BaseY);
      ctx.stroke();
      ctx.restore();

      // P1 camera cone
      const ang = Math.atan2(p2BaseY - p1BaseY, p2BaseX - p1BaseX);
      ctx.beginPath();
      ctx.moveTo(p1BaseX - Math.cos(ang) * 20, p1BaseY - Math.sin(ang) * 20);
      ctx.lineTo(p1BaseX + Math.cos(ang - 0.3) * 96, p1BaseY + Math.sin(ang - 0.3) * 96);
      ctx.lineTo(p1BaseX + Math.cos(ang + 0.3) * 96, p1BaseY + Math.sin(ang + 0.3) * 96);
      ctx.closePath();
      ctx.fillStyle = "rgba(255, 79, 23, 0.08)";
      ctx.fill();

      const drawCapsule = (bx: number, by: number, tx: number, ty: number, stroke: string) => {
        ctx.strokeStyle = stroke;
        ctx.lineWidth = 2;
        ctx.beginPath();
        ctx.ellipse(bx, by, 14, 6, 0, 0, Math.PI * 2);
        ctx.stroke();
        ctx.beginPath();
        ctx.ellipse(tx, ty, 14, 6, 0, 0, Math.PI * 2);
        ctx.stroke();
        ctx.beginPath();
        ctx.moveTo(bx - 14, by);
        ctx.lineTo(tx - 14, ty);
        ctx.moveTo(bx + 14, by);
        ctx.lineTo(tx + 14, ty);
        ctx.stroke();
      };

      drawCapsule(p1BaseX, p1BaseY, p1TopX, p1TopY, "#FF4F17");
      drawCapsule(
        p2BaseX,
        p2BaseY,
        p2TopX,
        p2TopY,
        act.kind === "melee" && act.tick >= 10 && act.tick < 16 ? "#E5A91A" : "#F4F3EF"
      );

      if (act.kind === "melee" && act.tick >= 7 && act.tick < 16) {
        const hx = s.p1x + (s.p2x - s.p1x) * 0.58;
        const hz = s.p1z + (s.p2z - s.p1z) * 0.58;
        const [hbX, hbY] = project(hx, 0.34, hz);
        ctx.beginPath();
        ctx.arc(hbX, hbY, 22, 0, Math.PI * 2);
        ctx.fillStyle = "rgba(255, 79, 23, 0.25)";
        ctx.fill();
        ctx.strokeStyle = "#FF4F17";
        ctx.lineWidth = 2;
        ctx.stroke();
      }

      if (s.projActive) {
        const px = s.projStartX + (s.p2x - s.projStartX) * s.projT;
        const pz = s.projStartZ + (s.p2z - s.projStartZ) * s.projT;
        const [sx, sy] = project(px, 0.32, pz);
        ctx.beginPath();
        ctx.arc(sx, sy, 10, 0, Math.PI * 2);
        ctx.fillStyle = "rgba(24, 210, 110, 0.32)";
        ctx.fill();
        ctx.strokeStyle = "#18D26E";
        ctx.lineWidth = 2;
        ctx.stroke();
      }
    };

    const loop = (now: number) => {
      const elapsed = Math.min(now - lastTs, 100);
      lastTs = now;
      acc += elapsed;
      if (!prefersReduced) {
        while (acc >= STEP_MS) {
          step60Hz();
          acc -= STEP_MS;
        }
      }
      draw();
      rafId = window.requestAnimationFrame(loop);
    };
    rafId = window.requestAnimationFrame(loop);

    return () => {
      window.cancelAnimationFrame(rafId);
      window.removeEventListener("resize", handleResize);
    };
  }, []);

  return (
    <div className="border border-[#242832] bg-[#0B0C0F]">
      <div className="flex flex-wrap items-center justify-between gap-2 border-b border-[#242832] bg-[#111318] px-4 py-2.5 font-mono text-[10px] uppercase tracking-[0.18em]">
        <div className="flex items-center gap-2.5 text-[#F4F3EF]">
          <span className="inline-block h-2 w-2 bg-[#FF4F17]" aria-hidden="true" />
          <span>{labels.title}</span>
        </div>
        <span className="text-[#8A919E]">{labels.hintCursor}</span>
      </div>

      <div className="relative h-[280px] sm:h-[320px] w-full bg-[#090A0C]">
        <canvas
          ref={canvasRef}
          onMouseMove={(e) => {
            const rect = e.currentTarget.getBoundingClientRect();
            aimRef.current = {
              x: (e.clientX - rect.left) / Math.max(1, rect.width),
              y: (e.clientY - rect.top) / Math.max(1, rect.height),
            };
          }}
          className="h-full w-full block cursor-crosshair"
        />
        <div className="pointer-events-none absolute top-3 left-3 border border-[#242832] bg-[#090A0C]/90 px-2.5 py-1 font-mono text-[10px] text-[#8A919E]">
          {labels.subtitle}
        </div>
        <div className="pointer-events-none absolute bottom-3 right-3 border border-[#242832] bg-[#090A0C]/90 px-2.5 py-1 font-mono text-[10px] text-[#FF4F17] tabular-nums">
          I48F16 // {telemetry.frame}F
        </div>
      </div>

      {/* 48-Cell Live Frame State Timeline Strip */}
      <div className="border-t border-[#242832] bg-[#0D0F14] px-3 py-2">
        <div
          className="grid gap-[2px]"
          style={{ gridTemplateColumns: "repeat(48, minmax(0, 1fr))" }}
          aria-hidden="true"
        >
          {telemetry.history.map((ph, idx) => (
            <span
              key={idx}
              className="h-2.5 block transition-colors duration-75"
              style={{ backgroundColor: phaseColor(ph) }}
            />
          ))}
        </div>
      </div>

      {/* Calibrated Telemetry Matrix */}
      <div className="grid grid-cols-2 sm:grid-cols-3 lg:grid-cols-6 border-t border-[#242832] bg-[#111318] font-mono text-[11px]">
        <div className="border-r border-b lg:border-b-0 border-[#242832] px-3 py-2.5">
          <div className="text-[9px] uppercase tracking-[0.14em] text-[#8A919E]">{labels.metricFrame}</div>
          <div className="text-[#F4F3EF] tabular-nums font-bold">{telemetry.frame}f</div>
        </div>
        <div className="border-r border-b lg:border-b-0 border-[#242832] px-3 py-2.5">
          <div className="text-[9px] uppercase tracking-[0.14em] text-[#8A919E]">{labels.metricPhase}</div>
          <div className="text-[#FF4F17] truncate font-bold">{labels[telemetry.phaseKey]}</div>
        </div>
        <div className="border-r border-b sm:border-b-0 border-[#242832] px-3 py-2.5">
          <div className="text-[9px] uppercase tracking-[0.14em] text-[#8A919E]">{labels.metricStamina}</div>
          <div className="text-[#F4F3EF] tabular-nums">{telemetry.stamina} / 1000</div>
        </div>
        <div className="border-r border-b sm:border-b-0 border-[#242832] px-3 py-2.5">
          <div className="text-[9px] uppercase tracking-[0.14em] text-[#8A919E]">{labels.metricGuard}</div>
          <div className="text-[#E5A91A] tabular-nums">{telemetry.guardGauge} / 500</div>
        </div>
        <div className="border-r border-[#242832] px-3 py-2.5">
          <div className="text-[9px] uppercase tracking-[0.14em] text-[#8A919E]">{labels.metricAngle}</div>
          <div className="text-[#F4F3EF] tabular-nums">{telemetry.lockDeg}°</div>
        </div>
        <div className="px-3 py-2.5">
          <div className="text-[9px] uppercase tracking-[0.14em] text-[#8A919E]">{labels.metricHash}</div>
          <div className="text-[#8A919E] truncate">{telemetry.hashHex.slice(0, 14)}…</div>
        </div>
      </div>

      {/* Mechanical State Trigger Controls */}
      <div className="flex flex-wrap gap-2 border-t border-[#242832] bg-[#090A0C] p-3">
        <ScrambleButton label={labels.triggerMelee} variant="primary" onClick={() => triggerAction("melee")} />
        <ScrambleButton label={labels.triggerDash} onClick={() => triggerAction("dash")} />
        <ScrambleButton label={labels.triggerProjectile} onClick={() => triggerAction("projectile")} />
        <ScrambleButton label={labels.triggerRollback} onClick={() => triggerAction("rollback")} />
      </div>
    </div>
  );
}
