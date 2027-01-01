/** Canvases do not notice when colors change. Whoever draws one reads `revision`, so it is drawn again. */
class Look {
  revision = $state(0);

  changed() {
    this.revision++;
  }
}

export const look = new Look();

matchMedia('(prefers-color-scheme: dark)').addEventListener('change', () => look.changed());
