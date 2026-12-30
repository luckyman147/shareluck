import { useEffect, useRef, useState, type KeyboardEvent, type PointerEvent } from "react";
import { api, type Piece } from "../lib/api";
import { minutes } from "../lib/dates";
import * as rules from "../lib/knob";
import { colour, share as shareOf, type Range } from "../lib/strip";
import type { Texts } from "../lib/texts";

interface Props {
  t: Texts;
  open: boolean;
  toggle: () => void;
  /** Height of the button's centre, from 0 (top) to 1 (bottom). */
  knob: number;
  time: string;
  /** The same day as on the strip, bent into a ring. */
  pieces: Piece[];
  range: Range;
  /** During a break the dot is hollow. */
  paused: boolean;
}

const RADIUS = 14.75;

/** The round button on the screen edge. Click: sidebar on or off. Hold or drag: move it. */
export function Knob({ t, open, toggle, knob, time, pieces, range, paused }: Props) {
  const [height, setHeight] = useState(window.innerHeight);
  const [place, setPlace] = useState(knob);
  /** While dragging: the centre in px. */
  const [dragged, setDragged] = useState<number | null>(null);
  const [grip, setGrip] = useState<"" | "press" | "held">("");
  const [stretch, setStretch] = useState(0);
  const drag = useRef<{ startY: number; lastY: number; from: number; lifted: boolean } | null>(null);
  const moved = useRef(false);
  const holdTimer = useRef(0);
  const calmTimer = useRef(0);
  const restTimer = useRef(0);

  useEffect(() => {
    const resize = () => setHeight(window.innerHeight);
    window.addEventListener("resize", resize);
    return () => {
      window.removeEventListener("resize", resize);
      for (const timer of [holdTimer, calmTimer, restTimer]) clearTimeout(timer.current);
    };
  }, []);

  const centre = dragged ?? rules.clampCentre(place * height, height);

  /** Gives the window its small shape back once the button has stopped moving. */
  const rest = (y: number) => {
    setPlace(y / height);
    clearTimeout(restTimer.current);
    restTimer.current = window.setTimeout(() => void api.knobRest(y / height), rules.SETTLE_MS);
  };
  const lift = () => {
    if (!drag.current) return;
    clearTimeout(holdTimer.current);
    clearTimeout(restTimer.current);
    drag.current.lifted = true;
    moved.current = true;
    void api.knobBusy();
    setGrip("held");
    setDragged(drag.current.from);
  };

  const down = (e: PointerEvent<HTMLButtonElement>) => {
    if (e.button !== 0) return;
    e.currentTarget.setPointerCapture(e.pointerId);
    // Positions on the screen: they stay right even if the window changes shape during the drag.
    drag.current = { startY: e.screenY, lastY: e.screenY, from: centre, lifted: false };
    moved.current = false;
    setGrip("press");
    clearTimeout(holdTimer.current);
    holdTimer.current = window.setTimeout(lift, rules.HOLD_MS);
  };
  const move = (e: PointerEvent) => {
    const d = drag.current;
    if (!d) return;
    const by = e.screenY - d.startY;
    if (!d.lifted && Math.abs(by) < rules.START_PX) return;
    if (!d.lifted) lift();
    setDragged(rules.clampCentre(d.from + by, height));
    setStretch(rules.stretch(e.screenY - d.lastY));
    d.lastY = e.screenY;
    clearTimeout(calmTimer.current);
    calmTimer.current = window.setTimeout(() => setStretch(0), 70);
  };
  const up = () => {
    const d = drag.current;
    if (!d) return;
    drag.current = null;
    clearTimeout(holdTimer.current);
    clearTimeout(calmTimer.current);
    setGrip("");
    setStretch(0);
    setDragged(null);
    if (d.lifted) rest(rules.settle(centre, height));
    // The click that follows a drag arrives just after this event.
    setTimeout(() => (moved.current = false), 60);
  };
  const keys = (e: KeyboardEvent) => {
    const by = e.key === "ArrowUp" ? -rules.KEY_STEP : e.key === "ArrowDown" ? rules.KEY_STEP : 0;
    if (!by) return;
    e.preventDefault();
    void api.knobBusy();
    rest(rules.clampCentre(centre + by, height));
  };

  const share = Math.max(0, Math.min(1, (minutes(time) - range.start) / (range.end - range.start)));
  const angle = share * 2 * Math.PI - Math.PI / 2;
  const label = `${open ? t.hide : t.show}. ${t.knobKeys}`;

  return (
    <>
      <div className={`rail ${grip === "held" ? "show" : ""}`}>
        <span />
      </div>
      <button
        className={`knob ${grip} ${open ? "" : "off"}`}
        style={{ top: centre - 22 }}
        aria-label={label}
        aria-expanded={open}
        title={grip ? undefined : open ? t.hideTip : t.showTip}
        onClick={() => !moved.current && toggle()}
        onPointerDown={down}
        onPointerMove={move}
        onPointerUp={up}
        onPointerCancel={up}
        onKeyDown={keys}
        onContextMenu={(e) => e.preventDefault()}
      >
        <svg
          aria-hidden="true"
          width="40"
          height="40"
          viewBox="0 0 40 40"
          fill="none"
          style={grip === "held" ? { transform: `scale(${1.3 - stretch}, ${1.3 + stretch})` } : undefined}
        >
          <circle cx="20" cy="20" r="18.75" fill="var(--paper)" stroke="var(--soft)" />
          <circle cx="20" cy="20" r={RADIUS} stroke="var(--empty)" strokeWidth="4" />
          {pieces.map((x) => {
            const { from, to } = shareOf(x, range);
            // No longer than the way to the next piece, and never too short to be seen.
            const length = Math.max(0.8, (to - from) * 100);
            return <circle key={x.start} cx="20" cy="20" r={RADIUS} pathLength="100" stroke={colour(x.category)} strokeWidth="4" strokeDasharray={`${length} ${100 - length}`} strokeDashoffset={-from * 100} transform="rotate(-90 20 20)" />;
          })}
          <circle className="charge" cx="20" cy="20" r="18.75" pathLength="100" stroke="var(--ink)" strokeWidth="2.5" transform="rotate(-90 20 20)" />
          <circle cx={20 + RADIUS * Math.cos(angle)} cy={20 + RADIUS * Math.sin(angle)} r="3" fill={paused ? "var(--paper)" : "var(--ink)"} stroke={paused ? "var(--ink)" : "var(--paper)"} strokeWidth="1.5" />
          <g stroke="var(--ink)" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round">
            <path className="turn" d="M18 15.5l4.5 4.5-4.5 4.5" />
            <path className="updown" d="M16.5 17l3.5-3.5 3.5 3.5M16.5 23l3.5 3.5 3.5-3.5" />
          </g>
        </svg>
      </button>
    </>
  );
}
