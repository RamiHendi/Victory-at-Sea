import React, { useEffect, useRef } from 'react';
import * as THREE from 'three';
import { RoomEnvironment } from 'three/addons/environments/RoomEnvironment.js';
import {
  Coord,
  MatchState,
  Orientation,
  ShipType,
  TurnResolution,
  canPlaceShip,
  coordKey,
  getShipCells,
} from '../game/engine';
import {
  CELL_SIZE,
  buildBattleConsole,
  createPegGeometry,
  createPegMaterials,
  createWarshipMesh,
  getLowerCellLocalPos,
  getUprightCellLocalPos,
} from '../game/sceneFactory';

export type CameraPreset = 'battle' | 'target' | 'fleet';
export type ViewportAspectMode = 'pc_16_9' | 'mobile_9_16';
export type LightingPreset = 'studio' | 'dusk' | 'golden';

interface BattleshipScene3DProps {
  match: MatchState;
  cameraPreset: CameraPreset;
  aspectMode: ViewportAspectMode;
  lightingPreset: LightingPreset;
  selectedShipForSetup: ShipType | null;
  setupOrientation: Orientation;
  lastBurstEvent: { id: number; resolution: TurnResolution } | null;
  onClickTargetCell: (coord: Coord) => void;
  onClickSetupCell: (coord: Coord) => void;
  onRotateSetupShip?: () => void;
  onHoverCoordChange?: (coord: Coord | null, grid: 'upright' | 'lower' | null) => void;
}

interface Particle {
  mesh: THREE.Mesh;
  vel: THREE.Vector3;
  gravity: THREE.Vector3;
  life: number;
  maxLife: number;
  kind: 'splash' | 'ring' | 'fire' | 'smoke' | 'core' | 'column';
  maxScale?: number;
}

interface AnimatedPeg {
  mesh: THREE.Mesh;
  targetScale: number;
  bobPhase: number;
  isPending: boolean;
}

const CAMERA_PRESETS: Record<
  ViewportAspectMode,
  Record<CameraPreset, { pos: [number, number, number]; target: [number, number, number]; fov: number }>
> = {
  pc_16_9: {
    battle: { pos: [0.0, 12.2, 16.4], target: [0.0, 2.5, -1.6], fov: 42 },
    target: { pos: [0.0, 5.4, 9.8], target: [0.0, 4.3, -4.1], fov: 40 },
    fleet: { pos: [0.0, 12.6, 8.6], target: [0.0, 0.4, 1.55], fov: 42 },
  },
  mobile_9_16: {
    battle: { pos: [0.0, 15.8, 21.8], target: [0.0, 2.7, -1.2], fov: 50 },
    target: { pos: [0.0, 6.0, 14.2], target: [0.0, 4.3, -4.1], fov: 46 },
    fleet: { pos: [0.0, 15.0, 10.6], target: [0.0, 0.4, 1.45], fov: 48 },
  },
};

const _vec3A = new THREE.Vector3();
const _vec3B = new THREE.Vector3();

function detectSoftwareWebGL(): boolean {
  try {
    const gl = document.createElement('canvas').getContext('webgl2');
    if (!gl) return true;
    const ext = gl.getExtension('WEBGL_debug_renderer_info');
    const param = ext ? ext.UNMASKED_RENDERER_WEBGL : gl.RENDERER;
    const gpu = String(gl.getParameter(param));
    gl.getExtension('WEBGL_lose_context')?.loseContext();
    return /SwiftShader|llvmpipe|softpipe|Software|Basic Render/i.test(gpu);
  } catch {
    return true;
  }
}

interface LightingThemeConfig {
  bgHex: number;
  fogHex: number;
  fogDensity: number;
  exposure: number;
  envIntensity: number;
  skyStops: Array<[number, string]>;
  hemiSky: number;
  hemiGround: number;
  hemiIntensity: number;
  keyColor: number;
  keyIntensity: number;
  keyPos: [number, number, number];
  fillColor: number;
  fillIntensity: number;
  fillPos: [number, number, number];
  rimColor: number;
  rimIntensity: number;
  rimPos: [number, number, number];
  oceanColor: number;
  oceanRoughness: number;
  oceanMetalness: number;
}

const LIGHTING_THEMES: Record<LightingPreset, LightingThemeConfig> = {
  studio: {
    bgHex: 0x1d3f63,
    fogHex: 0x22486e,
    fogDensity: 0.0068,
    exposure: 1.08,
    envIntensity: 0.55,
    skyStops: [
      [0.0, '#122c4d'],
      [0.32, '#245282'],
      [0.5, '#689cc7'],
      [0.56, '#a9cde8'],
      [0.64, '#184066'],
      [1.0, '#091d33'],
    ],
    hemiSky: 0xcbe3ff,
    hemiGround: 0x163150,
    hemiIntensity: 1.12,
    keyColor: 0xfff5e4,
    keyIntensity: 2.25,
    keyPos: [13.5, 18.5, 7.0],
    fillColor: 0xcfe6ff,
    fillIntensity: 0.72,
    fillPos: [-13.5, 10.5, 6.5],
    rimColor: 0x93c5fd,
    rimIntensity: 1.15,
    rimPos: [-10, 11.5, -14],
    oceanColor: 0x0e4475,
    oceanRoughness: 0.24,
    oceanMetalness: 0.48,
  },
  dusk: {
    bgHex: 0x0c1e36,
    fogHex: 0x102744,
    fogDensity: 0.0086,
    exposure: 1.06,
    envIntensity: 0.48,
    skyStops: [
      [0.0, '#061121'],
      [0.34, '#122b4d'],
      [0.5, '#34587e'],
      [0.56, '#6e5c5e'],
      [0.64, '#102640'],
      [1.0, '#050e1b'],
    ],
    hemiSky: 0x8cc2ff,
    hemiGround: 0x12263e,
    hemiIntensity: 0.95,
    keyColor: 0xffebd2,
    keyIntensity: 1.95,
    keyPos: [13, 17, 7.5],
    fillColor: 0x9ac6ff,
    fillIntensity: 0.65,
    fillPos: [-13, 9.5, 6.5],
    rimColor: 0x60a5fa,
    rimIntensity: 1.35,
    rimPos: [-11, 11, -14],
    oceanColor: 0x0a2d50,
    oceanRoughness: 0.26,
    oceanMetalness: 0.5,
  },
  golden: {
    bgHex: 0x262b44,
    fogHex: 0x35374d,
    fogDensity: 0.0078,
    exposure: 1.08,
    envIntensity: 0.52,
    skyStops: [
      [0.0, '#162544'],
      [0.3, '#4b4061'],
      [0.48, '#c86c4b'],
      [0.55, '#f6c286'],
      [0.64, '#1c3554'],
      [1.0, '#09182b'],
    ],
    hemiSky: 0xfde0b8,
    hemiGround: 0x203048,
    hemiIntensity: 0.98,
    keyColor: 0xffcf96,
    keyIntensity: 2.35,
    keyPos: [15, 13, 6.5],
    fillColor: 0xc5daf5,
    fillIntensity: 0.65,
    fillPos: [-13.5, 10, 6.5],
    rimColor: 0xfb923c,
    rimIntensity: 1.35,
    rimPos: [-12, 9.5, -13],
    oceanColor: 0x0f3558,
    oceanRoughness: 0.22,
    oceanMetalness: 0.56,
  },
};

function createSkyDomeTexture(stops: Array<[number, string]>): THREE.CanvasTexture {
  const canvas = document.createElement('canvas');
  canvas.width = 64;
  canvas.height = 512;
  const ctx = canvas.getContext('2d')!;
  const grad = ctx.createLinearGradient(0, 0, 0, 512);
  for (const [offset, color] of stops) {
    grad.addColorStop(offset, color);
  }
  ctx.fillStyle = grad;
  ctx.fillRect(0, 0, 64, 512);
  const tex = new THREE.CanvasTexture(canvas);
  tex.colorSpace = THREE.SRGBColorSpace;
  tex.needsUpdate = true;
  return tex;
}

export const BattleshipScene3D: React.FC<BattleshipScene3DProps> = ({
  match,
  cameraPreset,
  aspectMode,
  lightingPreset,
  selectedShipForSetup,
  setupOrientation,
  lastBurstEvent,
  onClickTargetCell,
  onClickSetupCell,
  onRotateSetupShip,
  onHoverCoordChange,
}) => {
  const mountRef = useRef<HTMLDivElement | null>(null);

  // Keep fresh props in refs so WebGL scene never tears down on React state updates
  const matchRef = useRef(match);
  matchRef.current = match;

  const setupShipRef = useRef(selectedShipForSetup);
  setupShipRef.current = selectedShipForSetup;

  const setupOrientRef = useRef(setupOrientation);
  setupOrientRef.current = setupOrientation;

  const callbacksRef = useRef({
    onClickTargetCell,
    onClickSetupCell,
    onRotateSetupShip,
    onHoverCoordChange,
  });
  callbacksRef.current = {
    onClickTargetCell,
    onClickSetupCell,
    onRotateSetupShip,
    onHoverCoordChange,
  };

  // Scene imperative handles shared between useEffects
  const sceneCtrlRef = useRef<{
    syncBoardState: () => void;
    triggerResolutionBurst: (res: TurnResolution) => void;
    setCameraGoal: (preset: CameraPreset, mode: ViewportAspectMode) => void;
    refreshSetupGhost: () => void;
    applyLightingPreset: (preset: LightingPreset) => void;
  } | null>(null);

  // Mount WebGL scene once
  useEffect(() => {
    const container = mountRef.current;
    if (!container) return;

    const isSoftwareGl = detectSoftwareWebGL();
    const initialTheme = LIGHTING_THEMES[lightingPreset];
    const scene = new THREE.Scene();
    scene.background = new THREE.Color(initialTheme.bgHex);
    scene.fog = new THREE.FogExp2(initialTheme.fogHex, initialTheme.fogDensity);

    const width = container.clientWidth || window.innerWidth;
    const height = container.clientHeight || window.innerHeight;
    const initialCam = CAMERA_PRESETS[aspectMode][cameraPreset];

    const camera = new THREE.PerspectiveCamera(initialCam.fov, width / height, 0.2, 220);
    camera.position.set(...initialCam.pos);

    const renderer = new THREE.WebGLRenderer({
      antialias: !isSoftwareGl,
      powerPreference: 'high-performance',
    });
    renderer.setSize(width, height);
    renderer.setPixelRatio(isSoftwareGl ? 1 : Math.min(window.devicePixelRatio, 2));
    renderer.outputColorSpace = THREE.SRGBColorSpace;
    renderer.toneMapping = THREE.ACESFilmicToneMapping;
    renderer.toneMappingExposure = initialTheme.exposure;
    renderer.shadowMap.enabled = !isSoftwareGl;
    renderer.shadowMap.type = THREE.PCFSoftShadowMap;
    renderer.domElement.style.touchAction = 'none';
    renderer.domElement.style.userSelect = 'none';
    container.appendChild(renderer.domElement);

    // Studio RoomEnvironment IBL for realistic clearcoat plastic & steel gun-barrel reflections
    const pmrem = new THREE.PMREMGenerator(renderer);
    const envTex = pmrem.fromScene(new RoomEnvironment(), 0.04).texture;
    scene.environment = envTex;
    scene.environmentIntensity = initialTheme.envIntensity;
    pmrem.dispose();

    // Atmospheric gradient sky dome for natural naval horizon depth
    let skyTex = createSkyDomeTexture(initialTheme.skyStops);
    const skyGeo = new THREE.SphereGeometry(118, 32, 20);
    const skyMat = new THREE.MeshBasicMaterial({
      map: skyTex,
      side: THREE.BackSide,
      depthWrite: false,
      fog: false,
    });
    const skyDome = new THREE.Mesh(skyGeo, skyMat);
    scene.add(skyDome);

    // 4-Point Studio Naval Lighting Rig (Key + Front Console Fill + Rim + Hemisphere + Overhead Softbox)
    const hemi = new THREE.HemisphereLight(
      initialTheme.hemiSky,
      initialTheme.hemiGround,
      initialTheme.hemiIntensity
    );
    scene.add(hemi);

    const keyLight = new THREE.DirectionalLight(initialTheme.keyColor, initialTheme.keyIntensity);
    keyLight.position.set(...initialTheme.keyPos);
    keyLight.castShadow = !isSoftwareGl;
    keyLight.shadow.mapSize.set(2048, 2048);
    keyLight.shadow.camera.near = 3;
    keyLight.shadow.camera.far = 42;
    keyLight.shadow.camera.left = -9.5;
    keyLight.shadow.camera.right = 9.5;
    keyLight.shadow.camera.top = 9.5;
    keyLight.shadow.camera.bottom = -9.5;
    keyLight.shadow.bias = -0.0004;
    keyLight.shadow.normalBias = 0.018;
    keyLight.shadow.radius = 3;
    scene.add(keyLight);

    const fillLight = new THREE.DirectionalLight(initialTheme.fillColor, initialTheme.fillIntensity);
    fillLight.position.set(...initialTheme.fillPos);
    scene.add(fillLight);

    const rimLight = new THREE.DirectionalLight(initialTheme.rimColor, initialTheme.rimIntensity);
    rimLight.position.set(...initialTheme.rimPos);
    scene.add(rimLight);

    // Dynamic explosion flash point light
    const flashLight = new THREE.PointLight(0xff7b29, 0, 14, 2);
    flashLight.position.set(0, 4, 0);
    scene.add(flashLight);

    // Situation-driven locked camera state (no manual orbit/zoom)
    const currentLookAt = new THREE.Vector3(...initialCam.target);
    camera.lookAt(currentLookAt);

    let transitionActive = false;
    const goalPos = new THREE.Vector3(...initialCam.pos);
    const goalTarget = new THREE.Vector3(...initialCam.target);
    let goalFov = initialCam.fov;

    // Procedural animated ocean water plane extending to horizon with glossy specular ripples
    const oceanSegs = isSoftwareGl ? 32 : 56;
    const oceanGeo = new THREE.PlaneGeometry(180, 180, oceanSegs, oceanSegs);
    oceanGeo.rotateX(-Math.PI / 2);
    const oceanBaseY = new Float32Array(oceanGeo.attributes.position.count);
    for (let i = 0; i < oceanBaseY.length; i++) {
      oceanBaseY[i] = oceanGeo.attributes.position.getY(i);
    }
    const oceanMat = new THREE.MeshStandardMaterial({
      color: initialTheme.oceanColor,
      roughness: initialTheme.oceanRoughness,
      metalness: initialTheme.oceanMetalness,
    });
    const oceanMesh = new THREE.Mesh(oceanGeo, oceanMat);
    oceanMesh.position.y = -0.32;
    oceanMesh.receiveShadow = true;
    scene.add(oceanMesh);

    // Contact shadow mat grounding both consoles on the sea table
    const shadowCanvas = document.createElement('canvas');
    shadowCanvas.width = 256;
    shadowCanvas.height = 256;
    const sCtx = shadowCanvas.getContext('2d')!;
    const sGrad = sCtx.createRadialGradient(128, 128, 22, 128, 128, 124);
    sGrad.addColorStop(0, 'rgba(0, 4, 12, 0.72)');
    sGrad.addColorStop(1, 'rgba(0, 4, 12, 0)');
    sCtx.fillStyle = sGrad;
    sCtx.fillRect(0, 0, 256, 256);
    const contactShadowTex = new THREE.CanvasTexture(shadowCanvas);
    const contactShadowMat = new THREE.MeshBasicMaterial({
      map: contactShadowTex,
      transparent: true,
      depthWrite: false,
      opacity: 0.6,
    });

    // Build ONLY the local player's single tabletop console (Blue player sees Blue; Red player sees Red)
    const consoleColor = matchRef.current.playerBoard.color;
    const maxAniso = renderer.capabilities.getMaxAnisotropy();
    const pegGeo = createPegGeometry();
    const pegMats = createPegMaterials();

    const playerConsole = buildBattleConsole(consoleColor, maxAniso, pegGeo, pegMats);
    playerConsole.root.position.set(0, 0, 0.3);
    scene.add(playerConsole.root);

    const consoleShadow = new THREE.Mesh(new THREE.PlaneGeometry(14.5, 13.0), contactShadowMat);
    consoleShadow.rotation.x = -Math.PI / 2;
    consoleShadow.position.set(0, -0.02, 0.3);
    scene.add(consoleShadow);

    // Dynamic groups inside the player's console for ships, pegs, hover highlights, and particles
    const playerShipsGroup = new THREE.Group();
    playerConsole.root.add(playerShipsGroup);

    const uprightPegsGroup = new THREE.Group();
    playerConsole.uprightGroup.add(uprightPegsGroup);

    const lowerPegsGroup = new THREE.Group();
    playerConsole.root.add(lowerPegsGroup);

    const setupGhostGroup = new THREE.Group();
    playerConsole.root.add(setupGhostGroup);

    const particleGroup = new THREE.Group();
    scene.add(particleGroup);

    // Crisp hover reticle ring for upright target grid & lower setup grid
    const reticleGeo = new THREE.RingGeometry(0.18, 0.28, 24);
    const reticleMat = new THREE.MeshBasicMaterial({
      color: 0xfbbf24,
      side: THREE.DoubleSide,
      transparent: true,
      opacity: 0.9,
      depthWrite: false,
    });
    const uprightReticle = new THREE.Mesh(reticleGeo, reticleMat);
    uprightReticle.visible = false;
    playerConsole.uprightGroup.add(uprightReticle);

    const lowerReticle = new THREE.Mesh(reticleGeo, reticleMat);
    lowerReticle.rotation.x = -Math.PI / 2;
    lowerReticle.visible = false;
    playerConsole.root.add(lowerReticle);

    // Shared particle geometries & materials (ring stays in XY plane so quaternion aligns it flush to any board!)
    const dropGeo = new THREE.SphereGeometry(0.095, 8, 8);
    const sparkGeo = new THREE.DodecahedronGeometry(0.115, 0);
    const smokeGeo = new THREE.SphereGeometry(0.21, 10, 10);
    const coreGeo = new THREE.SphereGeometry(0.24, 14, 14);
    const columnGeo = new THREE.CylinderGeometry(0.06, 0.22, 0.95, 12);
    columnGeo.translate(0, 0.475, 0);
    const ringGeo = new THREE.RingGeometry(0.1, 0.21, 28);

    const splashMat = new THREE.MeshStandardMaterial({
      color: 0xf0f9ff,
      roughness: 0.12,
      emissive: 0x38bdf8,
      emissiveIntensity: 0.45,
      transparent: true,
      opacity: 0.95,
    });

    const activeParticles: Particle[] = [];
    const animatedPegs: AnimatedPeg[] = [];
    let currentHoverCoord: Coord | null = null;
    let currentHoverBoard: 'upright' | 'lower' | null = null;
    let lastSetupCoord: Coord = { row: 4, col: 3 };

    // Live animated setup ghost state (smoothly rotates 90 deg in real time)
    let ghostVisual: {
      mesh: THREE.Group;
      shipType: ShipType;
      valid: boolean;
      targetPos: THREE.Vector3;
      targetRotY: number;
    } | null = null;

    // Live animated placed-ship meshes (so rotating a placed ship spins it smoothly on the grid)
    const placedShipVisuals = new Map<
      ShipType,
      {
        mesh: THREE.Group;
        targetPos: THREE.Vector3;
        targetRotY: number;
        targetRotZ: number;
      }
    >();

    function clearGroup(grp: THREE.Group) {
      while (grp.children.length > 0) {
        grp.remove(grp.children[0]);
      }
    }

    function getShipCenterPos(coord: Coord, shipType: ShipType, orient: Orientation): THREE.Vector3 {
      const len =
        shipType === 'Carrier'
          ? 5
          : shipType === 'Battleship'
            ? 4
            : shipType === 'Destroyer'
              ? 2
              : 3;
      const cells = getShipCells(coord, len, orient);
      const firstPos = getLowerCellLocalPos(cells[0].row, cells[0].col);
      const lastPos = getLowerCellLocalPos(
        cells[cells.length - 1].row,
        cells[cells.length - 1].col
      );
      return new THREE.Vector3(
        (firstPos.x + lastPos.x) * 0.5,
        firstPos.y,
        (firstPos.z + lastPos.z) * 0.5
      );
    }

    function updateSetupGhost(coord: Coord | null) {
      const state = matchRef.current;
      const shipType = setupShipRef.current;
      if (state.phase !== 'setup' || !shipType || !coord) {
        clearGroup(setupGhostGroup);
        ghostVisual = null;
        return;
      }

      // If this ship is already placed AND user is either off-grid or hovering its exact current spot,
      // hide the duplicate ghost so the solid 3D ship rotating/sitting on the board stays crisp and unobstructed.
      const orient = setupOrientRef.current;
      const existingPlaced = state.playerBoard.ships.find((s) => s.type === shipType);
      if (
        existingPlaced &&
        (!currentHoverCoord ||
          (currentHoverCoord.row === existingPlaced.origin.row &&
            currentHoverCoord.col === existingPlaced.origin.col &&
            existingPlaced.orientation === orient))
      ) {
        clearGroup(setupGhostGroup);
        ghostVisual = null;
        return;
      }

      const valid = canPlaceShip(state.playerBoard.ships, shipType, coord, orient);
      const targetPos = getShipCenterPos(coord, shipType, orient);
      targetPos.y += 0.025;
      const targetRotY = orient === 'vertical' ? -Math.PI / 2 : 0;

      // Reuse mesh across orientation changes so it smoothly spins 90 degrees live
      if (ghostVisual && ghostVisual.shipType === shipType && ghostVisual.valid === valid) {
        ghostVisual.targetPos.copy(targetPos);
        ghostVisual.targetRotY = targetRotY;
        return;
      }

      const prevRotY =
        ghostVisual && ghostVisual.shipType === shipType
          ? ghostVisual.mesh.rotation.y
          : targetRotY;
      const prevPos =
        ghostVisual && ghostVisual.shipType === shipType
          ? ghostVisual.mesh.position.clone()
          : targetPos.clone();

      clearGroup(setupGhostGroup);
      const ghost = createWarshipMesh(shipType, {
        ghost: valid ? 'valid' : 'invalid',
      });
      ghost.position.copy(prevPos);
      ghost.rotation.y = prevRotY;
      setupGhostGroup.add(ghost);
      ghostVisual = {
        mesh: ghost,
        shipType,
        valid,
        targetPos,
        targetRotY,
      };
    }

    function syncBoardState() {
      const state = matchRef.current;
      animatedPegs.length = 0;

      // 1. Player ships on lower ocean grid (reuse meshes per ShipType for smooth live rotation/moves)
      const activeTypes = new Set<ShipType>();
      for (const ship of state.playerBoard.ships) {
        activeTypes.add(ship.type);
        const center = getShipCenterPos(ship.origin, ship.type, ship.orientation);
        const isSunk = ship.hits >= ship.length;
        if (isSunk) {
          center.y -= 0.09;
        }
        const targetRotY = ship.orientation === 'vertical' ? -Math.PI / 2 : 0;
        const targetRotZ = isSunk ? 0.08 : 0;

        const existing = placedShipVisuals.get(ship.type);
        if (existing) {
          existing.targetPos.copy(center);
          existing.targetRotY = targetRotY;
          existing.targetRotZ = targetRotZ;
        } else {
          const mesh = createWarshipMesh(ship.type, { teamTint: state.playerBoard.color });
          mesh.position.copy(center);
          mesh.rotation.y = targetRotY;
          mesh.rotation.z = targetRotZ;
          playerShipsGroup.add(mesh);
          placedShipVisuals.set(ship.type, {
            mesh,
            targetPos: center.clone(),
            targetRotY,
            targetRotZ,
          });
        }
      }

      // Remove ships that were cleared or lifted back to the tray
      for (const [shipType, visual] of placedShipVisuals.entries()) {
        if (!activeTypes.has(shipType)) {
          playerShipsGroup.remove(visual.mesh);
          placedShipVisuals.delete(shipType);
        }
      }

      // 3. Player upright tracking grid pegs (confirmed Red/White + pending translucent ghosty-grey)
      clearGroup(uprightPegsGroup);
      for (const [k, outcome] of Object.entries(state.aiBoard.incomingShots)) {
        const [rStr, cStr] = k.split(',');
        const pos = getUprightCellLocalPos(Number(rStr), Number(cStr));
        const peg = new THREE.Mesh(pegGeo, outcome === 'hit' ? pegMats.hit : pegMats.miss);
        peg.position.copy(pos);
        peg.rotation.x = Math.PI / 2;
        peg.castShadow = !isSoftwareGl;
        uprightPegsGroup.add(peg);
      }

      state.pendingPegs.forEach((coord, idx) => {
        const pos = getUprightCellLocalPos(coord.row, coord.col);
        const peg = new THREE.Mesh(pegGeo, pegMats.pending);
        peg.position.copy(pos);
        peg.rotation.x = Math.PI / 2;
        peg.scale.setScalar(0.12);
        peg.renderOrder = 6;
        uprightPegsGroup.add(peg);
        animatedPegs.push({
          mesh: peg,
          targetScale: 1.06,
          bobPhase: idx * 1.4,
          isPending: true,
        });
      });

      // 4. Incoming opponent shots on Player's lower Blue grid
      clearGroup(lowerPegsGroup);
      for (const [k, outcome] of Object.entries(state.playerBoard.incomingShots)) {
        const [rStr, cStr] = k.split(',');
        const r = Number(rStr);
        const c = Number(cStr);
        const pos = getLowerCellLocalPos(r, c);
        const peg = new THREE.Mesh(pegGeo, outcome === 'hit' ? pegMats.hit : pegMats.miss);
        peg.position.set(pos.x, pos.y + (outcome === 'hit' ? 0.28 : 0.02), pos.z);
        peg.castShadow = !isSoftwareGl;
        lowerPegsGroup.add(peg);
      }

      // Brief ghosty-grey target indicators when AI locks its 2-shot volley
      state.aiPendingPegs.forEach((coord, idx) => {
        const pos = getLowerCellLocalPos(coord.row, coord.col);
        const peg = new THREE.Mesh(pegGeo, pegMats.pending);
        peg.position.set(pos.x, pos.y + 0.34, pos.z);
        peg.scale.setScalar(0.2);
        peg.renderOrder = 6;
        lowerPegsGroup.add(peg);
        animatedPegs.push({
          mesh: peg,
          targetScale: 1.05,
          bobPhase: idx * 1.2,
          isPending: true,
        });
      });

      if (state.phase !== 'setup') {
        clearGroup(setupGhostGroup);
      }
    }

    const burstTimeouts: number[] = [];
    let cameraShake = 0;

    function spawnBurstOnSurface(
      worldPos: THREE.Vector3,
      surfaceQuat: THREE.Quaternion,
      isHit: boolean,
      isSunk: boolean
    ) {
      // Derive orthonormal basis aligned to the struck board's plane facing the active view:
      // tangentU = local X, tangentV = local Y, normal = local +Z (outward toward viewer / sky)
      const normal = new THREE.Vector3(0, 0, 1).applyQuaternion(surfaceQuat).normalize();
      const tangentU = new THREE.Vector3(1, 0, 0).applyQuaternion(surfaceQuat).normalize();
      const tangentV = new THREE.Vector3(0, 1, 0).applyQuaternion(surfaceQuat).normalize();
      const pullBackGravity = normal.clone().multiplyScalar(-7.4);

      if (isHit) {
        flashLight.position.copy(worldPos).addScaledVector(normal, 0.85);
        flashLight.intensity = isSunk ? 20 : 13;
        cameraShake = Math.max(cameraShake, isSunk ? 0.24 : 0.13);

        // 1. Blinding incandescent fireball core expanding straight out of the struck slot
        const coreMat = new THREE.MeshBasicMaterial({
          color: 0xfff3c4,
          transparent: true,
          opacity: 0.96,
        });
        const core = new THREE.Mesh(coreGeo, coreMat);
        core.position.copy(worldPos).addScaledVector(normal, 0.08);
        particleGroup.add(core);
        activeParticles.push({
          mesh: core,
          vel: normal.clone().multiplyScalar(0.55),
          gravity: new THREE.Vector3(),
          life: 0,
          maxLife: isSunk ? 0.42 : 0.28,
          kind: 'core',
          maxScale: isSunk ? 3.4 : 2.3,
        });

        // 2. Concentric fiery blast shockwave rings lying perfectly flush to the board face
        for (let rIdx = 0; rIdx < (isSunk ? 2 : 1); rIdx++) {
          const shockMat = new THREE.MeshBasicMaterial({
            color: rIdx === 0 ? 0xffb703 : 0xf97316,
            transparent: true,
            opacity: 0.92,
            side: THREE.DoubleSide,
            depthWrite: false,
          });
          const ring = new THREE.Mesh(ringGeo, shockMat);
          ring.position.copy(worldPos).addScaledVector(normal, 0.05 + rIdx * 0.06);
          ring.quaternion.copy(surfaceQuat);
          particleGroup.add(ring);
          activeParticles.push({
            mesh: ring,
            vel: normal.clone().multiplyScalar(0.25),
            gravity: new THREE.Vector3(),
            life: 0,
            maxLife: 0.48 + rIdx * 0.18,
            kind: 'ring',
            maxScale: isSunk ? 8.2 + rIdx * 2.5 : 5.8,
          });
        }

        // 3. High-velocity incandescent embers & armor shrapnel bursting out along the board normal
        const sparkCount = isSunk ? 34 : 22;
        for (let i = 0; i < sparkCount; i++) {
          const mat = new THREE.MeshStandardMaterial({
            color: i % 3 === 0 ? 0xfef08a : i % 3 === 1 ? 0xff9f1c : 0xef4444,
            emissive: 0xff5a1f,
            emissiveIntensity: 1.85,
            roughness: 0.25,
            transparent: true,
            opacity: 1,
          });
          const m = new THREE.Mesh(sparkGeo, mat);
          m.position.copy(worldPos);
          const angle = Math.random() * Math.PI * 2;
          const radial = 1.2 + Math.random() * (isSunk ? 3.8 : 2.7);
          const outward = 2.0 + Math.random() * (isSunk ? 3.6 : 2.5);
          const vel = normal
            .clone()
            .multiplyScalar(outward)
            .addScaledVector(tangentU, Math.cos(angle) * radial)
            .addScaledVector(tangentV, Math.sin(angle) * radial);
          particleGroup.add(m);
          activeParticles.push({
            mesh: m,
            vel,
            gravity: pullBackGravity.clone(),
            life: 0,
            maxLife: 0.55 + Math.random() * 0.42,
            kind: 'fire',
          });
        }

        // 4. Billowing dark explosion smoke clouds drifting out toward the viewer & rising
        const smokeCount = isSunk ? 14 : 9;
        for (let i = 0; i < smokeCount; i++) {
          const mat = new THREE.MeshStandardMaterial({
            color: i % 2 === 0 ? 0x1e293b : 0x334155,
            roughness: 0.95,
            transparent: true,
            opacity: 0.72,
          });
          const m = new THREE.Mesh(smokeGeo, mat);
          m.position.copy(worldPos).addScaledVector(normal, 0.12);
          const angle = Math.random() * Math.PI * 2;
          const spread = 0.25 + Math.random() * 0.85;
          const vel = normal
            .clone()
            .multiplyScalar(1.0 + Math.random() * 1.3)
            .addScaledVector(tangentU, Math.cos(angle) * spread)
            .addScaledVector(tangentV, Math.sin(angle) * spread + 0.35);
          particleGroup.add(m);
          activeParticles.push({
            mesh: m,
            vel,
            gravity: new THREE.Vector3(),
            life: 0,
            maxLife: 1.05 + Math.random() * 0.55,
            kind: 'smoke',
          });
        }
      } else {
        // Intense bomb water-plunge geyser column shooting straight out along board normal
        cameraShake = Math.max(cameraShake, 0.045);

        const colMat = new THREE.MeshStandardMaterial({
          color: 0xf0f9ff,
          emissive: 0x38bdf8,
          emissiveIntensity: 0.35,
          roughness: 0.22,
          transparent: true,
          opacity: 0.88,
        });
        const colMesh = new THREE.Mesh(columnGeo, colMat);
        colMesh.position.copy(worldPos);
        // Align cylinder's +Y axis directly along the board's outward normal
        colMesh.quaternion.setFromUnitVectors(new THREE.Vector3(0, 1, 0), normal);
        colMesh.scale.set(0.55, 0.2, 0.55);
        particleGroup.add(colMesh);
        activeParticles.push({
          mesh: colMesh,
          vel: new THREE.Vector3(),
          gravity: new THREE.Vector3(),
          life: 0,
          maxLife: 0.62,
          kind: 'column',
          maxScale: 2.0,
        });

        // 24 high-pressure sea splash spray droplets erupting along the board normal
        for (let i = 0; i < 24; i++) {
          const m = new THREE.Mesh(dropGeo, splashMat.clone());
          m.position.copy(worldPos);
          const angle = Math.random() * Math.PI * 2;
          const radial = 0.7 + Math.random() * 2.15;
          const outward = 2.4 + Math.random() * 2.8;
          const vel = normal
            .clone()
            .multiplyScalar(outward)
            .addScaledVector(tangentU, Math.cos(angle) * radial)
            .addScaledVector(tangentV, Math.sin(angle) * radial);
          particleGroup.add(m);
          activeParticles.push({
            mesh: m,
            vel,
            gravity: pullBackGravity.clone(),
            life: 0,
            maxLife: 0.52 + Math.random() * 0.36,
            kind: 'splash',
          });
        }

        // Dual expanding whitewater foam ripple rings aligned flush to the struck grid face
        for (let rIdx = 0; rIdx < 2; rIdx++) {
          const rMat = new THREE.MeshBasicMaterial({
            color: rIdx === 0 ? 0xf0f9ff : 0x7dd3fc,
            transparent: true,
            opacity: 0.88 - rIdx * 0.15,
            side: THREE.DoubleSide,
            depthWrite: false,
          });
          const ring = new THREE.Mesh(ringGeo, rMat);
          ring.position.copy(worldPos).addScaledVector(normal, 0.04 + rIdx * 0.04);
          ring.quaternion.copy(surfaceQuat);
          particleGroup.add(ring);
          activeParticles.push({
            mesh: ring,
            vel: new THREE.Vector3(),
            gravity: new THREE.Vector3(),
            life: 0,
            maxLife: 0.58 + rIdx * 0.22,
            kind: 'ring',
            maxScale: 6.0 + rIdx * 2.4,
          });
        }
      }
    }

    const lowerSurfaceQuat = new THREE.Quaternion().setFromEuler(
      new THREE.Euler(-Math.PI / 2, 0, 0)
    );

    function triggerResolutionBurst(res: TurnResolution) {
      playerConsole.root.updateMatrixWorld(true);
      const uprightQuat = new THREE.Quaternion();
      playerConsole.uprightGroup.getWorldQuaternion(uprightQuat);

      // Stagger each shot's 3D burst by 220ms to lock tightly with its bomb splash / explosion SFX
      res.results.forEach((shot, idx) => {
        const fireShotBurst = () => {
          if (disposed) return;
          playerConsole.root.updateMatrixWorld(true);
          if (res.shooter === 'player1') {
            const local = getUprightCellLocalPos(shot.coord.row, shot.coord.col);
            local.z += 0.14;
            const world = local.clone().applyMatrix4(playerConsole.uprightGroup.matrixWorld);
            spawnBurstOnSurface(
              world,
              uprightQuat,
              shot.kind === 'Hit',
              shot.kind === 'Hit' && shot.isSunk
            );
          } else {
            const local = getLowerCellLocalPos(shot.coord.row, shot.coord.col);
            local.y += shot.kind === 'Hit' ? 0.34 : 0.08;
            const world = local.clone().applyMatrix4(playerConsole.root.matrixWorld);
            spawnBurstOnSurface(
              world,
              lowerSurfaceQuat,
              shot.kind === 'Hit',
              shot.kind === 'Hit' && shot.isSunk
            );
          }
        };

        if (idx === 0) {
          fireShotBurst();
        } else {
          const tid = window.setTimeout(fireShotBurst, idx * 220);
          burstTimeouts.push(tid);
        }
      });
    }

    function setCameraGoal(preset: CameraPreset, mode: ViewportAspectMode) {
      const cfg = CAMERA_PRESETS[mode][preset];
      goalPos.set(...cfg.pos);
      goalTarget.set(...cfg.target);
      goalFov = cfg.fov;
      transitionActive = true;
    }

    function applyLightingPreset(preset: LightingPreset) {
      const cfg = LIGHTING_THEMES[preset];
      scene.background = new THREE.Color(cfg.bgHex);
      scene.fog = new THREE.FogExp2(cfg.fogHex, cfg.fogDensity);
      renderer.toneMappingExposure = cfg.exposure;
      scene.environmentIntensity = cfg.envIntensity;

      const nextSkyTex = createSkyDomeTexture(cfg.skyStops);
      skyMat.map = nextSkyTex;
      skyMat.needsUpdate = true;
      skyTex.dispose();
      skyTex = nextSkyTex;

      hemi.color.setHex(cfg.hemiSky);
      hemi.groundColor.setHex(cfg.hemiGround);
      hemi.intensity = cfg.hemiIntensity;

      keyLight.color.setHex(cfg.keyColor);
      keyLight.intensity = cfg.keyIntensity;
      keyLight.position.set(...cfg.keyPos);

      fillLight.color.setHex(cfg.fillColor);
      fillLight.intensity = cfg.fillIntensity;
      fillLight.position.set(...cfg.fillPos);

      rimLight.color.setHex(cfg.rimColor);
      rimLight.intensity = cfg.rimIntensity;
      rimLight.position.set(...cfg.rimPos);

      oceanMat.color.setHex(cfg.oceanColor);
      oceanMat.roughness = cfg.oceanRoughness;
      oceanMat.metalness = cfg.oceanMetalness;
      oceanMat.needsUpdate = true;
    }

    function refreshSetupGhost() {
      if (matchRef.current.phase === 'setup' && setupShipRef.current) {
        const anchor = currentHoverBoard === 'lower' && currentHoverCoord ? currentHoverCoord : lastSetupCoord;
        updateSetupGhost(anchor);
      } else {
        updateSetupGhost(null);
      }
    }

    sceneCtrlRef.current = {
      syncBoardState,
      triggerResolutionBurst,
      setCameraGoal,
      refreshSetupGhost,
      applyLightingPreset,
    };

    // Initial board sync
    syncBoardState();
    if (!isSoftwareGl) {
      renderer.compile(scene, camera);
    }

    // Raycasting on dedicated layer 1 (distinguish click vs orbit drag)
    const raycaster = new THREE.Raycaster();
    raycaster.layers.set(1);
    const pointerNdc = new THREE.Vector2();
    let pointerDownPos = { x: 0, y: 0 };
    let lastHoverTs = 0;

    function getHitCell(clientX: number, clientY: number): {
      board: 'upright' | 'lower';
      coord: Coord;
    } | null {
      const rect = renderer.domElement.getBoundingClientRect();
      pointerNdc.x = ((clientX - rect.left) / rect.width) * 2 - 1;
      pointerNdc.y = -((clientY - rect.top) / rect.height) * 2 + 1;
      raycaster.setFromCamera(pointerNdc, camera);

      const state = matchRef.current;
      const targets =
        state.phase === 'setup'
          ? playerConsole.lowerCellMeshes
          : state.phase === 'player_turn'
            ? playerConsole.uprightCellMeshes
            : [];
      if (targets.length === 0) return null;

      const hits = raycaster.intersectObjects(targets, false);
      if (hits.length === 0) return null;
      const data = hits[0].object.userData as { board: 'upright' | 'lower'; row: number; col: number };
      return { board: data.board, coord: { row: data.row, col: data.col } };
    }

    function onPointerDown(e: PointerEvent) {
      pointerDownPos = { x: e.clientX, y: e.clientY };
      if (e.pointerType === 'touch') {
        lastHoverTs = 0;
        onPointerMove(e);
      }
    }

    function onPointerMove(e: PointerEvent) {
      const now = performance.now();
      if (now - lastHoverTs < 32) return;
      lastHoverTs = now;

      const hit = getHitCell(e.clientX, e.clientY);
      const state = matchRef.current;

      if (hit && hit.board === 'upright' && state.phase === 'player_turn') {
        const alreadyFired = Boolean(state.aiBoard.incomingShots[coordKey(hit.coord)]);
        if (!alreadyFired) {
          const pos = getUprightCellLocalPos(hit.coord.row, hit.coord.col);
          uprightReticle.position.set(pos.x, pos.y, pos.z + 0.04);
          uprightReticle.visible = true;
          lowerReticle.visible = false;
          renderer.domElement.style.cursor = 'pointer';
        } else {
          uprightReticle.visible = false;
          renderer.domElement.style.cursor = 'not-allowed';
        }
        if (
          !currentHoverCoord ||
          currentHoverCoord.row !== hit.coord.row ||
          currentHoverCoord.col !== hit.coord.col ||
          currentHoverBoard !== 'upright'
        ) {
          currentHoverCoord = hit.coord;
          currentHoverBoard = 'upright';
          callbacksRef.current.onHoverCoordChange?.(hit.coord, 'upright');
        }
      } else if (hit && hit.board === 'lower' && state.phase === 'setup') {
        const pos = getLowerCellLocalPos(hit.coord.row, hit.coord.col);
        lowerReticle.position.set(pos.x, pos.y + 0.04, pos.z);
        lowerReticle.visible = true;
        uprightReticle.visible = false;
        renderer.domElement.style.cursor = 'pointer';
        if (
          !currentHoverCoord ||
          currentHoverCoord.row !== hit.coord.row ||
          currentHoverCoord.col !== hit.coord.col ||
          currentHoverBoard !== 'lower'
        ) {
          currentHoverCoord = hit.coord;
          currentHoverBoard = 'lower';
          lastSetupCoord = hit.coord;
          updateSetupGhost(hit.coord);
          callbacksRef.current.onHoverCoordChange?.(hit.coord, 'lower');
        }
      } else {
        uprightReticle.visible = false;
        lowerReticle.visible = false;
        renderer.domElement.style.cursor = 'default';
        if (currentHoverCoord !== null) {
          currentHoverCoord = null;
          currentHoverBoard = null;
          // Keep unplaced ghost anchored on lastSetupCoord so clicking Rotate spins it live!
          if (state.phase === 'setup' && setupShipRef.current) {
            updateSetupGhost(lastSetupCoord);
          } else {
            updateSetupGhost(null);
          }
          callbacksRef.current.onHoverCoordChange?.(null, null);
        }
      }
    }

    function onPointerUp(e: PointerEvent) {
      if (e.pointerType !== 'touch' && e.button !== 0) return;
      const dist = Math.hypot(e.clientX - pointerDownPos.x, e.clientY - pointerDownPos.y);
      const maxMove = e.pointerType === 'touch' ? 28 : 10;
      if (dist > maxMove) return;
      const hit = getHitCell(e.clientX, e.clientY);
      if (!hit) return;

      if (hit.board === 'upright' && matchRef.current.phase === 'player_turn') {
        callbacksRef.current.onClickTargetCell(hit.coord);
      } else if (hit.board === 'lower' && matchRef.current.phase === 'setup') {
        lastSetupCoord = hit.coord;
        callbacksRef.current.onClickSetupCell(hit.coord);
      }
    }

    function onContextMenu(e: MouseEvent) {
      if (matchRef.current.phase === 'setup') {
        e.preventDefault();
        callbacksRef.current.onRotateSetupShip?.();
      }
    }

    renderer.domElement.addEventListener('pointerdown', onPointerDown);
    renderer.domElement.addEventListener('pointermove', onPointerMove);
    renderer.domElement.addEventListener('pointerup', onPointerUp);
    renderer.domElement.addEventListener('contextmenu', onContextMenu);

    // ResizeObserver for crisp 16:9 / 9:16 responsive framing
    const resizeObserver = new ResizeObserver(() => {
      const w = container.clientWidth || 1;
      const h = container.clientHeight || 1;
      camera.aspect = w / h;
      camera.updateProjectionMatrix();
      renderer.setSize(w, h);
    });
    resizeObserver.observe(container);

    // WebGL context loss guard
    const onContextLost = (e: Event) => {
      e.preventDefault();
    };
    renderer.domElement.addEventListener('webglcontextlost', onContextLost);

    // Animation loop with software-WebGL afterDraw pacing
    const clock = new THREE.Clock();
    let frameId = 0;
    let disposed = false;

    function afterDraw(cb: () => void) {
      const gl = renderer.getContext() as WebGL2RenderingContext;
      const sync = gl.fenceSync(gl.SYNC_GPU_COMMANDS_COMPLETE, 0);
      gl.flush();
      const poll = () => {
        if (disposed) return;
        const state = sync && gl.getSyncParameter(sync, gl.SYNC_STATUS);
        if (state === gl.UNSIGNALED) {
          frameId = window.setTimeout(poll, 5);
        } else {
          if (sync) gl.deleteSync(sync);
          frameId = window.setTimeout(cb, 80);
        }
      };
      frameId = window.setTimeout(poll, 5);
    }

    let waveFrameCounter = 0;

    function tick() {
      if (disposed) return;
      const dt = Math.min(clock.getDelta(), 0.08);
      const elapsed = clock.getElapsedTime();

      // Multi-octave ocean swell animation with specular normal updates
      const posAttr = oceanGeo.attributes.position;
      for (let i = 0; i < posAttr.count; i++) {
        const x = posAttr.getX(i);
        const z = posAttr.getZ(i);
        const wave =
          Math.sin(x * 0.16 + elapsed * 1.15) * 0.18 +
          Math.cos(z * 0.14 + elapsed * 0.9) * 0.15 +
          Math.sin((x + z) * 0.09 - elapsed * 0.65) * 0.09;
        posAttr.setY(i, oceanBaseY[i] + wave);
      }
      posAttr.needsUpdate = true;
      waveFrameCounter += 1;
      if (!isSoftwareGl || waveFrameCounter % 3 === 0) {
        oceanGeo.computeVertexNormals();
      }

      // Smooth damped situation-driven camera glide
      if (transitionActive) {
        const lambda = 5.4;
        camera.position.x = THREE.MathUtils.damp(camera.position.x, goalPos.x, lambda, dt);
        camera.position.y = THREE.MathUtils.damp(camera.position.y, goalPos.y, lambda, dt);
        camera.position.z = THREE.MathUtils.damp(camera.position.z, goalPos.z, lambda, dt);

        currentLookAt.x = THREE.MathUtils.damp(currentLookAt.x, goalTarget.x, lambda, dt);
        currentLookAt.y = THREE.MathUtils.damp(currentLookAt.y, goalTarget.y, lambda, dt);
        currentLookAt.z = THREE.MathUtils.damp(currentLookAt.z, goalTarget.z, lambda, dt);

        if (Math.abs(camera.fov - goalFov) > 0.05) {
          camera.fov = THREE.MathUtils.damp(camera.fov, goalFov, lambda, dt);
          camera.updateProjectionMatrix();
        }

        _vec3A.copy(camera.position).sub(goalPos);
        _vec3B.copy(currentLookAt).sub(goalTarget);
        if (_vec3A.lengthSq() < 0.001 && _vec3B.lengthSq() < 0.001) {
          camera.position.copy(goalPos);
          currentLookAt.copy(goalTarget);
          transitionActive = false;
        }
      }

      camera.lookAt(currentLookAt);

      // Smooth live 90-degree rotation & glide for the setup ship ghost
      if (ghostVisual) {
        const gLambda = 16;
        ghostVisual.mesh.rotation.y = THREE.MathUtils.damp(
          ghostVisual.mesh.rotation.y,
          ghostVisual.targetRotY,
          gLambda,
          dt
        );
        ghostVisual.mesh.position.x = THREE.MathUtils.damp(
          ghostVisual.mesh.position.x,
          ghostVisual.targetPos.x,
          gLambda,
          dt
        );
        ghostVisual.mesh.position.y = THREE.MathUtils.damp(
          ghostVisual.mesh.position.y,
          ghostVisual.targetPos.y,
          gLambda,
          dt
        );
        ghostVisual.mesh.position.z = THREE.MathUtils.damp(
          ghostVisual.mesh.position.z,
          ghostVisual.targetPos.z,
          gLambda,
          dt
        );
      }

      // Smooth live rotation & repositioning for placed warships on the lower grid
      for (const visual of placedShipVisuals.values()) {
        const sLambda = 15;
        visual.mesh.rotation.y = THREE.MathUtils.damp(
          visual.mesh.rotation.y,
          visual.targetRotY,
          sLambda,
          dt
        );
        visual.mesh.rotation.z = THREE.MathUtils.damp(
          visual.mesh.rotation.z,
          visual.targetRotZ,
          sLambda,
          dt
        );
        visual.mesh.position.x = THREE.MathUtils.damp(
          visual.mesh.position.x,
          visual.targetPos.x,
          sLambda,
          dt
        );
        visual.mesh.position.y = THREE.MathUtils.damp(
          visual.mesh.position.y,
          visual.targetPos.y,
          sLambda,
          dt
        );
        visual.mesh.position.z = THREE.MathUtils.damp(
          visual.mesh.position.z,
          visual.targetPos.z,
          sLambda,
          dt
        );
      }

      // Pending ghosty-grey peg spring-in & subtle breathing float
      for (const ap of animatedPegs) {
        const cur = ap.mesh.scale.x;
        const next = THREE.MathUtils.damp(cur, ap.targetScale, 12, dt);
        const pulse = ap.isPending ? 1 + Math.sin(elapsed * 4.2 + ap.bobPhase) * 0.04 : 1;
        ap.mesh.scale.setScalar(next * pulse);
      }

      // Explosion flash decay
      if (flashLight.intensity > 0.05) {
        flashLight.intensity = THREE.MathUtils.damp(flashLight.intensity, 0, 7.5, dt);
      }

      // Subtle camera impact shake on explosions/bomb splashes
      if (cameraShake > 0.002) {
        const sx = (Math.random() - 0.5) * cameraShake;
        const sy = (Math.random() - 0.5) * cameraShake;
        camera.lookAt(currentLookAt.x + sx, currentLookAt.y + sy, currentLookAt.z);
        cameraShake = THREE.MathUtils.damp(cameraShake, 0, 10, dt);
      } else {
        cameraShake = 0;
        camera.lookAt(currentLookAt);
      }

      // Advance view-oriented splash & explosion particles
      for (let i = activeParticles.length - 1; i >= 0; i--) {
        const p = activeParticles[i];
        p.life += dt;
        const ratio = p.life / p.maxLife;
        if (ratio >= 1) {
          particleGroup.remove(p.mesh);
          (p.mesh.material as THREE.Material).dispose();
          activeParticles.splice(i, 1);
          continue;
        }
        if (p.kind === 'ring') {
          p.mesh.position.addScaledVector(p.vel, dt);
          const targetMax = p.maxScale ?? 6.5;
          p.mesh.scale.setScalar(1 + Math.pow(ratio, 0.72) * targetMax);
          (p.mesh.material as THREE.MeshBasicMaterial).opacity = (1 - ratio) * 0.9;
        } else if (p.kind === 'core') {
          p.mesh.position.addScaledVector(p.vel, dt);
          const s = 0.6 + Math.sin(ratio * Math.PI * 0.85) * (p.maxScale ?? 2.4);
          p.mesh.scale.setScalar(Math.max(0.1, s));
          (p.mesh.material as THREE.MeshBasicMaterial).opacity = Math.max(0, 1 - ratio * 1.15);
        } else if (p.kind === 'column') {
          // Towering water plume shoots out along board normal, widens slightly, then collapses
          const heightCurve = Math.sin(Math.pow(ratio, 0.6) * Math.PI);
          const widthCurve = 0.55 + ratio * 0.85;
          p.mesh.scale.set(
            widthCurve,
            Math.max(0.08, heightCurve * (p.maxScale ?? 2.0)),
            widthCurve
          );
          (p.mesh.material as THREE.MeshStandardMaterial).opacity = Math.max(0, (1 - ratio) * 0.92);
        } else if (p.kind === 'smoke') {
          p.mesh.position.addScaledVector(p.vel, dt);
          p.mesh.scale.setScalar(0.85 + ratio * 2.8);
          (p.mesh.material as THREE.MeshStandardMaterial).opacity = (1 - ratio) * 0.62;
        } else {
          p.vel.addScaledVector(p.gravity, dt);
          p.mesh.position.addScaledVector(p.vel, dt);
          p.mesh.scale.setScalar(Math.max(0.05, 1 - ratio * 0.85));
          (p.mesh.material as THREE.MeshStandardMaterial).opacity = 1 - ratio;
        }
      }

      renderer.render(scene, camera);

      if (isSoftwareGl) {
        afterDraw(tick);
      } else {
        frameId = requestAnimationFrame(tick);
      }
    }

    tick();

    return () => {
      disposed = true;
      cancelAnimationFrame(frameId);
      clearTimeout(frameId);
      for (const tid of burstTimeouts) {
        window.clearTimeout(tid);
      }
      resizeObserver.disconnect();
      renderer.domElement.removeEventListener('pointerdown', onPointerDown);
      renderer.domElement.removeEventListener('pointermove', onPointerMove);
      renderer.domElement.removeEventListener('pointerup', onPointerUp);
      renderer.domElement.removeEventListener('contextmenu', onContextMenu);
      renderer.domElement.removeEventListener('webglcontextlost', onContextLost);
      playerConsole.texturesToDispose.forEach((t) => t.dispose());
      contactShadowTex.dispose();
      envTex.dispose();
      skyTex.dispose();
      skyGeo.dispose();
      skyMat.dispose();
      pegGeo.dispose();
      pegMats.pending.dispose();
      pegMats.hit.dispose();
      pegMats.miss.dispose();
      oceanGeo.dispose();
      oceanMat.dispose();
      dropGeo.dispose();
      sparkGeo.dispose();
      smokeGeo.dispose();
      coreGeo.dispose();
      columnGeo.dispose();
      ringGeo.dispose();
      reticleGeo.dispose();
      reticleMat.dispose();
      renderer.dispose();
      if (renderer.domElement.parentNode === container) {
        container.removeChild(renderer.domElement);
      }
      sceneCtrlRef.current = null;
    };
  }, []);

  // Sync 3D board meshes when match state changes
  useEffect(() => {
    sceneCtrlRef.current?.syncBoardState();
  }, [match]);

  // Smooth camera transition when preset or 16:9 / 9:16 aspect mode changes
  useEffect(() => {
    sceneCtrlRef.current?.setCameraGoal(cameraPreset, aspectMode);
  }, [cameraPreset, aspectMode]);

  // Live lighting preset switch (Studio Daylight / Naval Dusk / Golden Hour)
  useEffect(() => {
    sceneCtrlRef.current?.applyLightingPreset(lightingPreset);
  }, [lightingPreset]);

  // Trigger 3D splash/explosion particle bursts strictly upon turn confirmation
  useEffect(() => {
    if (!lastBurstEvent) return;
    sceneCtrlRef.current?.triggerResolutionBurst(lastBurstEvent.resolution);
  }, [lastBurstEvent]);

  // Refresh setup ghost live when rotation, selected ship, or placed ships change
  useEffect(() => {
    sceneCtrlRef.current?.refreshSetupGhost();
  }, [selectedShipForSetup, setupOrientation, match.phase, match.playerBoard.ships]);

  return (
    <div
      ref={mountRef}
      className="w-full h-full relative overflow-hidden select-none"
      aria-label="3D Battleship Tabletop Arena"
    />
  );
};
