import * as THREE from "three";

import { GRILLE_FRAG, GRILLE_VERT } from "./shaders";

interface Handle {
  dispose: () => void;
}

/** Procedural 1930s broadcast microphone with neon rim lighting and a soft idle float. */
export function createHeroScene(canvas: HTMLCanvasElement, onReady: () => void): Handle {
  const renderer = new THREE.WebGLRenderer({ canvas, antialias: false, alpha: true, powerPreference: "high-performance" });
  renderer.toneMapping = THREE.ACESFilmicToneMapping;
  renderer.toneMappingExposure = 1.05;
  renderer.outputColorSpace = THREE.SRGBColorSpace;
  renderer.setPixelRatio(Math.min(window.devicePixelRatio || 1, 1.5));

  const scene = new THREE.Scene();
  const camera = new THREE.PerspectiveCamera(32, 1, 0.1, 60);
  camera.position.set(0, 0.55, 7.4);

  const disposables: Array<{ dispose: () => void }> = [];
  const mic = new THREE.Group();
  scene.add(mic);

  // --- Materials ------------------------------------------------------------
  const brass = new THREE.MeshStandardMaterial({ color: 0xc9a24b, metalness: 0.95, roughness: 0.28 });
  const dark = new THREE.MeshStandardMaterial({ color: 0x17131d, metalness: 0.85, roughness: 0.32 });
  const crimson = new THREE.MeshStandardMaterial({
    color: 0x7a0a1a,
    metalness: 0.6,
    roughness: 0.4,
    emissive: 0x2a0409,
    emissiveIntensity: 1.4,
  });
  disposables.push(brass, dark, crimson);

  // --- Head + grille --------------------------------------------------------
  const headGeometry = new THREE.CapsuleGeometry(0.42, 0.52, 10, 30);
  const head = new THREE.Mesh(headGeometry, dark);
  head.rotation.z = Math.PI / 2;
  head.position.y = 0.74;
  mic.add(head);
  disposables.push(headGeometry);

  const grilleMaterial = new THREE.ShaderMaterial({
    vertexShader: GRILLE_VERT,
    fragmentShader: GRILLE_FRAG,
    transparent: true,
    depthWrite: false,
    blending: THREE.AdditiveBlending,
    uniforms: {
      uTime: { value: 0 },
      uGold: { value: new THREE.Color(0xc9a24b) },
      uRed: { value: new THREE.Color(0xe0122b) },
    },
  });
  const grilleGeometry = new THREE.CapsuleGeometry(0.435, 0.52, 10, 40);
  const grille = new THREE.Mesh(grilleGeometry, grilleMaterial);
  grille.rotation.z = Math.PI / 2;
  grille.position.y = 0.74;
  mic.add(grille);
  disposables.push(grilleGeometry, grilleMaterial);

  const rimGeometry = new THREE.TorusGeometry(0.44, 0.02, 8, 40);
  const rim = new THREE.Mesh(rimGeometry, brass);
  rim.rotation.y = Math.PI / 2;
  rim.position.y = 0.74;
  mic.add(rim);
  disposables.push(rimGeometry);

  // --- Yoke + stem + base ---------------------------------------------------
  const yokeGeometry = new THREE.TorusGeometry(0.7, 0.028, 8, 64);
  const yoke = new THREE.Mesh(yokeGeometry, brass);
  yoke.position.set(0, 0.6, -0.02);
  yoke.rotation.x = 0.12;
  mic.add(yoke);
  disposables.push(yokeGeometry);

  const stemGeometry = new THREE.CylinderGeometry(0.05, 0.085, 0.98, 24);
  const stem = new THREE.Mesh(stemGeometry, dark);
  stem.position.y = -0.02;
  mic.add(stem);
  disposables.push(stemGeometry);

  const collarGeometry = new THREE.TorusGeometry(0.09, 0.018, 8, 28);
  const collar = new THREE.Mesh(collarGeometry, brass);
  collar.position.y = -0.14;
  collar.rotation.x = Math.PI / 2;
  mic.add(collar);
  disposables.push(collarGeometry);

  const baseGeometry = new THREE.CylinderGeometry(0.34, 0.44, 0.1, 36);
  const base = new THREE.Mesh(baseGeometry, crimson);
  base.position.y = -0.6;
  mic.add(base);
  disposables.push(baseGeometry);

  const baseRingGeometry = new THREE.TorusGeometry(0.42, 0.016, 8, 48);
  const baseRing = new THREE.Mesh(baseRingGeometry, brass);
  baseRing.position.y = -0.55;
  baseRing.rotation.x = Math.PI / 2;
  mic.add(baseRing);
  disposables.push(baseRingGeometry);

  // --- Halo rings behind the emblem ----------------------------------------
  const haloOuter = new THREE.Mesh(
    new THREE.TorusGeometry(1.52, 0.012, 6, 96),
    new THREE.MeshBasicMaterial({ color: 0xc9a24b, transparent: true, opacity: 0.34 }),
  );
  haloOuter.position.set(0, 0.45, -1);
  mic.add(haloOuter);
  disposables.push(haloOuter.geometry, haloOuter.material);

  const haloInner = new THREE.Mesh(
    new THREE.TorusGeometry(1.74, 0.008, 6, 96),
    new THREE.MeshBasicMaterial({ color: 0xe0122b, transparent: true, opacity: 0.26, blending: THREE.AdditiveBlending }),
  );
  haloInner.position.set(0, 0.45, -1.15);
  mic.add(haloInner);
  disposables.push(haloInner.geometry, haloInner.material);

  // --- NPA nameplate --------------------------------------------------------
  const plateCanvas = document.createElement("canvas");
  plateCanvas.width = 256;
  plateCanvas.height = 96;
  const plateCtx = plateCanvas.getContext("2d");
  if (plateCtx) {
    plateCtx.fillStyle = "#0b0910";
    plateCtx.fillRect(0, 0, 256, 96);
    plateCtx.strokeStyle = "rgba(201,162,75,0.75)";
    plateCtx.lineWidth = 3;
    plateCtx.strokeRect(6, 6, 244, 84);
    plateCtx.fillStyle = "#c9a24b";
    plateCtx.font = "600 46px Georgia, serif";
    plateCtx.textAlign = "center";
    plateCtx.textBaseline = "middle";
    plateCtx.fillText("N P A", 128, 50);
  }
  const plateTexture = new THREE.CanvasTexture(plateCanvas);
  plateTexture.colorSpace = THREE.SRGBColorSpace;
  const plate = new THREE.Mesh(
    new THREE.PlaneGeometry(0.46, 0.17),
    new THREE.MeshBasicMaterial({ map: plateTexture, transparent: true }),
  );
  plate.position.set(0, -0.3, 0.35);
  mic.add(plate);
  disposables.push(plateTexture, plate.geometry, plate.material);

  // --- Lights ---------------------------------------------------------------
  scene.add(new THREE.AmbientLight(0x2a2233, 1.1));
  const key = new THREE.DirectionalLight(0xffd9a0, 1.5);
  key.position.set(3.2, 5, 4);
  scene.add(key);
  const rimRed = new THREE.PointLight(0xff2038, 26, 12);
  rimRed.position.set(-2.4, 1.5, 2.4);
  scene.add(rimRed);
  const rimCyan = new THREE.PointLight(0x19f2e6, 9, 9);
  rimCyan.position.set(2.7, -0.9, 1.9);
  scene.add(rimCyan);

  // --- Runtime --------------------------------------------------------------
  let width = 1;
  let height = 1;
  let frame = 0;
  let elapsed = 0;
  let last = performance.now();
  let running = true;
  let onScreen = true;
  let pointerX = 0;
  let pointerY = 0;

  const resize = () => {
    const parent = canvas.parentElement;
    width = Math.max(1, parent?.clientWidth ?? 320);
    height = Math.max(1, parent?.clientHeight ?? 380);
    renderer.setSize(width, height, false);
    camera.aspect = width / height;
    camera.updateProjectionMatrix();
  };

  const onPointer = (event: PointerEvent) => {
    pointerX = (event.clientX / window.innerWidth) * 2 - 1;
    pointerY = (event.clientY / window.innerHeight) * 2 - 1;
  };

  const setRunning = () => {
    const next = !document.hidden && onScreen;
    if (next && !running) {
      running = true;
      last = performance.now();
      frame = requestAnimationFrame(tick);
      return;
    }
    running = next;
  };

  const onVisibility = () => setRunning();

  const tick = (now: number) => {
    if (!running) return;
    frame = requestAnimationFrame(tick);
    const delta = Math.min(0.05, (now - last) / 1000);
    last = now;
    elapsed += delta;

    mic.position.y = Math.sin(elapsed * 0.62) * 0.035;
    mic.rotation.y = Math.sin(elapsed * 0.34) * 0.14 + pointerX * 0.32;
    mic.rotation.z = pointerY * 0.04;
    yoke.rotation.z = Math.sin(elapsed * 0.4) * 0.06;
    haloInner.rotation.z = elapsed * 0.11;
    haloOuter.rotation.z = -elapsed * 0.07;
    grilleMaterial.uniforms.uTime!.value = elapsed;

    camera.position.x = pointerX * 0.42;
    camera.position.y = 0.55 - pointerY * 0.3;
    camera.lookAt(0, 0.35, 0);

    renderer.render(scene, camera);
  };

  resize();
  window.addEventListener("resize", resize);
  window.addEventListener("pointermove", onPointer, { passive: true });
  document.addEventListener("visibilitychange", onVisibility);
  const observer = new ResizeObserver(resize);
  if (canvas.parentElement) observer.observe(canvas.parentElement);
  const inView = new IntersectionObserver(
    (entries) => {
      onScreen = entries[0]?.isIntersecting ?? true;
      setRunning();
    },
    { threshold: 0 },
  );
  inView.observe(canvas);
  onReady();
  frame = requestAnimationFrame(tick);

  return {
    dispose() {
      running = false;
      cancelAnimationFrame(frame);
      window.removeEventListener("resize", resize);
      window.removeEventListener("pointermove", onPointer);
      document.removeEventListener("visibilitychange", onVisibility);
      observer.disconnect();
      inView.disconnect();
      for (const item of disposables) item.dispose();
      renderer.dispose();
    },
  };
}
