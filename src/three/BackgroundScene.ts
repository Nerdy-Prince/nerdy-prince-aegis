import * as THREE from "three";

import { POST_FRAG, POST_VERT, SUNBURST_FRAG, SUNBURST_VERT } from "./shaders";

interface Handle {
  dispose: () => void;
}

const BONE = new THREE.Color(0xede6d8);
const GOLD = new THREE.Color(0xc9a24b);
const RED = new THREE.Color(0xe0122b);

function mulberry32(seed: number): () => number {
  let a = seed;
  return () => {
    a |= 0;
    a = (a + 0x6d2b79f5) | 0;
    let t = Math.imul(a ^ (a >>> 15), 1 | a);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

function radialTexture(): THREE.CanvasTexture {
  const size = 64;
  const canvas = document.createElement("canvas");
  canvas.width = size;
  canvas.height = size;
  const ctx = canvas.getContext("2d");
  if (ctx) {
    const gradient = ctx.createRadialGradient(size / 2, size / 2, 0, size / 2, size / 2, size / 2);
    gradient.addColorStop(0, "rgba(237,230,216,1)");
    gradient.addColorStop(0.35, "rgba(237,230,216,0.5)");
    gradient.addColorStop(1, "rgba(237,230,216,0)");
    ctx.fillStyle = gradient;
    ctx.fillRect(0, 0, size, size);
  }
  const texture = new THREE.CanvasTexture(canvas);
  texture.colorSpace = THREE.SRGBColorSpace;
  return texture;
}

/**
 * The ambient layer: deco sunburst, radio rings, a distant wireframe skyline, dust, and
 * a single fullscreen post pass (scanlines, grain, chromatic aberration, glitch).
 * Kept to a handful of draw calls with an adaptive quality governor.
 */
export function createBackgroundScene(canvas: HTMLCanvasElement, onReady: () => void): Handle {
  const renderer = new THREE.WebGLRenderer({ canvas, antialias: false, alpha: true, powerPreference: "high-performance" });
  renderer.toneMapping = THREE.ACESFilmicToneMapping;
  renderer.toneMappingExposure = 1.08;
  renderer.outputColorSpace = THREE.SRGBColorSpace;

  const maxDpr = Math.min(window.devicePixelRatio || 1, 1.25);
  let pixelRatio = maxDpr;

  const scene = new THREE.Scene();
  scene.fog = new THREE.FogExp2(0x07060a, 0.048);

  const camera = new THREE.PerspectiveCamera(52, 1, 0.1, 90);
  camera.position.set(0, 0.4, 8);

  const disposables: Array<{ dispose: () => void }> = [];

  // --- Sunburst plane -------------------------------------------------------
  const sunMaterial = new THREE.ShaderMaterial({
    vertexShader: SUNBURST_VERT,
    fragmentShader: SUNBURST_FRAG,
    transparent: true,
    depthWrite: false,
    blending: THREE.AdditiveBlending,
    uniforms: {
      uTime: { value: 0 },
      uResolution: { value: new THREE.Vector2(1, 1) },
      uGold: { value: GOLD.clone() },
      uRed: { value: RED.clone() },
    },
  });
  const sunGeometry = new THREE.PlaneGeometry(34, 20);
  const sunburst = new THREE.Mesh(sunGeometry, sunMaterial);
  sunburst.position.set(0, 0.5, -9);
  scene.add(sunburst);
  disposables.push(sunGeometry, sunMaterial);

  // --- Radio rings ----------------------------------------------------------
  const ringGroup = new THREE.Group();
  ringGroup.position.set(0, 0.4, -3.5);
  ringGroup.rotation.x = 0.42;
  const ringSpecs: Array<[number, number, number, number]> = [
    [2.3, 0.006, 0xc9a24b, 0.26],
    [2.95, 0.005, 0xe0122b, 0.22],
    [3.7, 0.004, 0xc9a24b, 0.14],
  ];
  for (const [radius, tube, color, opacity] of ringSpecs) {
    const geometry = new THREE.TorusGeometry(radius, tube, 6, 96);
    const material = new THREE.MeshBasicMaterial({
      color,
      transparent: true,
      opacity,
      blending: THREE.AdditiveBlending,
      depthWrite: false,
    });
    ringGroup.add(new THREE.Mesh(geometry, material));
    disposables.push(geometry, material);
  }
  scene.add(ringGroup);

  // --- Wireframe skyline ----------------------------------------------------
  const random = mulberry32(4821);
  const positions: number[] = [];
  const edges: ReadonlyArray<[number, number]> = [
    [0, 1], [1, 2], [2, 3], [3, 0],
    [4, 5], [5, 6], [6, 7], [7, 4],
    [0, 4], [1, 5], [2, 6], [3, 7],
  ];
  for (let x = -30; x <= 30; x += 2.8) {
    const jitter = x + (random() - 0.5) * 1.1;
    const depth = -15 - random() * 11;
    const width = 0.7 + random() * 1.7;
    const height = 1.2 + random() * 6.4;
    const x0 = jitter - width / 2;
    const x1 = jitter + width / 2;
    const base = -6.2;
    const top = base + height;
    const z0 = depth;
    const z1 = depth - 0.7;
    const corners: Array<[number, number, number]> = [
      [x0, base, z0], [x1, base, z0], [x1, top, z0], [x0, top, z0],
      [x0, base, z1], [x1, base, z1], [x1, top, z1], [x0, top, z1],
    ];
    for (const [a, b] of edges) {
      const first = corners[a]!;
      const second = corners[b]!;
      positions.push(...first, ...second);
    }
  }
  const skylineGeometry = new THREE.BufferGeometry();
  skylineGeometry.setAttribute("position", new THREE.Float32BufferAttribute(positions, 3));
  const skylineMaterial = new THREE.LineBasicMaterial({
    color: 0xc9a24b,
    transparent: true,
    opacity: 0.17,
    blending: THREE.AdditiveBlending,
    depthWrite: false,
  });
  const skyline = new THREE.LineSegments(skylineGeometry, skylineMaterial);
  scene.add(skyline);
  disposables.push(skylineGeometry, skylineMaterial);

  // --- Dust -----------------------------------------------------------------
  const dustCount = 380;
  const dustPositions = new Float32Array(dustCount * 3);
  const dustSpeeds = new Float32Array(dustCount);
  for (let index = 0; index < dustCount; index += 1) {
    dustPositions[index * 3] = (random() - 0.5) * 34;
    dustPositions[index * 3 + 1] = (random() - 0.5) * 16;
    dustPositions[index * 3 + 2] = -12 + random() * 15;
    dustSpeeds[index] = 0.05 + random() * 0.16;
  }
  const dustGeometry = new THREE.BufferGeometry();
  dustGeometry.setAttribute("position", new THREE.BufferAttribute(dustPositions, 3));
  const dustTexture = radialTexture();
  const dustMaterial = new THREE.PointsMaterial({
    color: BONE,
    map: dustTexture,
    size: 0.075,
    transparent: true,
    opacity: 0.5,
    depthWrite: false,
    blending: THREE.AdditiveBlending,
    sizeAttenuation: true,
  });
  const dust = new THREE.Points(dustGeometry, dustMaterial);
  scene.add(dust);
  disposables.push(dustGeometry, dustMaterial, dustTexture);

  // --- Post pass ------------------------------------------------------------
  const target = new THREE.WebGLRenderTarget(1, 1, {
    minFilter: THREE.LinearFilter,
    magFilter: THREE.LinearFilter,
    depthBuffer: true,
  });
  const postScene = new THREE.Scene();
  const postCamera = new THREE.OrthographicCamera(-1, 1, 1, -1, 0, 1);
  const postMaterial = new THREE.ShaderMaterial({
    vertexShader: POST_VERT,
    fragmentShader: POST_FRAG,
    depthTest: false,
    depthWrite: false,
    uniforms: {
      tDiffuse: { value: target.texture },
      uTime: { value: 0 },
      uGlitch: { value: 0 },
      uScan: { value: 0.55 },
      uGrain: { value: 0.55 },
      uAberration: { value: 0.12 },
      uVignette: { value: 0.5 },
      uResolution: { value: new THREE.Vector2(1, 1) },
    },
  });
  const postQuad = new THREE.Mesh(new THREE.PlaneGeometry(2, 2), postMaterial);
  postQuad.frustumCulled = false;
  postScene.add(postQuad);
  disposables.push(target, postMaterial, postQuad.geometry);

  // --- Runtime state --------------------------------------------------------
  let width = 1;
  let height = 1;
  let frame = 0;
  let elapsed = 0;
  let lastTime = performance.now();
  let glitch = 0;
  let postEnabled = true;
  let running = true;
  let tiltX = 0;
  let tiltY = 0;
  let targetTiltX = 0;
  let targetTiltY = 0;
  let sampleFrames = 0;
  let sampleTime = 0;

  const resize = () => {
    const parent = canvas.parentElement;
    width = Math.max(1, parent?.clientWidth ?? window.innerWidth);
    height = Math.max(1, parent?.clientHeight ?? window.innerHeight);
    renderer.setPixelRatio(pixelRatio);
    renderer.setSize(width, height, false);
    camera.aspect = width / height;
    camera.updateProjectionMatrix();
    const drawWidth = Math.floor(width * pixelRatio);
    const drawHeight = Math.floor(height * pixelRatio);
    target.setSize(drawWidth, drawHeight);
    (sunMaterial.uniforms.uResolution!.value as THREE.Vector2).set(width, height);
    (postMaterial.uniforms.uResolution!.value as THREE.Vector2).set(drawWidth, drawHeight);
  };

  const onPointer = (event: PointerEvent) => {
    targetTiltX = (event.clientX / window.innerWidth) * 2 - 1;
    targetTiltY = (event.clientY / window.innerHeight) * 2 - 1;
  };

  const onGlitch = () => {
    glitch = 1;
  };

  const onVisibility = () => {
    running = !document.hidden;
    if (running) {
      lastTime = performance.now();
      frame = requestAnimationFrame(tick);
    }
  };

  const tick = (now: number) => {
    if (!running) return;
    frame = requestAnimationFrame(tick);
    const delta = Math.min(0.05, (now - lastTime) / 1000);
    lastTime = now;
    elapsed += delta;

    // Adaptive quality: watch frame pacing and step down before it hurts.
    sampleFrames += 1;
    sampleTime += delta;
    if (sampleFrames >= 72) {
      const average = sampleTime / sampleFrames;
      if (average > 0.028 && postEnabled) {
        pixelRatio = Math.min(pixelRatio, 1);
        resize();
        postEnabled = false;
      } else if (average > 0.021 && pixelRatio > 1) {
        pixelRatio = 1;
        resize();
      }
      sampleFrames = 0;
      sampleTime = 0;
    }

    tiltX += (targetTiltX - tiltX) * 0.045;
    tiltY += (targetTiltY - tiltY) * 0.045;
    camera.position.x = tiltX * 0.7;
    camera.position.y = 0.4 - tiltY * 0.45;
    camera.lookAt(0, 0.4, -4);

    (sunMaterial.uniforms.uTime!.value = elapsed);
    ringGroup.rotation.z = elapsed * 0.028;
    ringGroup.rotation.y = Math.sin(elapsed * 0.09) * 0.18;
    skyline.position.x = tiltX * 0.6;
    dust.rotation.y = elapsed * 0.012;

    const dustArray = dustGeometry.getAttribute("position") as THREE.BufferAttribute;
    for (let index = 0; index < dustCount; index += 1) {
      const y = dustArray.getY(index) + dustSpeeds[index]! * delta;
      dustArray.setY(index, y > 8 ? -8 : y);
    }
    dustArray.needsUpdate = true;

    glitch *= Math.exp(-delta * 5.5);
    postMaterial.uniforms.uTime!.value = elapsed;
    postMaterial.uniforms.uGlitch!.value = glitch;

    if (postEnabled) {
      renderer.setRenderTarget(target);
      renderer.render(scene, camera);
      renderer.setRenderTarget(null);
      renderer.render(postScene, postCamera);
    } else {
      renderer.render(scene, camera);
    }
  };

  resize();
  window.addEventListener("resize", resize);
  window.addEventListener("pointermove", onPointer, { passive: true });
  window.addEventListener("aegis:glitch", onGlitch);
  document.addEventListener("visibilitychange", onVisibility);
  const observer = new ResizeObserver(resize);
  if (canvas.parentElement) observer.observe(canvas.parentElement);
  onReady();
  frame = requestAnimationFrame(tick);

  return {
    dispose() {
      running = false;
      cancelAnimationFrame(frame);
      window.removeEventListener("resize", resize);
      window.removeEventListener("pointermove", onPointer);
      window.removeEventListener("aegis:glitch", onGlitch);
      document.removeEventListener("visibilitychange", onVisibility);
      observer.disconnect();
      for (const item of disposables) item.dispose();
      renderer.dispose();
    },
  };
}
