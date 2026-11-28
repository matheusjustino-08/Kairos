"use client";

import { useEffect, useRef, useState } from "react";
import type { SiteDictionary } from "@/locales/types";
import { ScrambleButton } from "./ScrambleButton";

type LabAction = "idle" | "melee" | "dash" | "projectile" | "rollback";

interface SimSnapshot {
  frame: number;
  phaseKey: keyof Pick<
    SiteDictionary["arenaLab"],
    | "phaseIdle"
    | "phaseStartup"
    | "phaseActive"
    | "phaseHitstop"
    | "phaseRecovery"
    | "phaseDash"
    | "phaseRollback"
  >;
  stamina: number;
  guardGauge: number;
  lockDeg: number;
  hashHex: string;
}

function pseudoBlake3(seed: number, x: number, y: number, guard: number): string {
  let h = (seed ^ Math.imul(Math.round(x * 65536), 0x9e3779b1) ^ Math.imul(Math.round(y * 65536), 0x85ebca77) ^ guard) >>> 0;
  let hex = "";
  for (let i = 0; i < 4; i++) {
    h = Math.imul(h ^ (h >>> 15), 0x2c1b3c6d) >>> 0;
    h = (h ^ (h >>> 12)) >>> 0;
    hex += h.toString(16).padStart(8, "0");
  }
  return hex;
}

export function ArenaTelemetryHero({ labels }: { labels: SiteDictionary["arenaLab"] }) {
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const aimRef = useRef<{ x: number; y: number }>({ x: 0.72, y: 0.42 });
  const actionRef = useRef<{ kind: LabAction; tick: number }>({ kind: "idle", tick: 0 });
  const simRef = useRef({
    frame: 1200,
    p1x: -0.34,
    p1z: 0.14,
    p2x: 0.34,
    p2z: -0.14,
    stamina: 1000,
    guard: 500,
    projActive: false,
    projT: 0,
    projStartX: -0.34,
    projStartZ: 0.14,
  });

  const [telemetry, setTelemetry] = useState<SimSnapshot>({
    frame: 1200,
    phaseKey: "phaseIdle",
    stamina: 1000,
    guardGauge: 500,
    lockDeg: 24,
    hashHex: "1e45ccc09fe55de6caf9f60d49895da8",
  });

  const triggerAction = (kind: LabAction) => {
    const s = simRef.current;
    if (kind === "dash") {
      s.stamina = Math.max(0, s.stamina - 150);
    } else if (kind === "projectile") {
      s.stamina = Math.max(0, s.stamina - 200);
      s.projActive = true;
      s.projT = 0;
      s.projStartX = s.p1x;
      s.projStartZ = s.p1z;
    } else if (kind === "rollback") {
      s.frame = Math.max(0, s.frame - 4);
    }
    actionRef.current = { kind, tick: 0 };
  };

  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    const ctx = canvas.getContext("2d");
    if (!ctx) return;

    const prefersReduced =
      typeof window !== "undefined" &&
      window.matchMedia("(prefers-reduced-motion: reduce)").matches;

    let rafId = 0;
    let lastTs = performance.now();
    let acc = 0;
    const STEP_MS = 1000 / 60;

    const handleResize = () => {
      const rect = canvas.getBoundingClientRect();
      const dpr = Math.min(window.devicePixelRatio || 1, 2);
      canvas.width = Math.max(300, Math.floor(rect.width * dpr));
      canvas.height = Math.max(240, Math.floor(rect.height * dpr));
    };
    handleResize();
    window.addEventListener("resize", handleResize);

    const step60Hz = () => {
      const s = simRef.current;
      const act = actionRef.current;

      // Cursor steers P1 slightly around octagonal arena when idle
      const aimX = (aimRef.current.x - 0.5) * 0.9;
      const aimZ = (aimRef.current.y - 0.5) * 0.7;

      if (act.kind === "idle") {
        s.p1x += (aimX * 0.45 - 0.32 - s.p1x) * 0.08;
        s.p1z += (aimZ * 0.55 - s.p1z) * 0.08;
        s.stamina = Math.min(1000, s.stamina + 3);
        s.guard = Math.min(500, s.guard + 2);
      }

      let phaseKey: SimSnapshot["phaseKey"] = "phaseIdle";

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
      const dx = s.p2x - s.p1x;
      const dz = s.p2z - s.p1z;
      const lockDeg = Math.round((Math.atan2(dz, dx) * 180) / Math.PI);

      if (s.frame % 3 === 0 || act.kind !== "idle") {
        setTelemetry({
          frame: s.frame,
          phaseKey,
          stamina: s.stamina,
          guardGauge: s.guard,
          lockDeg,
          hashHex: pseudoBlake3(s.frame, s.p1x, s.p1z, s.guard),
        });
      }
    };

    const draw = () => {
      const w = canvas.width;
      const h = canvas.height;
      ctx.clearRect(0, 0, w, h);

      // Subtle architectural grid
      ctx.strokeStyle = "#181C23";
      ctx.lineWidth = 1;
      const gridStep = Math.round(w / 10);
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
      const cy = h * 0.56;
      const rx = w * 0.36;
      const ry = h * 0.28;

      const project = (nx: number, ny: number, nz: number): [number, number] => [
        cx + nx * rx,
        cy + nz * ry - ny * (h * 0.24),
      ];

      // Octagonal Arena Perimeter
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
      ctx.beginPath();
      oct.forEach(([ox, oz], idx) => {
        const [px, py] = project(ox, 0, oz);
        if (idx === 0) ctx.moveTo(px, py);
        else ctx.lineTo(px, py);
      });
      ctx.closePath();
      ctx.fillStyle = "rgba(18, 22, 30, 0.72)";
      ctx.fill();
      ctx.strokeStyle = "#2E3646";
      ctx.lineWidth = 1.5;
      ctx.stroke();

      const s = simRef.current;
      const act = actionRef.current;
      const [p1BaseX, p1BaseY] = project(s.p1x, 0, s.p1z);
      const [p1TopX, p1TopY] = project(s.p1x, 0.52, s.p1z);
      const [p2BaseX, p2BaseY] = project(s.p2x, 0, s.p2z);
      const [p2TopX, p2TopY] = project(s.p2x, 0.52, s.p2z);

      // Dynamic Lock-On dashed axis
      ctx.save();
      ctx.setLineDash([6, 5]);
      ctx.strokeStyle = act.kind === "rollback" ? "#FF3B1D" : "#56637A";
      ctx.beginPath();
      ctx.moveTo(p1BaseX, p1BaseY);
      ctx.lineTo(p2BaseX, p2BaseY);
      ctx.stroke();
      ctx.restore();

      // P1 Shoulder Camera FOV frustum
      const ang = Math.atan2(p2BaseY - p1BaseY, p2BaseX - p1BaseX);
      ctx.beginPath();
      ctx.moveTo(p1BaseX - Math.cos(ang) * 28, p1BaseY - Math.sin(ang) * 28);
      ctx.lineTo(p1BaseX + Math.cos(ang - 0.32) * 86, p1BaseY + Math.sin(ang - 0.32) * 86);
      ctx.lineTo(p1BaseX + Math.cos(ang + 0.32) * 86, p1BaseY + Math.sin(ang + 0.32) * 86);
      ctx.closePath();
      ctx.fillStyle = "rgba(24, 210, 110, 0.08)";
      ctx.fill();

      // Draw Fighter Capsule Helper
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

      drawCapsule(p1BaseX, p1BaseY, p1TopX, p1TopY, "#18D26E");
      drawCapsule(p2BaseX, p2BaseY, p2TopX, p2TopY, act.kind === "melee" && act.tick >= 10 && act.tick < 16 ? "#E5A91A" : "#F3F1EC");

      // Active Hitbox Capsule during Active frames
      if (act.kind === "melee" && act.tick >= 7 && act.tick < 16) {
        const hx = s.p1x + (s.p2x - s.p1x) * 0.58;
        const hz = s.p1z + (s.p2z - s.p1z) * 0.58;
        const [hbX, hbY] = project(hx, 0.34, hz);
        ctx.beginPath();
        ctx.arc(hbX, hbY, 20, 0, Math.PI * 2);
        ctx.fillStyle = "rgba(255, 59, 29, 0.25)";
        ctx.fill();
        ctx.strokeStyle = "#FF3B1D";
        ctx.lineWidth = 2;
        ctx.stroke();
      }

      // 3D Projectile Sphere + Trail
      if (s.projActive) {
        const px = s.projStartX + (s.p2x - s.projStartX) * s.projT;
        const pz = s.projStartZ + (s.p2z - s.projStartZ) * s.projT;
        const [sx, sy] = project(px, 0.32, pz);
        ctx.beginPath();
        ctx.arc(sx, sy, 10, 0, Math.PI * 2);
        ctx.fillStyle = "rgba(24, 210, 110, 0.35)";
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
    <div className="border border-[#22262E] bg-[#0B0D12]">
      <div className="flex flex-wrap items-center justify-between gap-2 border-b border-[#22262E] px-4 py-2.5 font-mono text-[11px] tracking-[0.14em]">
        <span className="text-[#F3F1EC]">{labels.title}</span>
        <span className="text-[#FF3B1D]">{labels.hintCursor}</span>
      </div>

      <div className="relative h-[300px] sm:h-[340px] w-full bg-[#090A0D]">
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
        <div className="pointer-events-none absolute top-3 left-3 border border-[#22262E] bg-[#090A0D]/90 px-2.5 py-1 font-mono text-[10px] text-[#9AA3B2]">
          {labels.subtitle}
        </div>
      </div>

      {/* Live Frame Data Telemetry Bar */}
      <div className="grid grid-cols-2 sm:grid-cols-3 lg:grid-cols-6 border-t border-[#22262E] bg-[#0D1016] font-mono text-[11px]">
        <div className="border-r border-b lg:border-b-0 border-[#22262E] px-3 py-2.5">
          <div className="text-[10px] text-[#7A869A]">{labels.metricFrame}</div>
          <div className="text-[#F3F1EC] tabular-nums">{telemetry.frame}f · 60Hz</div>
        </div>
        <div className="border-r border-b lg:border-b-0 border-[#22262E] px-3 py-2.5">
          <div className="text-[10px] text-[#7A869A]">{labels.metricPhase}</div>
          <div className="text-[#18D26E] truncate">{labels[telemetry.phaseKey]}</div>
        </div>
        <div className="border-r border-b sm:border-b-0 border-[#22262E] px-3 py-2.5">
          <div className="text-[10px] text-[#7A869A]">{labels.metricStamina}</div>
          <div className="text-[#F3F1EC] tabular-nums">{telemetry.stamina} / 1000</div>
        </div>
        <div className="border-r border-b sm:border-b-0 border-[#22262E] px-3 py-2.5">
          <div className="text-[10px] text-[#7A869A]">{labels.metricGuard}</div>
          <div className="text-[#E5A91A] tabular-nums">{telemetry.guardGauge} / 500</div>
        </div>
        <div className="border-r border-[#22262E] px-3 py-2.5">
          <div className="text-[10px] text-[#7A869A]">{labels.metricAngle}</div>
          <div className="text-[#F3F1EC] tabular-nums">{telemetry.lockDeg}°</div>
        </div>
        <div className="px-3 py-2.5">
          <div className="text-[10px] text-[#7A869A]">{labels.metricHash}</div>
          <div className="text-[#9AA3B2] truncate">{telemetry.hashHex.slice(0, 14)}…</div>
        </div>
      </div>

      {/* Mechanical State Trigger Controls */}
      <div className="flex flex-wrap gap-2 border-t border-[#22262E] bg-[#090A0D] p-3">
        <ScrambleButton label={labels.triggerMelee} variant="primary" onClick={() => triggerAction("melee")} />
        <ScrambleButton label={labels.triggerDash} onClick={() => triggerAction("dash")} />
        <ScrambleButton label={labels.triggerProjectile} onClick={() => triggerAction("projectile")} />
        <ScrambleButton label={labels.triggerRollback} onClick={() => triggerAction("rollback")} />
      </div>
    </div>
  );
}
