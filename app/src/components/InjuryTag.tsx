import { injuryText, injuryTitle, type InjuryFacts } from "../lib/injury";
import { InjuryIcon } from "./Icons";

/** "Injured" or "Returning" as a tag, the injury and how long he is out in the tooltip (or `title`: the profile passes
 *  the dates); nothing when the player is fit. */
export function InjuryTag({ facts, title }: { facts: InjuryFacts; title?: string }) {
  const text = injuryText(facts);
  if (!text) return null;
  return (
    <span className="squad-tag injury-tag" data-stage={facts.injury} title={title ?? injuryTitle(facts)}>
      {text}
    </span>
  );
}

/** The same as a small cross, for a list row where the name may be cut short; the word is its label. */
export function InjuryMark({ facts }: { facts: InjuryFacts }) {
  const text = injuryText(facts);
  if (!text) return null;
  return (
    <span className="injury-mark" data-stage={facts.injury} title={injuryTitle(facts)} role="img" aria-label={text}>
      <InjuryIcon />
    </span>
  );
}
