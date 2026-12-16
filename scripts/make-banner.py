#!/usr/bin/env python3
"""Generates assets/brand/banner.svg (dark editorial dot-matrix banner)."""
from pathlib import Path

PATTERNS = [
    [0b11110, 0b10001, 0b10001, 0b10001, 0b11110],  # O
    [0b11110, 0b10000, 0b11110, 0b10000, 0b11110],  # R
    [0b10001, 0b10001, 0b10001, 0b10001, 0b11111],  # I
    [0b11110, 0b10001, 0b10001, 0b10001, 0b11110],  # O
    [0b11110, 0b10010, 0b10100, 0b11000, 0b11111],  # N
]

W, H = 1280, 320
DOT, GAP = 13.0, 8.0
CELL = DOT + GAP
LETTER_SPACING = 42.0
LETTER_W = 5 * CELL - GAP
TOTAL_W = len(PATTERNS) * LETTER_W + (len(PATTERNS) - 1) * LETTER_SPACING
OX = (W - TOTAL_W) / 2.0
OY = 86.0

dots = []
for ci, pat in enumerate(PATTERNS):
    lx = OX + ci * (LETTER_W + LETTER_SPACING)
    for row in range(5):
        bits = pat[row]
        for col in range(5):
            if bits & (1 << (4 - col)):
                cx = lx + col * CELL + DOT / 2.0
                cy = OY + row * CELL + DOT / 2.0
                dots.append(f'<circle cx="{cx:.1f}" cy="{cy:.1f}" r="{DOT / 2:.1f}"/>')

svg = f"""<svg xmlns="http://www.w3.org/2000/svg" width="{W}" height="{H}" viewBox="0 0 {W} {H}" role="img" aria-label="ORION — generative art studio">
  <defs>
    <radialGradient id="bg" cx="50%" cy="38%" r="75%">
      <stop offset="0%" stop-color="#10141C"/>
      <stop offset="60%" stop-color="#0A0A0C"/>
      <stop offset="100%" stop-color="#060608"/>
    </radialGradient>
    <pattern id="grid" width="32" height="32" patternUnits="userSpaceOnUse">
      <circle cx="16" cy="16" r="1" fill="#9AD4FF" opacity="0.07"/>
    </pattern>
    <filter id="glow" x="-30%" y="-60%" width="160%" height="220%">
      <feGaussianBlur stdDeviation="7" result="blur"/>
      <feMerge>
        <feMergeNode in="blur"/>
        <feMergeNode in="SourceGraphic"/>
      </feMerge>
    </filter>
    <linearGradient id="accent" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#D6ECFF"/>
      <stop offset="100%" stop-color="#9AD4FF"/>
    </linearGradient>
  </defs>
  <rect width="{W}" height="{H}" rx="18" fill="url(#bg)"/>
  <rect width="{W}" height="{H}" rx="18" fill="url(#grid)"/>
  <rect x="1" y="1" width="{W - 2}" height="{H - 2}" rx="17" fill="none" stroke="#9AD4FF" stroke-opacity="0.18"/>
  <g fill="url(#accent)" filter="url(#glow)">
    {chr(10).join("    " + d for d in dots)}
  </g>
  <text x="{W / 2:.0f}" y="242" text-anchor="middle" font-family="ui-monospace, SFMono-Regular, Menlo, monospace" font-size="22" letter-spacing="7" fill="#E8EEF7">GENERATIVE ART STUDIO</text>
  <text x="{W / 2:.0f}" y="276" text-anchor="middle" font-family="ui-monospace, SFMono-Regular, Menlo, monospace" font-size="13" letter-spacing="3" fill="#8C93A3">OFFLINE · MACOS FIRST · RUST · 7 ESTILOS · 7 FORMATOS DE EXPORT</text>
</svg>
"""

out = Path(__file__).resolve().parent.parent / "assets" / "brand" / "banner.svg"
out.write_text(svg, encoding="utf-8")
print(f"banner: {out} ({out.stat().st_size} bytes)")
