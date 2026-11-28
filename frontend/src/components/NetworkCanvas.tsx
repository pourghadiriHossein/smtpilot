import { useEffect, useRef } from "react";
import type { Theme } from "../hooks/useTheme";

interface NetworkCanvasProps {
  theme: Theme;
  subtle?: boolean;
}

interface Node {
  x: number;
  y: number;
  vx: number;
  vy: number;
  radius: number;
  pulsePhase: number;
}

interface Packet {
  fromIdx: number;
  toIdx: number;
  progress: number;
  speed: number;
}

export function NetworkCanvas({ theme, subtle = false }: NetworkCanvasProps) {
  const canvasRef = useRef<HTMLCanvasElement | null>(null);

  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    const ctx = canvas.getContext("2d");
    if (!ctx) return;

    let animationId = 0;
    let width = (canvas.width = window.innerWidth);
    let height = (canvas.height = window.innerHeight);

    const nodeCount = Math.min(48, Math.max(24, Math.floor((width * height) / 32000)));
    const nodes: Node[] = Array.from({ length: nodeCount }, () => ({
      x: Math.random() * width,
      y: Math.random() * height,
      vx: (Math.random() - 0.5) * 0.45,
      vy: (Math.random() - 0.5) * 0.45,
      radius: 2 + Math.random() * 2.2,
      pulsePhase: Math.random() * Math.PI * 2
    }));

    const packets: Packet[] = Array.from({ length: 12 }, () => ({
      fromIdx: Math.floor(Math.random() * nodeCount),
      toIdx: Math.floor(Math.random() * nodeCount),
      progress: Math.random(),
      speed: 0.008 + Math.random() * 0.012
    }));

    const handleResize = () => {
      if (!canvas) return;
      width = canvas.width = window.innerWidth;
      height = canvas.height = window.innerHeight;
    };
    window.addEventListener("resize", handleResize);

    const isDark = theme === "dark";
    const alphaScale = subtle ? 0.45 : 1;

    const render = (time: number) => {
      ctx.clearRect(0, 0, width, height);

      for (const node of nodes) {
        node.x += node.vx;
        node.y += node.vy;
        if (node.x < 0 || node.x > width) node.vx *= -1;
        if (node.y < 0 || node.y > height) node.vy *= -1;
      }

      const maxDist = 175;
      for (let i = 0; i < nodes.length; i++) {
        for (let j = i + 1; j < nodes.length; j++) {
          const dx = nodes[i].x - nodes[j].x;
          const dy = nodes[i].y - nodes[j].y;
          const dist = Math.hypot(dx, dy);
          if (dist < maxDist) {
            const lineAlpha = (1 - dist / maxDist) * (isDark ? 0.28 : 0.22) * alphaScale;
            ctx.strokeStyle = isDark
              ? `rgba(16, 185, 129, ${lineAlpha})`
              : `rgba(5, 150, 105, ${lineAlpha})`;
            ctx.lineWidth = 1;
            ctx.beginPath();
            ctx.moveTo(nodes[i].x, nodes[i].y);
            ctx.lineTo(nodes[j].x, nodes[j].y);
            ctx.stroke();
          }
        }
      }

      for (const pkt of packets) {
        const a = nodes[pkt.fromIdx];
        const b = nodes[pkt.toIdx];
        const dist = Math.hypot(a.x - b.x, a.y - b.y);
        pkt.progress += pkt.speed;
        if (pkt.progress >= 1 || dist > maxDist * 1.35 || pkt.fromIdx === pkt.toIdx) {
          pkt.fromIdx = Math.floor(Math.random() * nodes.length);
          let nearest = (pkt.fromIdx + 1) % nodes.length;
          let bestDist = Infinity;
          for (let k = 0; k < nodes.length; k++) {
            if (k === pkt.fromIdx) continue;
            const d = Math.hypot(nodes[pkt.fromIdx].x - nodes[k].x, nodes[pkt.fromIdx].y - nodes[k].y);
            if (d < bestDist) {
              bestDist = d;
              nearest = k;
            }
          }
          pkt.toIdx = nearest;
          pkt.progress = 0;
        } else {
          const px = a.x + (b.x - a.x) * pkt.progress;
          const py = a.y + (b.y - a.y) * pkt.progress;
          ctx.beginPath();
          ctx.arc(px, py, 2.5, 0, Math.PI * 2);
          ctx.fillStyle = isDark
            ? `rgba(52, 211, 153, ${0.9 * alphaScale})`
            : `rgba(5, 150, 105, ${0.85 * alphaScale})`;
          ctx.fill();
        }
      }

      for (const node of nodes) {
        const pulse = 0.65 + 0.35 * Math.sin(time * 0.0025 + node.pulsePhase);
        ctx.beginPath();
        ctx.arc(node.x, node.y, node.radius, 0, Math.PI * 2);
        ctx.fillStyle = isDark
          ? `rgba(16, 185, 129, ${(0.45 + 0.35 * pulse) * alphaScale})`
          : `rgba(5, 150, 105, ${(0.35 + 0.3 * pulse) * alphaScale})`;
        ctx.fill();
      }

      animationId = window.requestAnimationFrame(render);
    };

    animationId = window.requestAnimationFrame(render);
    return () => {
      window.cancelAnimationFrame(animationId);
      window.removeEventListener("resize", handleResize);
    };
  }, [theme, subtle]);

  return (
    <canvas
      ref={canvasRef}
      aria-hidden="true"
      className="pointer-events-none fixed inset-0 h-full w-full"
    />
  );
}
