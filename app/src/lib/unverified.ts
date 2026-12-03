// Which values on screen are still unverified, from the layout the latest scan was read with
// (the layout's own `verified` and `unverified_keys`, via the layout_status command). A value that
// was not checked against the game must never look like one that was.

export class Unverified {
  private readonly paths: Set<string>;

  constructor(paths: readonly string[]) {
    this.paths = new Set(paths);
  }

  get size(): number {
    return this.paths.size;
  }

  has(path: string): boolean {
    return this.paths.has(path);
  }

  /** A player or staff attribute by its key; a whole unverified block marks all of its keys. */
  staffAttribute(key: string): boolean {
    return (
      this.has(`staff.attributes.${key}`) ||
      this.has(`staff.attributes_plain.${key}`) ||
      this.has("staff.attributes") ||
      this.has("staff.attributes_plain")
    );
  }

  playerAttribute(key: string): boolean {
    return this.has(`player.attributes.${key}`) || this.has("player.attributes");
  }

  personality(key: string): boolean {
    return this.has(`person.personality.${key}`) || this.has("person.personality");
  }

  /** Whether the player's value (stored as `guide_value`) has been checked. */
  get playerValue(): boolean {
    return this.has("player.guide_value");
  }

  get playerMorale(): boolean {
    return this.has("player.morale");
  }

  /** International caps or goals (the two are found and checked together). */
  get intlCaps(): boolean {
    return this.has("person.intl_caps") || this.has("person.intl_goals");
  }

  /** Youth international caps or goals. */
  get youthCaps(): boolean {
    return this.has("person.youth_caps") || this.has("person.youth_goals");
  }

  /** The traits field as a whole has not been checked on the game's screens. */
  get traits(): boolean {
    return this.has("person.traits");
  }

  /** One trait whose name is a guess (its bit was matched by who holds it, not by the game's own label). */
  traitGuessed(key: string): boolean {
    return this.has(`person.traits.${key}`);
  }

  get jobPreferences(): boolean {
    return this.has("person.job_preferences");
  }
}
