#!/usr/bin/env python3
"""Generates the KuduCash logo SVGs in this folder.

kuducash-mark.svg: the mark (a kudu's head on a gold coin), 512x512.
kuducash-logo.svg: the mark with the name beside it.

Run `just brand` afterwards to render the app icons and favicons from the mark.
"""
import math
import re
from pathlib import Path

HERE = Path(__file__).resolve().parent

# Spiral horn: axis from base to tip, lateral sine oscillation that shrinks; width tapers.
def horn(base, tip, twists=2.5, amp=26, w0=30, w1=5, n=80, side=1):
    bx,by=base; tx,ty=tip
    dx,dy=tx-bx,ty-by; L=math.hypot(dx,dy); ux,uy=dx/L,dy/L; nx,ny=-uy,ux
    left=[]
    for i in range(n+1):
        t=i/n
        # outward bow so horns flare like a lyre
        bow=math.sin(t*math.pi)*46*side
        off=amp*(1-0.45*t)*math.sin(t*twists*2*math.pi)*side+bow
        cx=bx+dx*t+nx*off; cy=by+dy*t+ny*off
        w=(w0+(w1-w0)*t**0.9)/2
        left.append((cx,cy,w))
    # offset polyline using finite-difference normals
    L1=[];R1=[]
    for i,(x,y,w) in enumerate(left):
        a=left[max(i-1,0)]; b=left[min(i+1,n)]
        tx_,ty_=b[0]-a[0],b[1]-a[1]; l=math.hypot(tx_,ty_) or 1
        px,py=-ty_/l,tx_/l
        L1.append((x+px*w,y+py*w)); R1.append((x-px*w,y-py*w))
    poly=L1+R1[::-1]
    d="M"+" L".join(f"{x:.1f} {y:.1f}" for x,y in poly)+" Z"
    return d

lh=horn((236,218),(130,44),twists=2.25,amp=30,w0=44,w1=3,side=-1)
def mirror(d): return re.sub(r'(-?\d+\.?\d*) (-?\d+\.?\d*)',lambda m:f"{512-float(m.group(1)):.1f} {m.group(2)}",d)
rh=mirror(lh)
TEAL_D="#0b5866"; TEAL="#0e6a7b"; TEAL_K="#24505a"; GOLD="#e0b24a"; GOLD_D="#8a6200"; CREAM="#fdf3dc"; SOFT="#f4e2b8"; GOLD_L="#ecc76e"
# reeded coin edge
ticks="".join(
  f'<line x1="{256+212*math.cos(a):.1f}" y1="{288+212*math.sin(a):.1f}" x2="{256+198*math.cos(a):.1f}" y2="{288+198*math.sin(a):.1f}"/>'
  for a in [i*2*math.pi/72 for i in range(72)])
face="M256 194 C306 194 326 222 324 260 C322 302 304 346 296 386 C290 418 276 436 256 436 C236 436 222 418 216 386 C208 346 190 302 188 260 C186 222 206 194 256 194 Z"
lear="M206 246 C176 206 120 196 84 210 C100 250 152 276 204 274 Z"
rear=mirror(lear)
learin="M196 252 C172 226 134 216 108 220 C124 246 160 262 194 264 Z"
rearin=mirror(learin)
chev="M230 242 C242 255 250 259 256 259 C262 259 270 255 282 242 C276 259 266 268 256 269 C246 268 236 259 230 242 Z"
eye="M-15 1 C-15 -10 4 -13 13 -3 C14 8 -6 13 -15 1 Z"
mark=f'''
  <defs>
    <radialGradient id="coin" cx=".36" cy=".28" r=".85"><stop offset="0" stop-color="#f6d98c"/><stop offset=".55" stop-color="{GOLD}"/><stop offset="1" stop-color="#c08d2a"/></radialGradient>
    <radialGradient id="coinIn" cx=".4" cy=".3" r=".8"><stop offset="0" stop-color="#f3d488"/><stop offset="1" stop-color="#d9a640"/></radialGradient>
    <linearGradient id="hg" x1="0" y1="1" x2="0" y2="0"><stop offset="0" stop-color="{TEAL_K}"/><stop offset=".7" stop-color="#2f5f68"/><stop offset="1" stop-color="{CREAM}"/></linearGradient>
    <linearGradient id="faceG" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#1b8193"/><stop offset=".6" stop-color="{TEAL}"/><stop offset="1" stop-color="#0c5f6e"/></linearGradient>
    <radialGradient id="faceHi" cx=".45" cy=".22" r=".45"><stop offset="0" stop-color="#7cc8d5" stop-opacity=".45"/><stop offset="1" stop-color="#7cc8d5" stop-opacity="0"/></radialGradient>
    <linearGradient id="earG" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#16788a"/><stop offset="1" stop-color="{TEAL_D}"/></linearGradient>
    <radialGradient id="eyeG" cx=".55" cy=".35" r=".7"><stop offset="0" stop-color="#2a4f57"/><stop offset="1" stop-color="#0d2226"/></radialGradient>
    <radialGradient id="noseG" cx=".5" cy=".35" r=".7"><stop offset="0" stop-color="#3a6b74"/><stop offset="1" stop-color="#17343a"/></radialGradient>
    <filter id="shadow" x="-20%" y="-20%" width="140%" height="140%"><feDropShadow dx="0" dy="6" stdDeviation="8" flood-color="#5a3d00" flood-opacity=".35"/></filter>
    <filter id="coinShadow" x="-10%" y="-10%" width="120%" height="125%"><feDropShadow dx="0" dy="5" stdDeviation="6" flood-color="#000" flood-opacity=".22"/></filter>
    <filter id="soft"><feGaussianBlur stdDeviation="1.2"/></filter>
  </defs>
  <g transform="translate(256 256) scale(.95) translate(-256 -262)">
  <circle cx="256" cy="288" r="220" fill="url(#coin)" filter="url(#coinShadow)"/>
  <g stroke="{GOLD_D}" stroke-width="3" stroke-linecap="round" opacity=".22">{ticks}</g>
  <circle cx="256" cy="288" r="191" fill="#b98522" opacity=".25" filter="url(#soft)"/>
  <circle cx="256" cy="290" r="188" fill="url(#coinIn)"/>
  <path d="M110 220 A160 160 0 0 1 300 118" fill="none" stroke="#fff6dc" stroke-width="10" stroke-linecap="round" opacity=".35" filter="url(#soft)"/>
  <g filter="url(#shadow)">
  <path d="{lh}" fill="url(#hg)"/>
  <path d="{rh}" fill="url(#hg)"/>
  <path d="{lear}" fill="url(#earG)"/>
  <path d="{rear}" fill="url(#earG)"/>
  <path d="{learin}" fill="{TEAL_K}" opacity=".4"/>
  <path d="{rearin}" fill="{TEAL_K}" opacity=".4"/>
  <path d="{face}" fill="url(#faceG)"/>
  </g>
  <path d="{face}" fill="url(#faceHi)"/>
  <path d="{chev}" fill="{SOFT}" opacity=".8"/>
  <g transform="translate(205 262) rotate(-8) scale(1.3 1.5)">
    <path d="{eye}" transform="scale(1.22)" fill="#f4e2b8" opacity=".2"/>
    <path d="{eye}" fill="url(#eyeG)"/>
    <circle cx="-4" cy="-4" r="4" fill="#fffaf0" opacity=".95"/>
    <circle cx="4" cy="3" r="1.7" fill="#fffaf0" opacity=".55"/>
  </g>
  <g transform="translate(307 262) scale(-1 1) rotate(-8) scale(1.3 1.5)">
    <path d="{eye}" transform="scale(1.22)" fill="#f4e2b8" opacity=".2"/>
    <path d="{eye}" fill="url(#eyeG)"/>
    <circle cx="2" cy="-4" r="4" fill="#fffaf0" opacity=".95"/>
    <circle cx="-5" cy="3" r="1.7" fill="#fffaf0" opacity=".55"/>
  </g>
  <ellipse cx="256" cy="414" rx="22" ry="17" fill="url(#noseG)" opacity=".85"/>
  <ellipse cx="250" cy="407" rx="7" ry="3.5" fill="#fff" opacity=".18"/>
  </g>
'''
svg=lambda w,h,body,title: f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {w} {h}" role="img" aria-labelledby="t"><title id="t">{title}</title>{body}</svg>\n'
open(HERE/'kuducash-mark.svg','w').write(svg(512,512,mark,"KuduCash"))
word=f'''<g>{mark}</g>
  <text x="560" y="345" font-family="Inter, 'Segoe UI', system-ui, sans-serif" font-size="190" font-weight="700" letter-spacing="-4"><tspan fill="{TEAL}">Kudu</tspan><tspan fill="#a57a1c">Cash</tspan></text>'''
open(HERE/'kuducash-logo.svg','w').write(svg(1600,512,word,"KuduCash"))
