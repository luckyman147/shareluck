import * as THREE from "three";
import { COLOURS, DAY, END, START, type Piece } from "./day";

/** How the ribbon lies. `bend` goes from 0, straight, to 1, a closed ring. */
export interface Shape {
  length: number;
  width: number;
  height: number;
  bend: number;
  /** Pieces after this minute have not happened yet. */
  until: number;
}

interface Bar {
  mesh: THREE.Mesh<THREE.BufferGeometry, THREE.MeshStandardMaterial>;
  from: number;
  to: number;
  sections: number;
  piece?: Piece;
  /** Extra height under the pointer. */
  lift: number;
}

const EMPTY = "#D3DCD6";
const FACES = 5;

/** A day as one strip of coloured bars that can lie straight or bend into a ring. */
export class Ribbon extends THREE.Group {
  readonly bars: Bar[] = [];
  private readonly track: Bar;

  constructor() {
    super();
    this.track = this.bar(START, END, EMPTY);
    for (const piece of DAY) this.bars.push({ ...this.bar(piece.from, piece.to, COLOURS[piece.kind]), piece });
  }

  private bar(from: number, to: number, colour: string): Bar {
    // One section every 5 minutes keeps the ring round.
    const sections = Math.max(2, Math.ceil((to - from) / 5) + 1);
    const corners = sections * FACES * 2 + 12;
    const geometry = new THREE.BufferGeometry();
    geometry.setAttribute("position", new THREE.BufferAttribute(new Float32Array(corners * 3), 3));
    geometry.setAttribute("normal", new THREE.BufferAttribute(new Float32Array(corners * 3), 3));
    const index: number[] = [];
    for (let i = 0; i + 1 < sections; i++) {
      for (let f = 0; f < FACES; f++) {
        const a = (i * FACES + f) * 2;
        const next = a + FACES * 2;
        index.push(a, next, a + 1, a + 1, next, next + 1);
      }
    }
    const cap = sections * FACES * 2;
    for (let k = 1; k < 5; k++) index.push(cap, cap + k, cap + k + 1, cap + 6, cap + 6 + k + 1, cap + 6 + k);
    geometry.setIndex(index);
    const mesh = new THREE.Mesh(geometry, new THREE.MeshStandardMaterial({ color: colour, roughness: 0.8, shadowSide: THREE.DoubleSide }));
    mesh.castShadow = mesh.receiveShadow = true;
    mesh.frustumCulled = false;
    this.add(mesh);
    return { mesh, from, to, sections, lift: 0 };
  }

  /** `grow` from 0 to 1 raises the bars one after the other. */
  update(shape: Shape, grow = 1) {
    this.lay(this.track, shape, shape.height * 0.12, 1, END);
    this.bars.forEach((bar, i) => {
      const own = THREE.MathUtils.smoothstep(grow * (this.bars.length + 3) - i, 0, 3);
      bar.mesh.visible = own > 0.001 && bar.from < shape.until;
      if (bar.mesh.visible) this.lay(bar, shape, shape.height * (0.13 + own * 0.87 + bar.lift * 0.5), 0.985, Math.min(bar.to, shape.until));
    });
  }

  private lay(bar: Bar, { length, width, height, bend }: Shape, top: number, wide: number, to: number) {
    const place = bar.mesh.geometry.getAttribute("position") as THREE.BufferAttribute;
    const light = bar.mesh.geometry.getAttribute("normal") as THREE.BufferAttribute;
    const half = (width * wide) / 2;
    const cut = Math.min(height * 0.1, top * 0.4, half * 0.2);
    const profile = [[-half, 0], [-half, top - cut], [-half + cut, top], [half - cut, top], [half, top - cut], [half, 0]] as const;
    const slope = Math.SQRT1_2;
    const normals = [[-1, 0], [-slope, slope], [0, 1], [slope, slope], [1, 0]] as const;
    const angle = bend * Math.PI * 2;
    const radius = angle > 1e-4 ? length / angle : 0;
    const centre = radius ? (radius * (1 - Math.cos(angle / 2))) / 2 : 0;
    // Neighbours keep a hair of space, so that two bars read as two.
    const gap = length * 0.0006;
    const at = (minute: number) => ((minute - START) / (END - START) - 0.5) * length;
    const [first, last] = [at(bar.from) + gap, at(to) - gap];
    const put = (n: number, s: number, [v, h]: readonly [number, number], [nv, nh, nt]: readonly [number, number, number]) => {
      const turn = radius ? s / radius : 0;
      const [sin, cos] = [Math.sin(turn), Math.cos(turn)];
      const x = radius ? radius * sin : s;
      const y = (radius ? -radius * (1 - cos) : 0) + centre;
      place.setXYZ(n, x + sin * v, y + cos * v, h);
      light.setXYZ(n, sin * nv + cos * nt, cos * nv - sin * nt, nh);
    };
    for (let i = 0; i < bar.sections; i++) {
      const s = first + ((last - first) * i) / (bar.sections - 1);
      for (let f = 0; f < FACES; f++) {
        const [nv, nh] = normals[f];
        put((i * FACES + f) * 2, s, profile[f], [nv, nh, 0]);
        put((i * FACES + f) * 2 + 1, s, profile[f + 1], [nv, nh, 0]);
      }
    }
    const cap = bar.sections * FACES * 2;
    profile.forEach((p, k) => {
      put(cap + k, first, p, [0, 0, -1]);
      put(cap + 6 + k, last, p, [0, 0, 1]);
    });
    place.needsUpdate = light.needsUpdate = true;
    // Only needed for finding the bar under the pointer.
    bar.mesh.geometry.boundingSphere = null;
  }
}
