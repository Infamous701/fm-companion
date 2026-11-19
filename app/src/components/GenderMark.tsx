import { FemaleIcon, MaleIcon } from "./Icons";

/** A person's gender as a small muted symbol (Mars or Venus) with its word as the tooltip and screen-reader label. */
export function GenderMark({ isFemale }: { isFemale: boolean }) {
  const word = isFemale ? "Female" : "Male";
  return (
    <span className="gender-mark" role="img" aria-label={word} title={word}>
      {isFemale ? <FemaleIcon /> : <MaleIcon />}
    </span>
  );
}
