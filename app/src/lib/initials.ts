// The letters on a person's picture placeholder. Pure; unit-tested.

const letters = (word: string): string[] => Array.from(word).filter((ch) => /\p{L}/u.test(ch));

/**
 * Two letters: the first of the first word and of the last word of the name the game shows ("Kian Hartung" -> "KH",
 * "Eiður Orri Ragnarsson" -> "ER"). A single name, like "Pedri", gives its first two letters ("PE"). Empty when the
 * name has no letters.
 */
export function initials(name: string): string {
  const words = name
    .split(/\s+/)
    .map(letters)
    .filter((w) => w.length > 0);
  if (words.length === 0) return "";
  const pick = words.length === 1 ? words[0].slice(0, 2) : [words[0][0], words[words.length - 1][0]];
  return pick.join("").toLocaleUpperCase();
}
