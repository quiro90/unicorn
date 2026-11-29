export class Panel {
  private visible = true;

  toggle(): void {
    this.visible = !this.visible;
  }

  setTitle(title: string): void {
    document.title = title;
  }
}
