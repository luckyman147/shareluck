import * as THREE from "three";
import { RoundedBoxGeometry } from "three/addons/geometries/RoundedBoxGeometry.js";
import { DAY, END, NOW, START, type Piece } from "./day";
import { Ribbon, type Shape } from "./ribbon";

const PAPER = "#EDF1EE";
const INK = "#1D2B2A";
// The screen. The sidebar picture is 960 by 2502 points, 300 points for one unit.
const HIGH = 8.34;
const WIDE = 14.8;
const SIDE = 3.2;
const FLOOR = 1.35;
const LENGTH = 20;

const lerp = THREE.MathUtils.lerp;
const smooth = THREE.MathUtils.smoothstep;
const v = (x: number, y: number, z: number) => new THREE.Vector3(x, y, z);
const turn = (x: number, y: number, z: number) => new THREE.Quaternion().setFromEuler(new THREE.Euler(x, y, z));

interface Stage {
  eye: THREE.Vector3;
  look: THREE.Vector3;
  /** On narrow screens the camera steps back by this factor. */
  back: number;
  shape: Shape;
  place: THREE.Vector3;
  facing: THREE.Quaternion;
}

const flat: Pick<Stage, "shape" | "place" | "facing"> = {
  shape: { length: LENGTH, width: 1.3, height: 0.62, bend: 0, until: END },
  place: v(0, 0, 0),
  facing: turn(-Math.PI / 2, 0, 0),
};
const where = (minute: number) => ((minute - START) / (END - START) - 0.5) * LENGTH;
const AWAY = where(709);
const FOCUS = where(887);
const RING = 2.7;

/** One view for each part of the page. */
const STAGES: Stage[] = [
  {
    eye: v(17.5, 8.4, 20.5),
    look: v(1.7, 5.55, 0),
    back: 0.98,
    // Exactly on the strip in the picture of the sidebar.
    shape: { length: (END - START) * (250.5 / 60 / 300), width: 0.124, height: 0.11, bend: 0, until: NOW },
    place: v(WIDE / 2 - SIDE + 120 / 300, FLOOR + HIGH - (247 + ((END - START) / 2) * (250.5 / 60)) / 300, 0.14),
    facing: turn(0, 0, -Math.PI / 2),
  },
  { ...flat, eye: v(-15.5, 6.6, 11.5), look: v(-3.6, 0, 0), back: 1.1 },
  { ...flat, eye: v(AWAY - 3.4, 4.1, 9.4), look: v(AWAY + 0.5, 1.25, 0), back: 0.95 },
  { ...flat, eye: v(FOCUS - 3.4, 4.1, 9.4), look: v(FOCUS + 0.2, 1.45, 0), back: 0.95 },
  { ...flat, eye: v(-9, 17, 15), look: v(0.5, 0, 0), back: 1.25 },
  {
    eye: v(-5.6, 5.4, 15.6),
    look: v(0.2, 3.35, 0),
    back: 1,
    shape: { length: RING * Math.PI * 2, width: 0.98, height: 0.62, bend: 1, until: END },
    place: v(0, RING + 0.5, 0),
    facing: turn(0, 0, Math.PI),
  },
];

export interface Hover {
  piece: Piece;
  x: number;
  y: number;
}

export interface View {
  /** A whole number is a part of the page; in between, the scene is on its way. */
  go(position: number): void;
  toggle(on: boolean): void;
  language(lang: string): void;
  point(x: number, y: number): Hover | null;
  leave(): void;
  /** Called after each drawn picture with the place of the round button. */
  onDraw: (button: { x: number; y: number; size: number; shown: boolean }) => void;
}

function lettering(text: string) {
  const canvas = document.createElement("canvas");
  canvas.width = canvas.height = 128;
  const c = canvas.getContext("2d")!;
  c.font = '500 76px "Radio Canada", sans-serif';
  c.textAlign = "center";
  c.textBaseline = "middle";
  c.fillStyle = "#55635F";
  c.fillText(text, 64, 68);
  const texture = new THREE.CanvasTexture(canvas);
  texture.colorSpace = THREE.SRGBColorSpace;
  return texture;
}

/** What someone works in while the sidebar is there: a plain document. */
function desktop() {
  const canvas = document.createElement("canvas");
  canvas.width = 1480;
  canvas.height = 834;
  const c = canvas.getContext("2d")!;
  c.fillStyle = "#B9C9C2";
  c.fillRect(0, 0, 1480, 834);
  c.fillStyle = "#F8FAF8";
  c.beginPath();
  c.roundRect(90, 84, 990, 750, [8, 8, 0, 0]);
  c.fill();
  c.fillStyle = "#DDE4DF";
  c.fillRect(90, 126, 990, 2);
  c.fillStyle = INK;
  c.fillRect(230, 206, 420, 26);
  c.fillStyle = "#C5CFC9";
  [700, 660, 690, 520, 0, 680, 700, 610, 0, 690, 640, 700, 380].forEach((wide, i) => c.fillRect(230, 280 + i * 34, wide, 9));
  const texture = new THREE.CanvasTexture(canvas);
  texture.colorSpace = THREE.SRGBColorSpace;
  return texture;
}

export function createView(canvas: HTMLCanvasElement, base: string, calm: boolean): View {
  const renderer = new THREE.WebGLRenderer({ canvas, antialias: true, alpha: true });
  renderer.shadowMap.enabled = true;
  renderer.localClippingEnabled = true;
  const scene = new THREE.Scene();
  scene.fog = new THREE.Fog(PAPER, 30, 58);
  const camera = new THREE.PerspectiveCamera(30, 1, 0.1, 120);

  scene.add(new THREE.HemisphereLight("#FFFFFF", "#C9D4CE", 2.1));
  const sun = new THREE.DirectionalLight("#FFF7E8", 2.1);
  sun.position.set(-9, 17, 13);
  sun.castShadow = true;
  sun.shadow.mapSize.set(2048, 2048);
  sun.shadow.radius = 5;
  sun.shadow.bias = -0.0015;
  sun.shadow.normalBias = 0.05;
  Object.assign(sun.shadow.camera, { left: -14, right: 14, top: 13, bottom: -11, near: 4, far: 48 });
  scene.add(sun);
  const floor = new THREE.Mesh(new THREE.PlaneGeometry(90, 90), new THREE.ShadowMaterial({ color: INK, opacity: 0.2 }));
  floor.rotation.x = -Math.PI / 2;
  floor.receiveShadow = true;
  scene.add(floor);

  const loader = new THREE.TextureLoader();
  const sharp = renderer.capabilities.getMaxAnisotropy();
  const pictures = new Map<string, THREE.Texture>();
  const picture = (name: string) => {
    let texture = pictures.get(name);
    if (!texture) {
      texture = loader.load(`${base}app/${name}.png`, wake);
      texture.colorSpace = THREE.SRGBColorSpace;
      texture.anisotropy = sharp;
      pictures.set(name, texture);
    }
    return texture;
  };

  // The screen, with the sidebar on its right edge.
  const computer = new THREE.Group();
  const dark = new THREE.MeshStandardMaterial({ color: INK, roughness: 0.55 });
  const frame = new THREE.Mesh(new RoundedBoxGeometry(WIDE + 0.36, HIGH + 0.36, 0.34, 4, 0.12), dark);
  frame.position.set(0, FLOOR + HIGH / 2, -0.18);
  const glass = new THREE.Mesh(new THREE.PlaneGeometry(WIDE, HIGH), new THREE.MeshBasicMaterial({ map: desktop() }));
  glass.position.set(0, FLOOR + HIGH / 2, 0.005);
  const neck = new THREE.Mesh(new THREE.BoxGeometry(1.7, 2.6, 0.22), dark);
  neck.position.set(0, 1.3, -0.5);
  const foot = new THREE.Mesh(new RoundedBoxGeometry(4.6, 0.14, 2.6, 3, 0.06), dark);
  foot.position.set(0, 0.07, -0.4);
  for (const part of [frame, neck, foot]) part.castShadow = part.receiveShadow = true;
  computer.add(frame, glass, neck, foot);
  scene.add(computer);

  // What slides past the edge of the screen is cut off there.
  const edge = new THREE.Plane(v(-1, 0, 0), WIDE / 2);
  const side = new THREE.Group();
  const face = new THREE.MeshBasicMaterial({ clippingPlanes: [edge] });
  const rim = new THREE.MeshBasicMaterial({ color: "#C5CFC9", clippingPlanes: [edge] });
  const panel = new THREE.Mesh(new THREE.BoxGeometry(SIDE, HIGH, 0.12), [rim, rim, rim, rim, face, rim]);
  panel.position.set(WIDE / 2 - SIDE / 2, FLOOR + HIGH / 2, 0.075);
  side.add(panel);
  computer.add(side);

  // The round button: the same day, bent into a small ring.
  const knob = new THREE.Group();
  const disc = new THREE.Mesh(new THREE.CylinderGeometry(0.42, 0.42, 0.14, 48), new THREE.MeshStandardMaterial({ color: "#F8FAF8", roughness: 0.7 }));
  disc.rotation.x = Math.PI / 2;
  disc.castShadow = true;
  const small = new Ribbon();
  small.update({ length: 0.29 * Math.PI * 2, width: 0.115, height: 0.05, bend: 1, until: NOW });
  small.rotation.z = Math.PI;
  small.position.z = 0.07;
  knob.add(disc, small);
  computer.add(knob);

  const ribbon = new Ribbon();
  scene.add(ribbon);
  for (const { mesh } of [...ribbon.bars, ...small.bars]) mesh.userData.kind = "bar";

  const hours = new THREE.Group();
  for (let hour = 9; hour <= 17; hour++) {
    const label = new THREE.Mesh(
      new THREE.PlaneGeometry(0.8, 0.8),
      new THREE.MeshBasicMaterial({ map: lettering(String(hour)), transparent: true, depthWrite: false }),
    );
    label.position.set(where(hour * 60), 0.012, 1.15);
    label.rotation.x = -Math.PI / 2;
    hours.add(label);
  }
  scene.add(hours);

  /** Pictures of the app that stand on the ribbon. */
  const card = (wide: number, high: number) => {
    const rim = new THREE.Mesh(new THREE.BoxGeometry(wide + 0.07, high + 0.07, 0.12), new THREE.MeshStandardMaterial({ color: "#55635F", roughness: 0.8 }));
    // A post, so that it is clear which place on the ribbon it is about.
    const post = new THREE.Mesh(new THREE.BoxGeometry(0.07, 1.2, 0.07), rim.material);
    post.position.set(0, -high / 2 - 0.6, 0);
    rim.position.z = -0.03;
    rim.castShadow = post.castShadow = true;
    const front = new THREE.MeshBasicMaterial();
    const border = new THREE.MeshStandardMaterial({ color: "#55635F", roughness: 0.8 });
    const mesh = new THREE.Mesh(new THREE.BoxGeometry(wide, high, 0.09), [border, border, border, border, front, border]);
    mesh.add(rim, post);
    mesh.userData.front = front;
    scene.add(mesh);
    return mesh;
  };
  const awayCard = card(3.1, 3.1 * (378 / 816));
  const timerCard = card(3.1, 3.1 * (396 / 792));

  // What the page asks for, and what is shown right now.
  const wish = { position: 0, on: 1, grow: 1 };
  const shown = { position: 0, on: 0, grow: 0 };
  if (calm) Object.assign(shown, wish);
  let hovered: Piece | null = null;
  let running = false;
  const timer = new THREE.Timer();
  timer.connect(document);
  const ray = new THREE.Raycaster();
  const size = { wide: 0, high: 0, narrow: false };
  const eye = v(0, 0, 0);
  const look = v(0, 0, 0);

  function arrange() {
    const from = Math.min(Math.floor(shown.position), STAGES.length - 2);
    const k = shown.position - from;
    const [a, b] = [STAGES[from], STAGES[from + 1]];
    eye.lerpVectors(a.eye, b.eye, k);
    look.lerpVectors(a.look, b.look, k);
    const back = size.narrow ? lerp(a.back, b.back, k) * Math.max(1, 1.12 / camera.aspect) : Math.max(1, 1.7 / camera.aspect);
    camera.position.copy(look).addScaledVector(eye.sub(look), back);
    camera.lookAt(look);

    // The first and the last way are the ones on which the ribbon changes.
    const shape = {} as Shape;
    for (const key of ["length", "width", "height", "bend", "until"] as const) shape[key] = lerp(a.shape[key], b.shape[key], k);
    const slid = (1 - shown.on) * (SIDE + 0.3);
    const home = 1 - smooth(shown.position, 0, 0.35);
    ribbon.position.lerpVectors(a.place, b.place, k);
    ribbon.position.x += slid * home;
    ribbon.quaternion.slerpQuaternions(a.facing, b.facing, k);
    // Lifts the ribbon clear of the floor while it turns.
    if (from !== 0) ribbon.position.y += Math.sin(k * Math.PI) * (from === STAGES.length - 2 ? 0.6 : 0);
    ribbon.update(shape, shown.grow);
    const cut = shown.position < 0.02 ? [edge] : null;
    ribbon.traverse((part) => {
      if (part instanceof THREE.Mesh) (part.material as THREE.Material).clippingPlanes = cut;
    });

    computer.visible = shown.position < 0.9;
    const leaving = smooth(shown.position, 0.05, 0.9);
    computer.position.set(leaving * 6, 0, -leaving * 48);
    side.position.x = slid;
    knob.position.set(WIDE / 2 - lerp(0.62, SIDE, shown.on), FLOOR + HIGH / 2, 0.3);

    const lying = smooth(shown.position, 0.75, 1) * (1 - smooth(shown.position, 4, 4.35));
    hours.visible = lying > 0;
    for (const label of hours.children) ((label as THREE.Mesh).material as THREE.MeshBasicMaterial).opacity = lying;

    const near = (stage: number) => 1 - smooth(Math.abs(shown.position - stage), 0.25, 0.75);
    const stand = (mesh: THREE.Mesh, amount: number, x: number, y: number, high: number) => {
      mesh.visible = amount > 0.01;
      mesh.scale.setScalar(Math.max(amount, 0.01));
      mesh.position.set(x, y + (high * amount) / 2, 0);
      mesh.rotation.y = Math.atan2(camera.position.x - x, camera.position.z) * 0.7;
    };
    stand(awayCard, near(2), AWAY, 1.15, 3.1 * (378 / 816));
    stand(timerCard, near(3), FOCUS, 1.35, 3.1 * (396 / 792));
  }

  const spot = v(0, 0, 0);
  function draw() {
    arrange();
    renderer.render(scene, camera);
    knob.getWorldPosition(spot).project(camera);
    const x = ((spot.x + 1) / 2) * size.wide;
    const y = ((1 - spot.y) / 2) * size.high;
    const far = camera.position.distanceTo(knob.getWorldPosition(spot));
    view.onDraw({ x, y, size: (0.84 / (2 * far * Math.tan((camera.fov * Math.PI) / 360))) * size.high, shown: shown.position < 0.25 });
  }

  function step() {
    timer.update();
    const delta = Math.min(timer.getDelta(), 0.05);
    let moving = false;
    const near = (now: number, goal: number, speed: number) => {
      const next = calm || Math.abs(goal - now) < 0.0008 ? goal : lerp(now, goal, 1 - Math.exp(-speed * delta));
      if (next !== goal) moving = true;
      return next;
    };
    shown.position = near(shown.position, wish.position, 7);
    shown.on = near(shown.on, wish.on, 6);
    // The bars rise once the sidebar is there.
    if (shown.on > 0.9 || shown.grow > 0 || wish.position > 0) shown.grow = near(shown.grow, wish.grow, 1.8);
    else moving = true;
    for (const bar of ribbon.bars) bar.lift = near(bar.lift, bar.piece === hovered ? 1 : 0, 12);
    draw();
    if (!moving) {
      renderer.setAnimationLoop(null);
      running = false;
    }
  }

  /** Draws only while something moves. */
  function wake() {
    if (running) return;
    running = true;
    timer.reset();
    renderer.setAnimationLoop(step);
  }

  function fit() {
    size.wide = canvas.clientWidth;
    size.high = canvas.clientHeight;
    size.narrow = window.innerWidth < 860;
    renderer.setPixelRatio(Math.min(window.devicePixelRatio, 2));
    renderer.setSize(size.wide, size.high, false);
    camera.aspect = size.wide / size.high;
    // The text is on the left, so the middle of the scene moves to the right.
    if (size.narrow) camera.setViewOffset(size.wide, size.high, 0, -size.high * 0.07, size.wide, size.high);
    else camera.setViewOffset(size.wide, size.high, -size.wide * 0.215, -size.high * 0.02, size.wide, size.high);
    camera.updateProjectionMatrix();
    wake();
  }

  const view: View = {
    go(position) {
      wish.position = position;
      wake();
    },
    toggle(on) {
      wish.on = on ? 1 : 0;
      wake();
    },
    language(lang) {
      face.map = picture(`sidebar-${lang}`);
      (awayCard.userData.front as THREE.MeshBasicMaterial).map = picture(`away-${lang}`);
      (timerCard.userData.front as THREE.MeshBasicMaterial).map = picture(`timer-${lang}`);
      for (const m of [face, awayCard.userData.front, timerCard.userData.front]) m.needsUpdate = true;
      wake();
    },
    point(x, y) {
      ray.setFromCamera(new THREE.Vector2((x / size.wide) * 2 - 1, 1 - (y / size.high) * 2), camera);
      const hit = ray.intersectObjects(ribbon.bars.filter((b) => b.mesh.visible).map((b) => b.mesh), false)[0];
      const piece = hit ? (ribbon.bars.find((b) => b.mesh === hit.object)?.piece ?? null) : null;
      if (piece !== hovered) {
        hovered = piece;
        wake();
      }
      return piece && { piece, x, y };
    },
    leave() {
      if (hovered) {
        hovered = null;
        wake();
      }
    },
    onDraw: () => {},
  };
  new ResizeObserver(fit).observe(canvas);
  fit();
  return view;
}

export const PARTS = STAGES.length;
export const TOTAL = DAY.reduce((sum, p) => sum + p.to - p.from, 0);
