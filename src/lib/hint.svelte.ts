/** The one small label next to the mouse, shared by all charts. */
class Hint {
  text = $state('');
  x = $state(0);
  y = $state(0);

  show(text: string, x: number, y: number) {
    this.text = text;
    this.x = x;
    this.y = y;
  }

  hide() {
    this.text = '';
  }
}

export const hint = new Hint();
