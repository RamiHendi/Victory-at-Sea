import * as THREE from 'three';
import { GRID_SIZE, PlayerColor, ROW_LABELS, ShipType } from './engine';

export const CELL_SIZE = 0.72;
export const BOARD_SPAN = GRID_SIZE * CELL_SIZE; // 7.2
export const LID_TILT_RAD = THREE.MathUtils.degToRad(-12);

export interface ConsoleVisualPalette {
  shellHex: number;
  shellDarkHex: number;
  trayHex: number;
  gridBg: string;
  gridLine: string;
  labelColor: string;
  radarAccent: string;
}

export const CONSOLE_PALETTES: Record<PlayerColor, ConsoleVisualPalette> = {
  Blue: {
    shellHex: 0x1a5ec0,
    shellDarkHex: 0x103b7c,
    trayHex: 0x144998,
    gridBg: '#0b2f63',
    gridLine: 'rgba(155, 212, 255, 0.58)',
    labelColor: '#eff6ff',
    radarAccent: 'rgba(96, 205, 255, 0.28)',
  },
  Red: {
    shellHex: 0xc22632,
    shellDarkHex: 0x7b141d,
    trayHex: 0x981c26,
    gridBg: '#46121c',
    gridLine: 'rgba(255, 178, 184, 0.54)',
    labelColor: '#fff1f2',
    radarAccent: 'rgba(252, 165, 165, 0.24)',
  },
};

/**
 * Generates crisp, high-anisotropy CanvasTexture for a 10x10 Battleship grid
 * with A-J row headers, 1-10 column headers, and recessed socket markings.
 */
export function createGridTexture(
  color: PlayerColor,
  kind: 'ocean' | 'radar',
  maxAnisotropy: number
): THREE.CanvasTexture {
  const size = 1024;
  const canvas = document.createElement('canvas');
  canvas.width = size;
  canvas.height = size;
  const ctx = canvas.getContext('2d')!;
  const pal = CONSOLE_PALETTES[color];

  const grad = ctx.createLinearGradient(0, 0, size, size);
  if (kind === 'ocean') {
    grad.addColorStop(0, color === 'Blue' ? '#0b3268' : '#351019');
    grad.addColorStop(1, color === 'Blue' ? '#12468a' : '#511926');
  } else {
    grad.addColorStop(0, color === 'Blue' ? '#092954' : '#2f0e16');
    grad.addColorStop(1, color === 'Blue' ? '#103c78' : '#471622');
  }
  ctx.fillStyle = grad;
  ctx.fillRect(0, 0, size, size);

  const margin = 76;
  const gridSpan = size - margin * 1.45;
  const cell = gridSpan / GRID_SIZE;
  const startX = margin;
  const startY = margin;

  if (kind === 'radar') {
    ctx.strokeStyle = pal.radarAccent;
    ctx.lineWidth = 2.5;
    const cx = startX + gridSpan * 0.5;
    const cy = startY + gridSpan * 0.5;
    for (let r = 1; r <= 4; r++) {
      ctx.beginPath();
      ctx.arc(cx, cy, (gridSpan * 0.48 * r) / 4, 0, Math.PI * 2);
      ctx.stroke();
    }
    // Crosshair diagonals
    ctx.beginPath();
    ctx.moveTo(startX, cy);
    ctx.lineTo(startX + gridSpan, cy);
    ctx.moveTo(cx, startY);
    ctx.lineTo(cx, startY + gridSpan);
    ctx.stroke();
  } else {
    ctx.strokeStyle = 'rgba(186, 224, 255, 0.11)';
    ctx.lineWidth = 3;
    for (let y = startY; y < startY + gridSpan; y += 22) {
      ctx.beginPath();
      for (let x = startX; x <= startX + gridSpan; x += 28) {
        const wy = y + Math.sin(x * 0.03 + y * 0.05) * 4;
        if (x === startX) ctx.moveTo(x, wy);
        else ctx.lineTo(x, wy);
      }
      ctx.stroke();
    }
  }

  ctx.strokeStyle = pal.gridLine;
  ctx.lineWidth = 2.5;
  for (let i = 0; i <= GRID_SIZE; i++) {
    const x = startX + i * cell;
    const y = startY + i * cell;
    ctx.beginPath();
    ctx.moveTo(x, startY);
    ctx.lineTo(x, startY + gridSpan);
    ctx.stroke();

    ctx.beginPath();
    ctx.moveTo(startX, y);
    ctx.lineTo(startX + gridSpan, y);
    ctx.stroke();
  }

  ctx.strokeStyle = pal.labelColor;
  ctx.globalAlpha = 0.78;
  ctx.lineWidth = 4;
  ctx.strokeRect(startX, startY, gridSpan, gridSpan);
  ctx.globalAlpha = 1;

  for (let r = 0; r < GRID_SIZE; r++) {
    for (let c = 0; c < GRID_SIZE; c++) {
      const cx = startX + (c + 0.5) * cell;
      const cy = startY + (r + 0.5) * cell;
      ctx.fillStyle = 'rgba(2, 8, 18, 0.65)';
      ctx.beginPath();
      ctx.arc(cx, cy, cell * 0.145, 0, Math.PI * 2);
      ctx.fill();

      ctx.strokeStyle = 'rgba(255, 255, 255, 0.24)';
      ctx.lineWidth = 1.6;
      ctx.beginPath();
      ctx.arc(cx, cy, cell * 0.16, 0, Math.PI * 2);
      ctx.stroke();
    }
  }

  ctx.fillStyle = pal.labelColor;
  ctx.font = '700 34px "Barlow Condensed", sans-serif';
  ctx.textAlign = 'center';
  ctx.textBaseline = 'middle';

  for (let c = 0; c < GRID_SIZE; c++) {
    const cx = startX + (c + 0.5) * cell;
    ctx.fillText(String(c + 1), cx, startY * 0.52);
  }
  for (let r = 0; r < GRID_SIZE; r++) {
    const cy = startY + (r + 0.5) * cell;
    ctx.fillText(ROW_LABELS[r], startX * 0.5, cy);
  }

  const texture = new THREE.CanvasTexture(canvas);
  texture.colorSpace = THREE.SRGBColorSpace;
  texture.anisotropy = Math.min(maxAnisotropy, 16);
  texture.needsUpdate = true;
  return texture;
}

/** Procedural flight deck CanvasTexture for the Aircraft Carrier */
let cachedCarrierDeckTex: THREE.CanvasTexture | null = null;
function getCarrierDeckTexture(): THREE.CanvasTexture {
  if (cachedCarrierDeckTex) return cachedCarrierDeckTex;
  const canvas = document.createElement('canvas');
  canvas.width = 1024;
  canvas.height = 256;
  const ctx = canvas.getContext('2d')!;

  // Non-skid naval asphalt grey base
  ctx.fillStyle = '#3c4654';
  ctx.fillRect(0, 0, 1024, 256);

  // Subtle steel deck panel seams
  ctx.strokeStyle = 'rgba(15, 23, 42, 0.32)';
  ctx.lineWidth = 2;
  for (let x = 0; x <= 1024; x += 64) {
    ctx.beginPath();
    ctx.moveTo(x, 0);
    ctx.lineTo(x, 256);
    ctx.stroke();
  }

  // Yellow perimeter foul lines
  ctx.strokeStyle = '#eab308';
  ctx.lineWidth = 5;
  ctx.strokeRect(18, 16, 988, 224);

  // Angled landing runway stripes (classic Nimitz / Midway look)
  ctx.save();
  ctx.translate(450, 120);
  ctx.rotate(-0.11);
  ctx.strokeStyle = '#f8fafc';
  ctx.lineWidth = 6;
  ctx.beginPath();
  ctx.moveTo(-360, -44);
  ctx.lineTo(310, -44);
  ctx.moveTo(-360, 44);
  ctx.lineTo(310, 44);
  ctx.stroke();

  // Dashed runway centerline
  ctx.setLineDash([28, 22]);
  ctx.strokeStyle = '#f8fafc';
  ctx.lineWidth = 5;
  ctx.beginPath();
  ctx.moveTo(-350, 0);
  ctx.lineTo(300, 0);
  ctx.stroke();
  ctx.setLineDash([]);

  // Arresting wires
  ctx.strokeStyle = '#1e293b';
  ctx.lineWidth = 3;
  for (let wx = -280; wx <= -190; wx += 30) {
    ctx.beginPath();
    ctx.moveTo(wx, -40);
    ctx.lineTo(wx, 40);
    ctx.stroke();
  }
  ctx.restore();

  // Forward catapult tracks
  ctx.strokeStyle = '#cbd5e1';
  ctx.lineWidth = 3;
  ctx.beginPath();
  ctx.moveTo(680, 96);
  ctx.lineTo(975, 96);
  ctx.moveTo(680, 158);
  ctx.lineTo(975, 158);
  ctx.stroke();

  // Hull designation number "68" near bow
  ctx.fillStyle = '#f8fafc';
  ctx.font = '800 58px "Barlow Condensed", sans-serif';
  ctx.textAlign = 'center';
  ctx.textBaseline = 'middle';
  ctx.fillText('68', 910, 128);

  const tex = new THREE.CanvasTexture(canvas);
  tex.colorSpace = THREE.SRGBColorSpace;
  tex.anisotropy = 8;
  tex.needsUpdate = true;
  cachedCarrierDeckTex = tex;
  return tex;
}

/**
 * Shared LatheGeometry for the iconic mushroom-head plastic Battleship peg.
 */
export function createPegGeometry(): THREE.LatheGeometry {
  const pts: THREE.Vector2[] = [
    new THREE.Vector2(0.01, -0.18),
    new THREE.Vector2(0.06, -0.16),
    new THREE.Vector2(0.075, 0.08),
    new THREE.Vector2(0.118, 0.12),
    new THREE.Vector2(0.118, 0.17),
    new THREE.Vector2(0.085, 0.19),
    new THREE.Vector2(0.148, 0.28),
    new THREE.Vector2(0.158, 0.35),
    new THREE.Vector2(0.122, 0.42),
    new THREE.Vector2(0.05, 0.455),
    new THREE.Vector2(0.0, 0.46),
  ];
  const geo = new THREE.LatheGeometry(pts, 24);
  geo.computeVertexNormals();
  return geo;
}

export interface PegMaterials {
  pending: THREE.MeshPhysicalMaterial;
  hit: THREE.MeshPhysicalMaterial;
  miss: THREE.MeshPhysicalMaterial;
}

export function createPegMaterials(): PegMaterials {
  return {
    pending: new THREE.MeshPhysicalMaterial({
      color: 0xdbe4ef,
      roughness: 0.22,
      metalness: 0.08,
      clearcoat: 0.4,
      transparent: true,
      opacity: 0.56,
      emissive: 0x64748b,
      emissiveIntensity: 0.28,
      depthWrite: false,
    }),
    hit: new THREE.MeshPhysicalMaterial({
      color: 0xe61c2e,
      roughness: 0.18,
      metalness: 0.05,
      clearcoat: 0.85,
      clearcoatRoughness: 0.12,
      emissive: 0x7f1d1d,
      emissiveIntensity: 0.32,
    }),
    miss: new THREE.MeshPhysicalMaterial({
      color: 0xf8fafc,
      roughness: 0.18,
      metalness: 0.04,
      clearcoat: 0.85,
      clearcoatRoughness: 0.14,
      emissive: 0x1e293b,
      emissiveIntensity: 0.06,
    }),
  };
}

/** Helper to construct a realistic multi-barrel naval gun turret (Battleship triple, Cruiser twin, Destroyer single) */
function createNavalTurret(
  barrels: 1 | 2 | 3,
  scale: number,
  facingDir: 1 | -1,
  armorMat: THREE.Material,
  gunMetalMat: THREE.Material,
  castShadow: boolean
): THREE.Group {
  const turret = new THREE.Group();

  // Cylindrical armored barbette base
  const barbette = new THREE.Mesh(
    new THREE.CylinderGeometry(0.11 * scale, 0.125 * scale, 0.065 * scale, 16),
    armorMat
  );
  barbette.position.y = 0.032 * scale;
  barbette.castShadow = castShadow;
  turret.add(barbette);

  // Sloped armored turret gunhouse
  const house = new THREE.Mesh(
    new THREE.BoxGeometry(0.21 * scale, 0.095 * scale, 0.18 * scale),
    armorMat
  );
  house.position.set(-facingDir * 0.015 * scale, 0.1 * scale, 0);
  house.castShadow = castShadow;
  turret.add(house);

  // Sloped glacis front plate
  const frontFace = new THREE.Mesh(
    new THREE.BoxGeometry(0.07 * scale, 0.08 * scale, 0.165 * scale),
    armorMat
  );
  frontFace.position.set(facingDir * 0.1 * scale, 0.092 * scale, 0);
  frontFace.rotation.z = -facingDir * 0.25;
  turret.add(frontFace);

  // Rangefinder ears on sides of turret
  const ears = new THREE.Mesh(
    new THREE.CylinderGeometry(0.018 * scale, 0.018 * scale, 0.22 * scale, 8),
    gunMetalMat
  );
  ears.rotation.x = Math.PI / 2;
  ears.position.set(-facingDir * 0.04 * scale, 0.12 * scale, 0);
  turret.add(ears);

  // Individual elevated cannon barrels
  const offsets =
    barrels === 3
      ? [-0.048 * scale, 0, 0.048 * scale]
      : barrels === 2
        ? [-0.034 * scale, 0.034 * scale]
        : [0];

  const barrelLen = (barrels === 3 ? 0.34 : barrels === 2 ? 0.28 : 0.24) * scale;
  const barrelRadius = (barrels === 3 ? 0.013 : 0.011) * scale;

  for (const zOff of offsets) {
    const barrel = new THREE.Mesh(
      new THREE.CylinderGeometry(barrelRadius * 0.8, barrelRadius * 1.15, barrelLen, 8),
      gunMetalMat
    );
    barrel.rotation.z = Math.PI / 2 - facingDir * 0.15;
    barrel.position.set(
      facingDir * (0.11 * scale + barrelLen * 0.45),
      0.115 * scale + barrelLen * 0.07,
      zOff
    );
    barrel.castShadow = castShadow;
    turret.add(barrel);
  }

  return turret;
}

/** Helper to build a miniature parked carrier fighter jet for the Aircraft Carrier deck */
function createMiniFighterJet(bodyMat: THREE.Material, darkMat: THREE.Material): THREE.Group {
  const jet = new THREE.Group();
  const fuselage = new THREE.Mesh(new THREE.ConeGeometry(0.028, 0.19, 6), bodyMat);
  fuselage.rotation.z = -Math.PI / 2;
  jet.add(fuselage);

  const wings = new THREE.Mesh(new THREE.BoxGeometry(0.07, 0.008, 0.16), bodyMat);
  wings.position.set(-0.02, 0, 0);
  jet.add(wings);

  const tail = new THREE.Mesh(new THREE.BoxGeometry(0.035, 0.032, 0.008), darkMat);
  tail.position.set(-0.075, 0.018, 0);
  jet.add(tail);

  return jet;
}

/**
 * Helper to create a sculpted flared naval hull with anti-fouling crimson waterline keel band.
 */
function createSculptedWarshipHull(
  totalLen: number,
  beam: number,
  hullHeight: number,
  hullMat: THREE.Material,
  keelMat: THREE.Material,
  deckMat: THREE.Material,
  castShadow: boolean,
  isGhost: boolean,
  bluntStern = false
): THREE.Group {
  const hullGroup = new THREE.Group();
  const halfL = totalLen * 0.5;
  const halfB = beam * 0.5;

  const makeHullShape = (scaleW: number, scaleL: number) => {
    const s = new THREE.Shape();
    const l = halfL * scaleL;
    const b = halfB * scaleW;
    if (bluntStern) {
      s.moveTo(-l, -b * 0.72);
      s.lineTo(l * 0.58, -b);
      s.quadraticCurveTo(l * 0.9, -b * 0.52, l, 0);
      s.quadraticCurveTo(l * 0.9, b * 0.52, l * 0.58, b);
      s.lineTo(-l, b * 0.72);
      s.lineTo(-l, -b * 0.72);
    } else {
      s.moveTo(-l * 0.96, -b * 0.62);
      s.lineTo(l * 0.52, -b);
      s.quadraticCurveTo(l * 0.86, -b * 0.56, l, 0);
      s.quadraticCurveTo(l * 0.86, b * 0.56, l * 0.52, b);
      s.lineTo(-l * 0.96, b * 0.62);
      s.quadraticCurveTo(-l * 1.03, 0, -l * 0.96, -b * 0.62);
    }
    return s;
  };

  // Lower crimson/oxide waterline hull band
  if (!isGhost) {
    const keelGeo = new THREE.ExtrudeGeometry(makeHullShape(0.93, 0.975), {
      depth: 0.055,
      bevelEnabled: true,
      bevelThickness: 0.015,
      bevelSize: 0.012,
      bevelSegments: 2,
    });
    keelGeo.rotateX(-Math.PI / 2);
    const keel = new THREE.Mesh(keelGeo, keelMat);
    keel.position.y = 0.015;
    keel.receiveShadow = true;
    hullGroup.add(keel);
  }

  // Main armored grey upper hull
  const upperGeo = new THREE.ExtrudeGeometry(makeHullShape(1.0, 1.0), {
    depth: hullHeight,
    bevelEnabled: true,
    bevelThickness: 0.025,
    bevelSize: 0.022,
    bevelSegments: 3,
  });
  upperGeo.rotateX(-Math.PI / 2);
  const upper = new THREE.Mesh(upperGeo, hullMat);
  upper.position.y = 0.055;
  upper.castShadow = castShadow;
  upper.receiveShadow = !isGhost;
  hullGroup.add(upper);

  // Inset weather deck surface
  const deckGeo = new THREE.ExtrudeGeometry(makeHullShape(0.84, 0.93), {
    depth: 0.018,
    bevelEnabled: false,
  });
  deckGeo.rotateX(-Math.PI / 2);
  const deck = new THREE.Mesh(deckGeo, deckMat);
  deck.position.y = 0.055 + hullHeight + 0.018;
  deck.receiveShadow = !isGhost;
  hullGroup.add(deck);

  return hullGroup;
}

/**
 * Builds high-detail sculpted 3D plastic miniature warships faithful to the classic
 * Battleship tabletop fleet (Carrier 5, Battleship 4, Cruiser 3, Submarine 3, Destroyer 2).
 * Structured so future drop-in .glb/.gltf models can replace each ship type cleanly.
 */
export function createWarshipMesh(
  shipType: ShipType,
  options?: { ghost?: 'valid' | 'invalid'; teamTint?: PlayerColor }
): THREE.Group {
  const group = new THREE.Group();
  const lengths: Record<ShipType, number> = {
    Carrier: 5,
    Battleship: 4,
    Cruiser: 3,
    Submarine: 3,
    Destroyer: 2,
  };
  const cells = lengths[shipType];
  const totalLen = cells * CELL_SIZE - 0.1;
  const beam =
    shipType === 'Carrier'
      ? 0.56
      : shipType === 'Battleship'
        ? 0.5
        : shipType === 'Cruiser'
          ? 0.42
          : shipType === 'Submarine'
            ? 0.36
            : 0.38;

  const isGhost = Boolean(options?.ghost);
  const castShadow = !isGhost;

  // Classic battleship plastic grey with crisp PBR sheen & subtle contrast
  const hullColor = options?.ghost
    ? options.ghost === 'valid'
      ? 0x22c55e
      : 0xef4444
    : shipType === 'Submarine'
      ? 0x4b5768
      : 0x9aa6b5;

  const hullMat = new THREE.MeshPhysicalMaterial({
    color: hullColor,
    roughness: isGhost ? 0.35 : 0.36,
    metalness: isGhost ? 0.05 : 0.24,
    clearcoat: isGhost ? 0 : 0.28,
    clearcoatRoughness: 0.32,
    transparent: isGhost,
    opacity: isGhost ? 0.62 : 1.0,
    emissive:
      options?.ghost === 'valid'
        ? 0x15803d
        : options?.ghost === 'invalid'
          ? 0x991b1b
          : 0x000000,
    emissiveIntensity: isGhost ? 0.38 : 0,
  });

  const superMat = new THREE.MeshStandardMaterial({
    color: options?.ghost ? hullColor : 0xb3bfce,
    roughness: 0.34,
    metalness: 0.26,
    transparent: isGhost,
    opacity: isGhost ? 0.6 : 1.0,
  });

  const deckMat = new THREE.MeshStandardMaterial({
    color: options?.ghost
      ? hullColor
      : shipType === 'Battleship'
        ? 0x7c6a56 // Classic warm weathered teak battleship deck!
        : 0x525f70,
    roughness: 0.72,
    metalness: 0.08,
    transparent: isGhost,
    opacity: isGhost ? 0.58 : 1.0,
  });

  const gunMetalMat = new THREE.MeshStandardMaterial({
    color: options?.ghost ? hullColor : 0x3b4758,
    roughness: 0.24,
    metalness: 0.78,
    transparent: isGhost,
    opacity: isGhost ? 0.58 : 1.0,
  });

  const darkTrimMat = new THREE.MeshStandardMaterial({
    color: options?.ghost ? hullColor : 0x1f2937,
    roughness: 0.62,
    metalness: 0.35,
    transparent: isGhost,
    opacity: isGhost ? 0.55 : 1.0,
  });

  const keelMat = new THREE.MeshStandardMaterial({
    color: 0x8f292c, // Classic naval anti-fouling red waterline stripe
    roughness: 0.52,
    metalness: 0.12,
  });

  let socketY = 0.28;

  if (shipType === 'Carrier') {
    const hullH = 0.22;
    socketY = 0.36;
    group.add(
      createSculptedWarshipHull(
        totalLen * 0.94,
        beam * 0.88,
        hullH,
        hullMat,
        keelMat,
        deckMat,
        castShadow,
        isGhost,
        true
      )
    );

    // Authentic cantilevered angled flat-top flight deck
    const deckShape = new THREE.Shape();
    const hl = totalLen * 0.5;
    const hb = beam * 0.62;
    deckShape.moveTo(-hl, -hb * 0.85);
    deckShape.lineTo(hl * 0.25, -hb * 1.15); // Port angled runway overhang
    deckShape.lineTo(hl * 0.88, -hb * 0.76);
    deckShape.lineTo(hl, -hb * 0.62);
    deckShape.lineTo(hl, hb * 0.62);
    deckShape.lineTo(hl * 0.65, hb * 0.88);
    deckShape.lineTo(-hl * 0.82, hb * 0.88);
    deckShape.lineTo(-hl, hb * 0.7);
    deckShape.closePath();

    const deckGeo = new THREE.ExtrudeGeometry(deckShape, {
      depth: 0.055,
      bevelEnabled: true,
      bevelThickness: 0.012,
      bevelSize: 0.01,
      bevelSegments: 2,
    });
    deckGeo.rotateX(-Math.PI / 2);

    const flightDeckMat = isGhost
      ? deckMat
      : new THREE.MeshStandardMaterial({
          color: 0x455060,
          roughness: 0.68,
          metalness: 0.12,
        });
    const flightDeck = new THREE.Mesh(deckGeo, flightDeckMat);
    flightDeck.position.y = hullH + 0.075;
    flightDeck.castShadow = castShadow;
    flightDeck.receiveShadow = !isGhost;
    group.add(flightDeck);

    // Painted flight deck texture strip inset on top
    if (!isGhost) {
      const runwayPlane = new THREE.Mesh(
        new THREE.PlaneGeometry(totalLen * 0.94, beam * 1.02),
        new THREE.MeshStandardMaterial({
          map: getCarrierDeckTexture(),
          roughness: 0.72,
          metalness: 0.06,
          polygonOffset: true,
          polygonOffsetFactor: -1,
        })
      );
      runwayPlane.rotation.x = -Math.PI / 2;
      runwayPlane.position.set(0, hullH + 0.145, 0);
      runwayPlane.receiveShadow = true;
      group.add(runwayPlane);
    }

    // Starboard multi-tier island tower (classic offset carrier bridge)
    const islandZ = beam * 0.43;
    const islandBase = new THREE.Mesh(new THREE.BoxGeometry(0.68, 0.22, 0.18), superMat);
    islandBase.position.set(0.28, hullH + 0.24, islandZ);
    islandBase.castShadow = castShadow;
    group.add(islandBase);

    const bridgeTier = new THREE.Mesh(new THREE.BoxGeometry(0.42, 0.18, 0.16), superMat);
    bridgeTier.position.set(0.36, hullH + 0.43, islandZ);
    bridgeTier.castShadow = castShadow;
    group.add(bridgeTier);

    // Dark recessed bridge glass window band
    const bridgeWindows = new THREE.Mesh(new THREE.BoxGeometry(0.43, 0.045, 0.168), darkTrimMat);
    bridgeWindows.position.set(0.36, hullH + 0.47, islandZ);
    group.add(bridgeWindows);

    // Slanted carrier stack behind bridge
    const stack = new THREE.Mesh(new THREE.BoxGeometry(0.18, 0.24, 0.13), darkTrimMat);
    stack.position.set(0.06, hullH + 0.42, islandZ);
    stack.rotation.z = 0.14;
    group.add(stack);

    // Tall radar mast & rotating phased-array dish
    const mast = new THREE.Mesh(new THREE.CylinderGeometry(0.016, 0.026, 0.36, 8), gunMetalMat);
    mast.position.set(0.34, hullH + 0.68, islandZ);
    group.add(mast);

    const radarDish = new THREE.Mesh(new THREE.BoxGeometry(0.03, 0.09, 0.2), superMat);
    radarDish.position.set(0.34, hullH + 0.82, islandZ);
    radarDish.rotation.y = 0.45;
    group.add(radarDish);

    // 2 miniature fighter jets parked cleanly off the centerline peg holes
    if (!isGhost) {
      const jet1 = createMiniFighterJet(superMat, darkTrimMat);
      jet1.position.set(1.1, hullH + 0.165, -beam * 0.32);
      jet1.rotation.y = -0.2;
      group.add(jet1);

      const jet2 = createMiniFighterJet(superMat, darkTrimMat);
      jet2.position.set(-1.12, hullH + 0.165, beam * 0.34);
      jet2.rotation.y = 0.35;
      group.add(jet2);
    }
  } else if (shipType === 'Battleship') {
    const hullH = 0.2;
    socketY = 0.295;
    group.add(
      createSculptedWarshipHull(
        totalLen,
        beam,
        hullH,
        hullMat,
        keelMat,
        deckMat,
        castShadow,
        isGhost
      )
    );

    const deckY = 0.055 + hullH + 0.035;

    // Stepped Iowa-class central armored superstructure citadel
    const citLower = new THREE.Mesh(new THREE.BoxGeometry(1.16, 0.16, beam * 0.66), superMat);
    citLower.position.set(-0.04, deckY + 0.08, 0);
    citLower.castShadow = castShadow;
    group.add(citLower);

    const citMid = new THREE.Mesh(new THREE.BoxGeometry(0.74, 0.18, beam * 0.5), superMat);
    citMid.position.set(0.06, deckY + 0.24, 0);
    citMid.castShadow = castShadow;
    group.add(citMid);

    // Conning tower & bridge wings
    const conningTower = new THREE.Mesh(new THREE.BoxGeometry(0.34, 0.24, beam * 0.38), superMat);
    conningTower.position.set(0.24, deckY + 0.42, 0);
    conningTower.castShadow = castShadow;
    group.add(conningTower);

    const bridgeWings = new THREE.Mesh(new THREE.BoxGeometry(0.12, 0.055, beam * 0.86), superMat);
    bridgeWings.position.set(0.26, deckY + 0.46, 0);
    group.add(bridgeWings);

    const bridgeGlass = new THREE.Mesh(new THREE.BoxGeometry(0.35, 0.04, beam * 0.39), darkTrimMat);
    bridgeGlass.position.set(0.24, deckY + 0.48, 0);
    group.add(bridgeGlass);

    // Twin raked armored funnels (smokestacks) with black caps
    for (const fx of [-0.04, -0.32]) {
      const funnel = new THREE.Mesh(new THREE.CylinderGeometry(0.052, 0.068, 0.24, 12), superMat);
      funnel.position.set(fx, deckY + 0.35, 0);
      funnel.rotation.z = 0.15;
      funnel.castShadow = castShadow;
      group.add(funnel);

      const cap = new THREE.Mesh(new THREE.CylinderGeometry(0.056, 0.056, 0.04, 12), darkTrimMat);
      cap.position.set(fx - 0.018, deckY + 0.47, 0);
      cap.rotation.z = 0.15;
      group.add(cap);
    }

    // Fire-control director mast & yardarm crossbar
    const mast = new THREE.Mesh(new THREE.CylinderGeometry(0.014, 0.022, 0.36, 8), gunMetalMat);
    mast.position.set(0.22, deckY + 0.68, 0);
    group.add(mast);

    const yardarm = new THREE.Mesh(new THREE.CylinderGeometry(0.008, 0.008, 0.28, 8), gunMetalMat);
    yardarm.rotation.x = Math.PI / 2;
    yardarm.position.set(0.22, deckY + 0.76, 0);
    group.add(yardarm);

    // 3 iconic triple-barrel main gun turrets (2 superfiring forward, 1 aft)
    const t1 = createNavalTurret(3, 1.05, 1, superMat, gunMetalMat, castShadow);
    t1.position.set(totalLen * 0.32, deckY, 0);
    group.add(t1);

    // Elevated superfiring barbette platform for Turret 2
    const superBarbette = new THREE.Mesh(
      new THREE.CylinderGeometry(0.13, 0.15, 0.12, 16),
      superMat
    );
    superBarbette.position.set(totalLen * 0.19, deckY + 0.06, 0);
    group.add(superBarbette);
    const t2 = createNavalTurret(3, 1.0, 1, superMat, gunMetalMat, castShadow);
    t2.position.set(totalLen * 0.19, deckY + 0.12, 0);
    group.add(t2);

    const t3 = createNavalTurret(3, 1.05, -1, superMat, gunMetalMat, castShadow);
    t3.position.set(-totalLen * 0.32, deckY, 0);
    group.add(t3);
  } else if (shipType === 'Cruiser') {
    const hullH = 0.18;
    socketY = 0.275;
    group.add(
      createSculptedWarshipHull(
        totalLen,
        beam,
        hullH,
        hullMat,
        keelMat,
        deckMat,
        castShadow,
        isGhost
      )
    );

    const deckY = 0.055 + hullH + 0.035;

    // Sleek faceted Cruiser superstructure
    const deckhouse = new THREE.Mesh(new THREE.BoxGeometry(0.76, 0.16, beam * 0.62), superMat);
    deckhouse.position.set(0.02, deckY + 0.08, 0);
    deckhouse.castShadow = castShadow;
    group.add(deckhouse);

    const bridge = new THREE.Mesh(new THREE.BoxGeometry(0.36, 0.19, beam * 0.48), superMat);
    bridge.position.set(0.16, deckY + 0.24, 0);
    bridge.castShadow = castShadow;
    group.add(bridge);

    const bridgeWindows = new THREE.Mesh(new THREE.BoxGeometry(0.37, 0.04, beam * 0.49), darkTrimMat);
    bridgeWindows.position.set(0.16, deckY + 0.29, 0);
    group.add(bridgeWindows);

    // Central funnel & twin radar masts
    const funnel = new THREE.Mesh(new THREE.BoxGeometry(0.18, 0.21, 0.12), darkTrimMat);
    funnel.position.set(-0.18, deckY + 0.25, 0);
    funnel.rotation.z = 0.12;
    group.add(funnel);

    for (const [mx, mh] of [
      [0.14, 0.32],
      [-0.22, 0.24],
    ]) {
      const m = new THREE.Mesh(new THREE.CylinderGeometry(0.012, 0.018, mh, 8), gunMetalMat);
      m.position.set(mx, deckY + 0.34 + mh * 0.5, 0);
      group.add(m);
    }
    const cross = new THREE.Mesh(new THREE.CylinderGeometry(0.007, 0.007, 0.22, 8), gunMetalMat);
    cross.rotation.x = Math.PI / 2;
    cross.position.set(0.14, deckY + 0.56, 0);
    group.add(cross);

    // Forward & aft twin-barrel gun turrets
    const tFwd = createNavalTurret(2, 0.92, 1, superMat, gunMetalMat, castShadow);
    tFwd.position.set(totalLen * 0.3, deckY, 0);
    group.add(tFwd);

    const tAft = createNavalTurret(2, 0.92, -1, superMat, gunMetalMat, castShadow);
    tAft.position.set(-totalLen * 0.3, deckY, 0);
    group.add(tAft);
  } else if (shipType === 'Submarine') {
    socketY = 0.295;
    // Sculpted hydrodynamic teardrop pressure hull using LatheGeometry
    const halfL = totalLen * 0.5;
    const maxR = beam * 0.48;
    const subProfile: THREE.Vector2[] = [
      new THREE.Vector2(0.001, -halfL),
      new THREE.Vector2(maxR * 0.28, -halfL * 0.86),
      new THREE.Vector2(maxR * 0.65, -halfL * 0.58),
      new THREE.Vector2(maxR * 0.94, -halfL * 0.22),
      new THREE.Vector2(maxR, halfL * 0.45),
      new THREE.Vector2(maxR * 0.92, halfL * 0.72),
      new THREE.Vector2(maxR * 0.64, halfL * 0.88),
      new THREE.Vector2(maxR * 0.26, halfL * 0.97),
      new THREE.Vector2(0.001, halfL),
    ];
    const subGeo = new THREE.LatheGeometry(subProfile, 24);
    subGeo.rotateZ(-Math.PI / 2);
    const subHull = new THREE.Mesh(subGeo, hullMat);
    subHull.position.y = maxR * 0.82;
    subHull.scale.set(1, 0.82, 1);
    subHull.castShadow = castShadow;
    subHull.receiveShadow = !isGhost;
    group.add(subHull);

    // Flat upper casing deck spine
    const casing = new THREE.Mesh(new THREE.BoxGeometry(totalLen * 0.72, 0.055, beam * 0.46), deckMat);
    casing.position.set(0.08, maxR * 1.42, 0);
    group.add(casing);

    // Sculpted streamlined Conning Tower (Sail)
    const sailShape = new THREE.Shape();
    sailShape.moveTo(-0.22, -0.065);
    sailShape.lineTo(0.14, -0.075);
    sailShape.quadraticCurveTo(0.24, 0, 0.14, 0.075);
    sailShape.lineTo(-0.22, 0.065);
    sailShape.quadraticCurveTo(-0.26, 0, -0.22, -0.065);
    const sailGeo = new THREE.ExtrudeGeometry(sailShape, {
      depth: 0.3,
      bevelEnabled: true,
      bevelThickness: 0.015,
      bevelSize: 0.012,
      bevelSegments: 2,
    });
    sailGeo.rotateX(-Math.PI / 2);
    const sail = new THREE.Mesh(sailGeo, superMat);
    sail.position.set(0.22, maxR * 1.42, 0);
    sail.castShadow = castShadow;
    group.add(sail);

    // Fairwater diving planes mounted horizontally on the sail
    const divingPlanes = new THREE.Mesh(
      new THREE.BoxGeometry(0.15, 0.025, beam * 1.25),
      gunMetalMat
    );
    divingPlanes.position.set(0.26, maxR * 1.42 + 0.19, 0);
    group.add(divingPlanes);

    // Dual periscopes & radar snorkel mast
    const peri1 = new THREE.Mesh(new THREE.CylinderGeometry(0.014, 0.016, 0.24, 8), gunMetalMat);
    peri1.position.set(0.28, maxR * 1.42 + 0.4, 0.02);
    group.add(peri1);

    const periHead = new THREE.Mesh(new THREE.BoxGeometry(0.055, 0.022, 0.022), gunMetalMat);
    periHead.position.set(0.3, maxR * 1.42 + 0.51, 0.02);
    group.add(periHead);

    const peri2 = new THREE.Mesh(new THREE.CylinderGeometry(0.011, 0.013, 0.17, 8), gunMetalMat);
    peri2.position.set(0.18, maxR * 1.42 + 0.37, -0.02);
    group.add(peri2);

    // Cruciform stern stabilizers & bronze propeller hub
    const rudder = new THREE.Mesh(new THREE.BoxGeometry(0.2, 0.24, 0.03), darkTrimMat);
    rudder.position.set(-halfL * 0.84, maxR * 0.9, 0);
    group.add(rudder);

    const sternPlanes = new THREE.Mesh(new THREE.BoxGeometry(0.16, 0.025, beam * 0.92), darkTrimMat);
    sternPlanes.position.set(-halfL * 0.84, maxR * 0.82, 0);
    group.add(sternPlanes);

    if (!isGhost) {
      const prop = new THREE.Mesh(
        new THREE.ConeGeometry(0.045, 0.09, 8),
        new THREE.MeshStandardMaterial({ color: 0xd97706, roughness: 0.28, metalness: 0.82 })
      );
      prop.rotation.z = Math.PI / 2;
      prop.position.set(-halfL - 0.02, maxR * 0.82, 0);
      group.add(prop);
    }
  } else {
    // Destroyer (2 cells — classic fast-attack escort / Patrol Boat silhouette)
    const hullH = 0.17;
    socketY = 0.265;
    group.add(
      createSculptedWarshipHull(
        totalLen,
        beam,
        hullH,
        hullMat,
        keelMat,
        deckMat,
        castShadow,
        isGhost
      )
    );

    const deckY = 0.055 + hullH + 0.035;

    // Compact angular escort bridge house
    const bridge = new THREE.Mesh(new THREE.BoxGeometry(0.46, 0.18, beam * 0.62), superMat);
    bridge.position.set(-0.02, deckY + 0.09, 0);
    bridge.castShadow = castShadow;
    group.add(bridge);

    const pilotHouse = new THREE.Mesh(new THREE.BoxGeometry(0.26, 0.13, beam * 0.48), superMat);
    pilotHouse.position.set(0.06, deckY + 0.23, 0);
    pilotHouse.castShadow = castShadow;
    group.add(pilotHouse);

    const glass = new THREE.Mesh(new THREE.BoxGeometry(0.27, 0.038, beam * 0.49), darkTrimMat);
    glass.position.set(0.06, deckY + 0.26, 0);
    group.add(glass);

    // Raked exhaust stack & radar mast
    const stack = new THREE.Mesh(new THREE.CylinderGeometry(0.04, 0.052, 0.18, 10), darkTrimMat);
    stack.position.set(-0.16, deckY + 0.23, 0);
    stack.rotation.z = 0.18;
    group.add(stack);

    const mast = new THREE.Mesh(new THREE.CylinderGeometry(0.011, 0.016, 0.28, 8), gunMetalMat);
    mast.position.set(0.04, deckY + 0.42, 0);
    group.add(mast);

    const crossbar = new THREE.Mesh(new THREE.CylinderGeometry(0.007, 0.007, 0.18, 8), gunMetalMat);
    crossbar.rotation.x = Math.PI / 2;
    crossbar.position.set(0.04, deckY + 0.48, 0);
    group.add(crossbar);

    // Forward rapid-fire deck turret
    const tFwd = createNavalTurret(1, 0.85, 1, superMat, gunMetalMat, castShadow);
    tFwd.position.set(totalLen * 0.28, deckY, 0);
    group.add(tFwd);

    // Aft depth-charge / torpedo launcher rack
    const rack = new THREE.Mesh(new THREE.BoxGeometry(0.18, 0.065, beam * 0.44), gunMetalMat);
    rack.position.set(-totalLen * 0.3, deckY + 0.032, 0);
    group.add(rack);
  }

  // Classic raised-collar recessed damage-peg sockets aligned precisely to every grid cell
  if (!isGhost) {
    const collarMat = new THREE.MeshStandardMaterial({
      color: 0x64748b,
      roughness: 0.4,
      metalness: 0.35,
    });
    const holeMat = new THREE.MeshStandardMaterial({ color: 0x090f1a, roughness: 0.92 });
    const collarGeo = new THREE.CylinderGeometry(0.1, 0.115, 0.035, 16);
    const holeGeo = new THREE.CylinderGeometry(0.072, 0.072, 0.042, 14);

    for (let i = 0; i < cells; i++) {
      const localX = (i - (cells - 1) / 2) * CELL_SIZE;
      const collar = new THREE.Mesh(collarGeo, collarMat);
      collar.position.set(localX, socketY, 0);
      group.add(collar);

      const hole = new THREE.Mesh(holeGeo, holeMat);
      hole.position.set(localX, socketY + 0.005, 0);
      group.add(hole);
    }
  }

  return group;
}

export interface BuiltConsole {
  root: THREE.Group;
  lowerGridOrigin: THREE.Vector3;
  uprightGroup: THREE.Group;
  lowerCellMeshes: THREE.Mesh[];
  uprightCellMeshes: THREE.Mesh[];
  texturesToDispose: THREE.Texture[];
}

/**
 * Constructs a classic hinged retro injection-molded plastic Battleship console (Blue or Red)
 * with clearcoat PBR plastic sheen, metallic hinge pins, recessed 10x10 grids, and spare peg trays.
 */
export function buildBattleConsole(
  color: PlayerColor,
  maxAnisotropy: number,
  pegGeo: THREE.BufferGeometry,
  pegMats: PegMaterials
): BuiltConsole {
  const pal = CONSOLE_PALETTES[color];
  const root = new THREE.Group();
  const texturesToDispose: THREE.Texture[] = [];

  const shellMat = new THREE.MeshPhysicalMaterial({
    color: pal.shellHex,
    roughness: 0.56,
    metalness: 0.04,
    clearcoat: 0.12,
    clearcoatRoughness: 0.58,
    envMapIntensity: 0.28,
  });

  const shellDarkMat = new THREE.MeshPhysicalMaterial({
    color: pal.shellDarkHex,
    roughness: 0.62,
    metalness: 0.06,
    clearcoat: 0.08,
    clearcoatRoughness: 0.62,
    envMapIntensity: 0.24,
  });

  const trayMat = new THREE.MeshStandardMaterial({
    color: pal.trayHex,
    roughness: 0.58,
    metalness: 0.04,
    envMapIntensity: 0.25,
  });

  const hingeMetalMat = new THREE.MeshStandardMaterial({
    color: 0xdbe4ef,
    roughness: 0.2,
    metalness: 0.9,
  });

  const baseW = BOARD_SPAN + 3.1;
  const baseD = BOARD_SPAN + 1.65;
  const baseH = 0.56;

  // Lower main plastic case body
  const baseBody = new THREE.Mesh(new THREE.BoxGeometry(baseW, baseH, baseD), shellMat);
  baseBody.position.set(0, baseH * 0.5, 0);
  baseBody.castShadow = true;
  baseBody.receiveShadow = true;
  root.add(baseBody);

  // Front bezel lip
  const frontLip = new THREE.Mesh(
    new THREE.BoxGeometry(baseW - 0.2, 0.16, 0.34),
    shellDarkMat
  );
  frontLip.position.set(0, baseH + 0.05, baseD * 0.5 - 0.18);
  frontLip.castShadow = true;
  root.add(frontLip);

  // Raised perimeter walls framing the lower ocean grid
  const rimH = 0.18;
  const leftRim = new THREE.Mesh(new THREE.BoxGeometry(0.22, rimH, BOARD_SPAN + 0.9), shellDarkMat);
  leftRim.position.set(-(BOARD_SPAN * 0.5 + 0.42), baseH + rimH * 0.4, 0.08);
  root.add(leftRim);

  const rightRim = new THREE.Mesh(new THREE.BoxGeometry(0.22, rimH, BOARD_SPAN + 0.9), shellDarkMat);
  rightRim.position.set(BOARD_SPAN * 0.5 + 0.42, baseH + rimH * 0.4, 0.08);
  root.add(rightRim);

  // Side trays holding spare white/red pegs
  const sideTrayW = 0.92;
  const sideTrayD = BOARD_SPAN + 0.5;
  const leftTray = new THREE.Mesh(new THREE.BoxGeometry(sideTrayW, 0.14, sideTrayD), trayMat);
  leftTray.position.set(-(BOARD_SPAN * 0.5 + 0.98), baseH + 0.02, 0.08);
  leftTray.receiveShadow = true;
  root.add(leftTray);

  const rightTray = new THREE.Mesh(new THREE.BoxGeometry(sideTrayW, 0.14, sideTrayD), trayMat);
  rightTray.position.set(BOARD_SPAN * 0.5 + 0.98, baseH + 0.02, 0.08);
  rightTray.receiveShadow = true;
  root.add(rightTray);

  const dummy = new THREE.Object3D();
  const whiteReserve = new THREE.InstancedMesh(pegGeo, pegMats.miss, 14);
  const redReserve = new THREE.InstancedMesh(pegGeo, pegMats.hit, 14);
  for (let i = 0; i < 14; i++) {
    const col = i % 2;
    const row = Math.floor(i / 2);
    dummy.position.set(
      -(BOARD_SPAN * 0.5 + 0.8 + col * 0.34),
      baseH + 0.1,
      -2.2 + row * 0.72
    );
    dummy.rotation.set(Math.PI / 2, 0, 0.3 * (i % 3));
    dummy.scale.setScalar(0.85);
    dummy.updateMatrix();
    whiteReserve.setMatrixAt(i, dummy.matrix);

    dummy.position.set(
      BOARD_SPAN * 0.5 + 0.8 + col * 0.34,
      baseH + 0.1,
      -2.2 + row * 0.72
    );
    dummy.rotation.set(Math.PI / 2, 0, -0.25 * (i % 3));
    dummy.updateMatrix();
    redReserve.setMatrixAt(i, dummy.matrix);
  }
  whiteReserve.instanceMatrix.needsUpdate = true;
  redReserve.instanceMatrix.needsUpdate = true;
  whiteReserve.computeBoundingSphere();
  redReserve.computeBoundingSphere();
  root.add(whiteReserve, redReserve);

  // Lower 10x10 Ocean Grid Surface
  const lowerGridPlaneSpan = BOARD_SPAN + 0.76;
  const oceanTex = createGridTexture(color, 'ocean', maxAnisotropy);
  texturesToDispose.push(oceanTex);

  const lowerGridMat = new THREE.MeshStandardMaterial({
    map: oceanTex,
    roughness: 0.9,
    metalness: 0.0,
    envMapIntensity: 0.1,
    polygonOffset: true,
    polygonOffsetFactor: -1,
    polygonOffsetUnits: -1,
  });

  const lowerGridMesh = new THREE.Mesh(
    new THREE.PlaneGeometry(lowerGridPlaneSpan, lowerGridPlaneSpan),
    lowerGridMat
  );
  lowerGridMesh.rotation.x = -Math.PI / 2;
  lowerGridMesh.position.set(0, baseH + 0.025, 0.1);
  lowerGridMesh.receiveShadow = true;
  root.add(lowerGridMesh);

  const gridCenterOffsetX = 0.14;
  const gridCenterOffsetZ = 0.18;
  const lowerGridOrigin = new THREE.Vector3(gridCenterOffsetX, baseH + 0.03, 0.1 + gridCenterOffsetZ);

  const lowerCellMeshes: THREE.Mesh[] = [];
  const proxyGeo = new THREE.PlaneGeometry(CELL_SIZE * 0.94, CELL_SIZE * 0.94);
  const proxyMat = new THREE.MeshBasicMaterial({ visible: false });

  const texActiveSpan = lowerGridPlaneSpan * ((1024 - 76 * 1.45) / 1024);
  const actualStep = texActiveSpan / GRID_SIZE;

  for (let r = 0; r < GRID_SIZE; r++) {
    for (let c = 0; c < GRID_SIZE; c++) {
      const m = new THREE.Mesh(proxyGeo, proxyMat);
      m.rotation.x = -Math.PI / 2;
      m.position.set(
        lowerGridOrigin.x + (c - 4.5) * actualStep,
        lowerGridOrigin.y + 0.02,
        lowerGridOrigin.z + (r - 4.5) * actualStep
      );
      m.layers.set(1);
      m.userData = { board: 'lower', color, row: r, col: c };
      root.add(m);
      lowerCellMeshes.push(m);
    }
  }

  // Metallic Hinge Bar & Knuckles along rear edge
  const hingeZ = -baseD * 0.5 + 0.16;
  const hingeY = baseH + 0.06;
  const hingeRod = new THREE.Mesh(
    new THREE.CylinderGeometry(0.11, 0.11, baseW - 0.8, 16),
    hingeMetalMat
  );
  hingeRod.rotation.z = Math.PI / 2;
  hingeRod.position.set(0, hingeY, hingeZ);
  root.add(hingeRod);

  for (const hx of [-3.4, 0, 3.4]) {
    const knuckle = new THREE.Mesh(
      new THREE.CylinderGeometry(0.18, 0.18, 0.65, 16),
      shellDarkMat
    );
    knuckle.rotation.z = Math.PI / 2;
    knuckle.position.set(hx, hingeY, hingeZ);
    root.add(knuckle);
  }

  // Upright Hinged Tracking Lid Group
  const uprightGroup = new THREE.Group();
  uprightGroup.position.set(0, hingeY, hingeZ);
  uprightGroup.rotation.x = LID_TILT_RAD;
  root.add(uprightGroup);

  const lidW = baseW - 0.35;
  const lidH = BOARD_SPAN + 1.45;
  const lidDepth = 0.42;

  const lidShell = new THREE.Mesh(new THREE.BoxGeometry(lidW, lidH, lidDepth), shellMat);
  lidShell.position.set(0, lidH * 0.5, -lidDepth * 0.5);
  lidShell.castShadow = true;
  lidShell.receiveShadow = true;
  uprightGroup.add(lidShell);

  const topBezel = new THREE.Mesh(new THREE.BoxGeometry(lidW - 0.3, 0.22, 0.14), shellDarkMat);
  topBezel.position.set(0, lidH - 0.16, 0.05);
  uprightGroup.add(topBezel);

  const radarTex = createGridTexture(color, 'radar', maxAnisotropy);
  texturesToDispose.push(radarTex);

  const radarMat = new THREE.MeshStandardMaterial({
    map: radarTex,
    roughness: 0.92,
    metalness: 0.0,
    envMapIntensity: 0.08,
    polygonOffset: true,
    polygonOffsetFactor: -1,
    polygonOffsetUnits: -1,
  });

  const radarGridMesh = new THREE.Mesh(
    new THREE.PlaneGeometry(lowerGridPlaneSpan, lowerGridPlaneSpan),
    radarMat
  );
  radarGridMesh.position.set(0, lidH * 0.5 + 0.04, 0.025);
  radarGridMesh.receiveShadow = true;
  uprightGroup.add(radarGridMesh);

  const uprightCellMeshes: THREE.Mesh[] = [];
  const uprightCenterX = gridCenterOffsetX;
  const uprightCenterY = lidH * 0.5 + 0.04 - gridCenterOffsetZ;

  for (let r = 0; r < GRID_SIZE; r++) {
    for (let c = 0; c < GRID_SIZE; c++) {
      const m = new THREE.Mesh(proxyGeo, proxyMat);
      m.position.set(
        uprightCenterX + (c - 4.5) * actualStep,
        uprightCenterY - (r - 4.5) * actualStep,
        0.06
      );
      m.layers.set(1);
      m.userData = { board: 'upright', color, row: r, col: c };
      uprightGroup.add(m);
      uprightCellMeshes.push(m);
    }
  }

  return {
    root,
    lowerGridOrigin,
    uprightGroup,
    lowerCellMeshes,
    uprightCellMeshes,
    texturesToDispose,
  };
}

export function getLowerCellLocalPos(row: number, col: number): THREE.Vector3 {
  const lowerGridPlaneSpan = BOARD_SPAN + 0.76;
  const texActiveSpan = lowerGridPlaneSpan * ((1024 - 76 * 1.45) / 1024);
  const step = texActiveSpan / GRID_SIZE;
  return new THREE.Vector3(
    0.14 + (col - 4.5) * step,
    0.56 + 0.035,
    0.1 + 0.18 + (row - 4.5) * step
  );
}

export function getUprightCellLocalPos(row: number, col: number): THREE.Vector3 {
  const lowerGridPlaneSpan = BOARD_SPAN + 0.76;
  const texActiveSpan = lowerGridPlaneSpan * ((1024 - 76 * 1.45) / 1024);
  const step = texActiveSpan / GRID_SIZE;
  const lidH = BOARD_SPAN + 1.45;
  return new THREE.Vector3(
    0.14 + (col - 4.5) * step,
    lidH * 0.5 + 0.04 - 0.18 - (row - 4.5) * step,
    0.04
  );
}
