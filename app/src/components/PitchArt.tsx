import type { CSSProperties } from "react";

/**
 * The start screen's backdrop: a football pitch seen from the stands. It is drawn, not a
 * picture, so it is sharp at any size and takes its colour from the theme (the lines and stripes are the accent,
 * faint). The lines draw themselves in when the screen opens (not when the system asks for less motion). Purely
 * decoration: hidden from screen readers and from the mouse.
 *
 * The pitch is to scale, 105 x 68 m, ten units to the metre.
 */
/** Which step of the drawing a line belongs to (the CSS turns it into a delay). */
const step = (i: number) => ({ "--step": i }) as CSSProperties;

export function PitchArt() {
  // the touchline-to-touchline mowing stripes, every other one tinted
  const stripes = Array.from({ length: 10 }, (_, i) => i).filter((i) => i % 2 === 0);
  const outerLine = <rect pathLength={1} style={step(0)} x={0} y={0} width={1050} height={680} />;
  const innerShapes = (
    <>
      <line pathLength={1} style={step(1)} x1={525} y1={0} x2={525} y2={680} />
      <circle pathLength={1} style={step(2)} cx={525} cy={340} r={91.5} />
      {/* penalty and goal areas, the penalty arcs and the goals */}
      <rect pathLength={1} style={step(3)} x={0} y={138.4} width={165} height={403.2} />
      <rect pathLength={1} style={step(3)} x={885} y={138.4} width={165} height={403.2} />
      <rect pathLength={1} style={step(4)} x={0} y={248.4} width={55} height={183.2} />
      <rect pathLength={1} style={step(4)} x={995} y={248.4} width={55} height={183.2} />
      <path pathLength={1} style={step(5)} d="M165 266.87 A91.5 91.5 0 0 1 165 413.13" />
      <path pathLength={1} style={step(5)} d="M885 266.87 A91.5 91.5 0 0 0 885 413.13" />
      <rect pathLength={1} style={step(6)} x={-20} y={303.4} width={20} height={73.2} />
      <rect pathLength={1} style={step(6)} x={1050} y={303.4} width={20} height={73.2} />
      {/* corner arcs */}
      <path pathLength={1} style={step(6)} d="M0 10 A10 10 0 0 0 10 0" />
      <path pathLength={1} style={step(6)} d="M1040 0 A10 10 0 0 0 1050 10" />
      <path pathLength={1} style={step(6)} d="M1050 670 A10 10 0 0 0 1040 680" />
      <path pathLength={1} style={step(6)} d="M10 680 A10 10 0 0 0 0 670" />
    </>
  );
  return (
    <div className="splash-art" aria-hidden="true">
      <svg className="splash-svg" viewBox="-30 -10 1110 700" preserveAspectRatio="xMidYMid meet">
        <g className="splash-stripes">
          {stripes.map((i) => (
            <rect key={i} x={i * 105} y={0} width={105} height={680} />
          ))}
        </g>
        {/* Base chalk lines draw in once on open */}
        <g className="splash-lines" fill="none">
          {outerLine}
          {innerShapes}
        </g>
        {/* Glowing highlight trace continuously redrawing along the inner pitch markings */}
        <g className="splash-lines-glow" fill="none">
          {innerShapes}
        </g>
        <g className="splash-spots">
          <circle cx={525} cy={340} r={4} />
          <circle cx={110} cy={340} r={4} />
          <circle cx={940} cy={340} r={4} />
        </g>
      </svg>
    </div>
  );
}
