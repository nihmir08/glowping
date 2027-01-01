/** A short message at the lower edge that disappears by itself. */
class Notice {
  text = $state('');
  #timer = 0;

  show(text: string) {
    this.text = text;
    clearTimeout(this.#timer);
    this.#timer = window.setTimeout(() => (this.text = ''), 2200);
  }
}

export const notice = new Notice();
