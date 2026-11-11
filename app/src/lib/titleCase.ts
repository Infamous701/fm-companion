// Title Case for the names shown in the filter panel: "Off the ball" -> "Off the Ball". Words that
// are already acronyms or mixed case (CA, GK, "xG"), and anything in brackets, are left as they are.

const SMALL = new Set(["a", "an", "and", "as", "at", "by", "for", "in", "of", "on", "or", "the", "to", "vs"]);

export function titleCase(s: string): string {
  let depth = 0;
  return s
    .split(" ")
    .map((word, i) => {
      const inBrackets = depth > 0 || word.startsWith("(");
      depth += (word.match(/\(/g)?.length ?? 0) - (word.match(/\)/g)?.length ?? 0);
      if (inBrackets || word === "") return word;
      if (/[A-Z]/.test(word.slice(1))) return word; // an acronym or mixed case
      if (i > 0 && SMALL.has(word.toLowerCase())) return word.toLowerCase();
      return word.charAt(0).toUpperCase() + word.slice(1);
    })
    .join(" ");
}
