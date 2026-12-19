import * as THREE from 'three';

function mulberry32(seed: number): () => number {
  let a = seed >>> 0;
  return () => {
    a |= 0;
    a = (a + 0x6d2b79f5) | 0;
    let t = Math.imul(a ^ (a >>> 15), 1 | a);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

function makeCanvas(w: number, h: number): [HTMLCanvasElement, CanvasRenderingContext2D] {
  const c = document.createElement('canvas');
  c.width = w;
  c.height = h;
  const ctx = c.getContext('2d');
  if (!ctx) throw new Error('2D context unavailable for procedural texture');
  return [c, ctx];
}

function finalizeTexture(
  canvas: HTMLCanvasElement,
  repeatX = 1,
  repeatY = 1,
  srgb = true,
): THREE.CanvasTexture {
  const tex = new THREE.CanvasTexture(canvas);
  tex.wrapS = THREE.RepeatWrapping;
  tex.wrapT = THREE.RepeatWrapping;
  tex.repeat.set(repeatX, repeatY);
  tex.anisotropy = 4;
  tex.colorSpace = srgb ? THREE.SRGBColorSpace : THREE.NoColorSpace;
  tex.needsUpdate = true;
  return tex;
}

export interface PainterlySurfaceMaps {
  map: THREE.CanvasTexture;
  bumpMap: THREE.CanvasTexture;
}

/**
 * Generates weathered Pacific Northwest timber plank albedo + bump textures
 * with painterly gouache grain streaks, knots, and salt-bleached seams.
 */
export function createDockPlankMaps(repeatX = 4, repeatY = 1): PainterlySurfaceMaps {
  const size = 256;
  const [albedo, actx] = makeCanvas(size, size);
  const [bump, bctx] = makeCanvas(size, size);
  const rand = mulberry32(4109);

  actx.fillStyle = '#564438';
  actx.fillRect(0, 0, size, size);
  bctx.fillStyle = '#888';
  bctx.fillRect(0, 0, size, size);

  const plankCount = 8;
  const plankH = size / plankCount;
  for (let p = 0; p < plankCount; p++) {
    const y0 = p * plankH;
    const shade = (rand() - 0.5) * 20;
    const r = Math.round(92 + shade);
    const g = Math.round(74 + shade * 0.9);
    const b = Math.round(62 + shade * 0.75);
    actx.fillStyle = `rgb(${r},${g},${b})`;
    actx.fillRect(0, y0 + 2, size, plankH - 3);

    // Painterly drybrush grain strokes
    for (let s = 0; s < 16; s++) {
      const sy = y0 + 4 + rand() * (plankH - 8);
      const sx = rand() * size;
      const len = 28 + rand() * 88;
      actx.fillStyle = rand() > 0.5 ? 'rgba(130,110,88,0.18)' : 'rgba(22,18,16,0.22)';
      actx.fillRect(sx, sy, len, 1.5 + rand() * 2);
      bctx.fillStyle = rand() > 0.5 ? 'rgba(180,180,180,0.22)' : 'rgba(60,60,60,0.25)';
      bctx.fillRect(sx, sy, len, 2);
    }

    // Greenish coastal moss flecks near seams
    if (rand() > 0.35) {
      actx.fillStyle = 'rgba(54, 78, 56, 0.28)';
      actx.beginPath();
      actx.ellipse(rand() * size, y0 + 3, 18 + rand() * 26, 3.5, 0, 0, Math.PI * 2);
      actx.fill();
    }

    // Dark plank seam + nails
    actx.fillStyle = '#191412';
    actx.fillRect(0, y0, size, 2.2);
    bctx.fillStyle = '#1c1c1c';
    bctx.fillRect(0, y0, size, 2.5);
  }

  return {
    map: finalizeTexture(albedo, repeatX, repeatY, true),
    bumpMap: finalizeTexture(bump, repeatX, repeatY, false),
  };
}

/** Wet coastal twilight sand & pebble beach gouache texture. */
export function createWetSandMaps(repeatX = 4, repeatY = 2): PainterlySurfaceMaps {
  const size = 256;
  const [albedo, actx] = makeCanvas(size, size);
  const [bump, bctx] = makeCanvas(size, size);
  const rand = mulberry32(8217);

  const grad = actx.createLinearGradient(0, 0, 0, size);
  grad.addColorStop(0, '#444e52');
  grad.addColorStop(0.55, '#555d5b');
  grad.addColorStop(1, '#374247');
  actx.fillStyle = grad;
  actx.fillRect(0, 0, size, size);

  bctx.fillStyle = '#808080';
  bctx.fillRect(0, 0, size, size);

  for (let i = 0; i < 420; i++) {
    const x = rand() * size;
    const y = rand() * size;
    const w = 10 + rand() * 44;
    const h = 2 + rand() * 5;
    actx.fillStyle = rand() > 0.5 ? 'rgba(92,102,98,0.14)' : 'rgba(20,25,28,0.16)';
    actx.beginPath();
    actx.ellipse(x, y, w, h, (rand() - 0.5) * 0.25, 0, Math.PI * 2);
    actx.fill();
    bctx.fillStyle = rand() > 0.5 ? 'rgba(155,155,155,0.2)' : 'rgba(85,85,85,0.2)';
    bctx.beginPath();
    bctx.ellipse(x, y, w * 0.6, h, 0, 0, Math.PI * 2);
    bctx.fill();
  }

  for (let i = 0; i < 140; i++) {
    const x = rand() * size;
    const y = rand() * size;
    const r = 1 + rand() * 2.8;
    actx.fillStyle = rand() > 0.4 ? 'rgba(116,120,114,0.45)' : 'rgba(30,32,34,0.5)';
    actx.beginPath();
    actx.arc(x, y, r, 0, Math.PI * 2);
    actx.fill();
  }

  return {
    map: finalizeTexture(albedo, repeatX, repeatY, true),
    bumpMap: finalizeTexture(bump, repeatX, repeatY, false),
  };
}

/** Mossy Pacific Northwest basalt rock / cliff / sea-cave stone gouache texture. */
export function createBasaltRockMaps(repeatX = 1, repeatY = 1): PainterlySurfaceMaps {
  const size = 256;
  const [albedo, actx] = makeCanvas(size, size);
  const [bump, bctx] = makeCanvas(size, size);
  const rand = mulberry32(3194);

  actx.fillStyle = '#2d3f48';
  actx.fillRect(0, 0, size, size);
  bctx.fillStyle = '#757575';
  bctx.fillRect(0, 0, size, size);

  for (let i = 0; i < 260; i++) {
    const x = rand() * size;
    const y = rand() * size;
    const rx = 18 + rand() * 44;
    const ry = 10 + rand() * 26;
    const rot = (rand() - 0.5) * 1.1;
    const light = rand();
    actx.fillStyle =
      light > 0.72
        ? 'rgba(84, 112, 124, 0.22)'
        : light > 0.35
          ? 'rgba(46, 66, 76, 0.28)'
          : 'rgba(22, 34, 42, 0.30)';
    actx.beginPath();
    actx.ellipse(x, y, rx, ry, rot, 0, Math.PI * 2);
    actx.fill();

    bctx.fillStyle = light > 0.5 ? 'rgba(185,185,185,0.18)' : 'rgba(55,55,55,0.22)';
    bctx.beginPath();
    bctx.ellipse(x, y, rx * 0.85, ry * 0.85, rot, 0, Math.PI * 2);
    bctx.fill();
  }

  // Mossy teal/olive accents in crevices
  for (let i = 0; i < 28; i++) {
    actx.fillStyle = 'rgba(46, 76, 62, 0.25)';
    actx.beginPath();
    actx.ellipse(rand() * size, rand() * size, 16 + rand() * 24, 6 + rand() * 12, rand(), 0, Math.PI * 2);
    actx.fill();
  }

  return {
    map: finalizeTexture(albedo, repeatX, repeatY, true),
    bumpMap: finalizeTexture(bump, repeatX, repeatY, false),
  };
}

/** Cobblestone Relay Viaduct road & bridge arch blocks. */
export function createCobbleMaps(repeatX = 4, repeatY = 2): PainterlySurfaceMaps {
  const size = 256;
  const [albedo, actx] = makeCanvas(size, size);
  const [bump, bctx] = makeCanvas(size, size);
  const rand = mulberry32(5521);

  actx.fillStyle = '#1b2226';
  actx.fillRect(0, 0, size, size);
  bctx.fillStyle = '#2c2c2c';
  bctx.fillRect(0, 0, size, size);

  const rows = 8;
  const cols = 6;
  const rh = size / rows;
  const cw = size / cols;
  for (let r = 0; r < rows; r++) {
    const off = (r % 2) * (cw * 0.5);
    for (let c = -1; c <= cols; c++) {
      const bx = c * cw + off + 2;
      const by = r * rh + 2;
      const v = Math.round(52 + rand() * 26);
      actx.fillStyle = `rgb(${v}, ${v + 6}, ${v + 12})`;
      actx.beginPath();
      actx.roundRect(bx, by, cw - 4, rh - 4, 6);
      actx.fill();

      const bv = Math.round(150 + rand() * 70);
      bctx.fillStyle = `rgb(${bv},${bv},${bv})`;
      bctx.beginPath();
      bctx.roundRect(bx + 1, by + 1, cw - 6, rh - 6, 5);
      bctx.fill();
    }
  }

  return {
    map: finalizeTexture(albedo, repeatX, repeatY, true),
    bumpMap: finalizeTexture(bump, repeatX, repeatY, false),
  };
}

/** Weathered Signal Bunker concrete walls with subtle salt/rust streaks. */
export function createConcreteMaps(repeatX = 2, repeatY = 2): PainterlySurfaceMaps {
  const size = 256;
  const [albedo, actx] = makeCanvas(size, size);
  const [bump, bctx] = makeCanvas(size, size);
  const rand = mulberry32(9903);

  actx.fillStyle = '#474f50';
  actx.fillRect(0, 0, size, size);
  bctx.fillStyle = '#888';
  bctx.fillRect(0, 0, size, size);

  for (let i = 0; i < 220; i++) {
    const x = rand() * size;
    const y = rand() * size;
    actx.fillStyle = rand() > 0.5 ? 'rgba(98,108,106,0.16)' : 'rgba(28,34,35,0.22)';
    actx.fillRect(x, y, 10 + rand() * 28, 6 + rand() * 18);
  }
  for (let i = 0; i < 18; i++) {
    const rx = rand() * size;
    const ry = rand() * size * 0.6;
    const rg = actx.createLinearGradient(rx, ry, rx, ry + 70);
    rg.addColorStop(0, 'rgba(116, 68, 44, 0.35)');
    rg.addColorStop(1, 'rgba(116, 68, 44, 0)');
    actx.fillStyle = rg;
    actx.fillRect(rx - 3, ry, 6 + rand() * 6, 70);
  }
  bctx.strokeStyle = 'rgba(40,40,40,0.45)';
  bctx.lineWidth = 2;
  bctx.strokeRect(2, 2, size - 4, size - 4);

  return {
    map: finalizeTexture(albedo, repeatX, repeatY, true),
    bumpMap: finalizeTexture(bump, repeatX, repeatY, false),
  };
}

/** Weathered dark painterly fabric texture for character coats & knitwear. */
export function createPainterlyFabricTexture(baseHex: string, seed = 101): THREE.CanvasTexture {
  const size = 128;
  const [canvas, ctx] = makeCanvas(size, size);
  const rand = mulberry32(seed);

  ctx.fillStyle = baseHex;
  ctx.fillRect(0, 0, size, size);

  for (let i = 0; i < 180; i++) {
    const x = rand() * size;
    const y = rand() * size;
    ctx.fillStyle = rand() > 0.5 ? 'rgba(255,255,255,0.06)' : 'rgba(0,0,0,0.08)';
    ctx.fillRect(x, y, 8 + rand() * 20, 2 + rand() * 3);
  }
  return finalizeTexture(canvas, 1, 1, true);
}

/** Solid gouache-shaded Pacific Northwest evergreen pine texture (no spiky alpha holes). */
export function createPineFoliageTexture(): THREE.CanvasTexture {
  const size = 256;
  const [canvas, ctx] = makeCanvas(size, size);
  const rand = mulberry32(6402);

  const grad = ctx.createLinearGradient(0, 0, 0, size);
  grad.addColorStop(0, '#2a4d42');
  grad.addColorStop(0.55, '#1d3a33');
  grad.addColorStop(1, '#122622');
  ctx.fillStyle = grad;
  ctx.fillRect(0, 0, size, size);

  for (let i = 0; i < 240; i++) {
    const x = rand() * size;
    const y = rand() * size;
    const len = 14 + rand() * 26;
    ctx.strokeStyle =
      rand() > 0.65 ? 'rgba(62, 110, 92, 0.38)' : 'rgba(12, 28, 24, 0.42)';
    ctx.lineWidth = 2.5;
    ctx.beginPath();
    ctx.moveTo(x, y);
    ctx.lineTo(x + (rand() - 0.5) * 14, y + len);
    ctx.stroke();
  }
  return finalizeTexture(canvas, 2, 2, true);
}

/**
 * High-res alpha-cutout Pacific Northwest mountain ridge & Douglas-fir tree-line silhouette
 * (`layerIdx` 0=distant hazy, 1=mid pine ridge, 2=near coastal conifer silhouette).
 */
export function createBackdropRidgeTexture(layerIdx: 0 | 1 | 2): THREE.CanvasTexture {
  const w = 1024;
  const h = 256;
  const [canvas, ctx] = makeCanvas(w, h);
  const rand = mulberry32(7100 + layerIdx * 97);

  ctx.clearRect(0, 0, w, h);

  const baseFill = layerIdx === 0 ? '#122833' : layerIdx === 1 ? '#0e222b' : '#091820';
  const hiFill = layerIdx === 0 ? '#1f4252' : layerIdx === 1 ? '#173642' : '#122a34';

  // Undulating coastal ridge spine
  const ridgeY = new Float32Array(w);
  const baseHeight = layerIdx === 0 ? 112 : layerIdx === 1 ? 132 : 154;
  for (let x = 0; x < w; x++) {
    const u = (x / w) * Math.PI * 2;
    const m =
      Math.sin(u * 2 + layerIdx) * 34 +
      Math.sin(u * 5 - layerIdx * 1.4) * 18 +
      Math.cos(u * 11 + layerIdx * 0.7) * 8;
    ridgeY[x] = Math.max(42, Math.min(h - 24, baseHeight + m));
  }

  const grad = ctx.createLinearGradient(0, 20, 0, h);
  grad.addColorStop(0, hiFill);
  grad.addColorStop(0.55, baseFill);
  grad.addColorStop(1, '#061117');
  ctx.fillStyle = grad;
  ctx.beginPath();
  ctx.moveTo(0, h);
  for (let x = 0; x < w; x++) ctx.lineTo(x, ridgeY[x]);
  ctx.lineTo(w, h);
  ctx.closePath();
  ctx.fill();

  // Dense Pacific Northwest Douglas-fir conifer silhouettes crowning the ridge
  const treeCount = layerIdx === 0 ? 64 : layerIdx === 1 ? 82 : 96;
  ctx.fillStyle = baseFill;
  for (let i = 0; i < treeCount; i++) {
    const tx = (i / treeCount) * w + (rand() - 0.5) * 10;
    const ix = Math.max(0, Math.min(w - 1, Math.round(tx)));
    const ty = ridgeY[ix];
    const th = (18 + rand() * 26) * (layerIdx === 2 ? 1.25 : layerIdx === 1 ? 1.05 : 0.85);
    const tw = th * (0.34 + rand() * 0.14);

    // 3 overlapping stepped evergreen tiers so spire tips read crisp & natural
    for (let tier = 0; tier < 3; tier++) {
      const topY = ty - th * (1 - tier * 0.24);
      const botY = ty - th * (0.48 - tier * 0.28) + 8;
      const hw = tw * (0.42 + tier * 0.34);
      ctx.beginPath();
      ctx.moveTo(tx, topY);
      ctx.lineTo(tx - hw, botY);
      ctx.lineTo(tx + hw, botY);
      ctx.closePath();
      ctx.fill();
    }
  }

  const tex = new THREE.CanvasTexture(canvas);
  tex.wrapS = THREE.RepeatWrapping;
  tex.wrapT = THREE.ClampToEdgeWrapping;
  tex.colorSpace = THREE.SRGBColorSpace;
  tex.needsUpdate = true;
  return tex;
}

/** Soft radial glowing sprite texture (`64x64`) for embers, fireflies, sparks & halos. */
export function createRadialSpriteTexture(): THREE.CanvasTexture {
  const size = 64;
  const [canvas, ctx] = makeCanvas(size, size);
  const g = ctx.createRadialGradient(size / 2, size / 2, 0, size / 2, size / 2, size / 2);
  g.addColorStop(0, 'rgba(255, 255, 255, 1.0)');
  g.addColorStop(0.28, 'rgba(255, 244, 215, 0.72)');
  g.addColorStop(0.62, 'rgba(255, 210, 150, 0.22)');
  g.addColorStop(1, 'rgba(255, 200, 120, 0.0)');
  ctx.fillStyle = g;
  ctx.fillRect(0, 0, size, size);
  const tex = new THREE.CanvasTexture(canvas);
  tex.colorSpace = THREE.SRGBColorSpace;
  tex.needsUpdate = true;
  return tex;
}

/** Weathered hand-painted wooden trail directional board texture (`← FERRY COVE` / `SEA CAVES →`). */
export function createSignboardTexture(label: string, tintHex = '#6c5838'): THREE.CanvasTexture {
  const w = 256;
  const h = 64;
  const [canvas, ctx] = makeCanvas(w, h);
  const rand = mulberry32(label.length * 419);

  ctx.fillStyle = tintHex;
  ctx.fillRect(0, 0, w, h);
  for (let i = 0; i < 24; i++) {
    ctx.fillStyle = rand() > 0.5 ? 'rgba(255,240,210,0.08)' : 'rgba(20,16,10,0.16)';
    ctx.fillRect(0, rand() * h, w, 2 + rand() * 3);
  }
  ctx.strokeStyle = '#241b12';
  ctx.lineWidth = 4;
  ctx.strokeRect(2, 2, w - 4, h - 4);

  ctx.fillStyle = '#efe6cc';
  ctx.font = '700 22px sans-serif';
  ctx.textAlign = 'center';
  ctx.textBaseline = 'middle';
  ctx.fillText(label, w / 2, h / 2 + 1);

  const tex = new THREE.CanvasTexture(canvas);
  tex.colorSpace = THREE.SRGBColorSpace;
  tex.needsUpdate = true;
  return tex;
}

/** 1947 Military olive-drab analog reel-to-reel panel with dual warm-amber VU meters & toggles. */
export function createTapeConsoleTexture(): THREE.CanvasTexture {
  const size = 256;
  const [canvas, ctx] = makeCanvas(size, size);

  ctx.fillStyle = '#333b35';
  ctx.fillRect(0, 0, size, size);
  ctx.strokeStyle = '#1b201d';
  ctx.lineWidth = 6;
  ctx.strokeRect(4, 4, size - 8, size - 8);

  // Dual glowing warm-amber VU meters
  for (const mx of [44, 146]) {
    const grad = ctx.createRadialGradient(mx + 33, 52, 4, mx + 33, 52, 42);
    grad.addColorStop(0, '#ffd87a');
    grad.addColorStop(1, '#9c5a18');
    ctx.fillStyle = grad;
    ctx.beginPath();
    ctx.roundRect(mx, 28, 66, 44, 6);
    ctx.fill();
    ctx.strokeStyle = '#181c1a';
    ctx.lineWidth = 3;
    ctx.stroke();

    // Scale arc & needle
    ctx.strokeStyle = '#241508';
    ctx.lineWidth = 2;
    ctx.beginPath();
    ctx.arc(mx + 33, 66, 26, -Math.PI * 0.82, -Math.PI * 0.18);
    ctx.stroke();
    ctx.beginPath();
    ctx.moveTo(mx + 33, 68);
    ctx.lineTo(mx + 46, 36);
    ctx.stroke();
  }

  // Brass toggle switches & patch bay jacks along lower rack
  for (let i = 0; i < 6; i++) {
    const x = 32 + i * 38;
    ctx.fillStyle = '#8b948e';
    ctx.beginPath();
    ctx.arc(x, 198, 6, 0, Math.PI * 2);
    ctx.fill();
    ctx.fillStyle = i % 2 === 0 ? '#d8a648' : '#38f2c8';
    ctx.beginPath();
    ctx.arc(x, 224, 3.5, 0, Math.PI * 2);
    ctx.fill();
  }

  const tex = new THREE.CanvasTexture(canvas);
  tex.colorSpace = THREE.SRGBColorSpace;
  tex.needsUpdate = true;
  return tex;
}

/**
 * Creates a stylized painterly StandardMaterial with subtle cool-shadow / warm-rim
 * Fresnel accent so 3D diorama meshes match hand-painted coastal illustration craft.
 */
export function createPainterlyMaterial(params: {
  color?: THREE.ColorRepresentation;
  map?: THREE.Texture;
  bumpMap?: THREE.Texture;
  bumpScale?: number;
  roughness?: number;
  metalness?: number;
  rimColor?: THREE.ColorRepresentation;
  rimStrength?: number;
  emissive?: THREE.ColorRepresentation;
  emissiveIntensity?: number;
  transparent?: boolean;
  opacity?: number;
  side?: THREE.Side;
}): THREE.MeshStandardMaterial {
  const mat = new THREE.MeshStandardMaterial({
    color: params.color ?? 0xffffff,
    map: params.map ?? null,
    bumpMap: params.bumpMap ?? null,
    bumpScale: params.bumpScale ?? 0.04,
    roughness: params.roughness ?? 0.86,
    metalness: params.metalness ?? 0.06,
    emissive: params.emissive ?? 0x000000,
    emissiveIntensity: params.emissiveIntensity ?? 1.0,
    transparent: params.transparent ?? false,
    opacity: params.opacity ?? 1.0,
    side: params.side ?? THREE.FrontSide,
  });

  const rimCol = new THREE.Color(params.rimColor ?? 0x62a8be);
  const rimStr = params.rimStrength ?? 0.24;
  mat.onBeforeCompile = (shader) => {
    shader.uniforms.uRimColor = { value: rimCol };
    shader.uniforms.uRimStrength = { value: rimStr };
    shader.fragmentShader =
      `uniform vec3 uRimColor;\nuniform float uRimStrength;\n` +
      shader.fragmentShader.replace(
        '#include <dithering_fragment>',
        `
        vec3 viewDirNorm = normalize(vViewPosition);
        float fresnel = pow(1.0 - max(0.0, dot(normalize(vNormal), viewDirNorm)), 3.2);
        gl_FragColor.rgb += uRimColor * fresnel * uRimStrength;
        #include <dithering_fragment>
        `,
      );
  };
  mat.customProgramCacheKey = () => `painterly_${rimCol.getHexString()}_${rimStr.toFixed(2)}`;
  return mat;
}
