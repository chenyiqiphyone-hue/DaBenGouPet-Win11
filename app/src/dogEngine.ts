import { BigDumbDogRenderer } from './bigDumbDogRenderer';
import { resolveKeyByVk } from './keyboardLayout';
import type { DogSettings } from './dogSettings';

export class DogEngine {
  private readonly dog = new BigDumbDogRenderer();
  private readonly ctx: CanvasRenderingContext2D;
  private scale = 1;
  private privacy = false;
  private raf = 0;
  private previous?: CanvasImageSource;

  constructor(private canvas: HTMLCanvasElement) {
    this.ctx = canvas.getContext('2d', {willReadFrequently:true})!;
  }

  apply(s: DogSettings) {
    this.scale = s.scale;
    this.previous = undefined;
    this.dog.controller.configure(s.occasionalJump, s.occasionalKiss,
      s.jumpIntervalMinutes, s.kissIntervalMinutes, s.jumpRepeats, s.kissRepeats);
    if (s.listeningPaused) this.dog.controller.clearActivity();
  }

  kissDog() { this.dog.controller.kiss(performance.now()); }
  jumpDog() { this.dog.controller.jump(performance.now()); }
  playCustom(frames:CanvasImageSource[], times:number[]) { this.dog.playCustom(frames,times); }
  setPrivacyMode(active: boolean) {
    this.privacy = active;
    if (active) this.dog.controller.clearActivity();
  }
  key(vk: number) {
    if (!this.privacy && resolveKeyByVk(vk)) this.dog.controller.key(performance.now());
  }

  private side() {
    return Math.min(this.canvas.width, this.canvas.height, 420 * this.scale * window.devicePixelRatio);
  }

  dogCursor(rx: number, ry: number, inside: boolean, relativeToWindow = false) {
    const {width, height} = this.canvas;
    const side = this.side();
    const x = Math.floor(relativeToWindow ? rx * width : width - side + rx * side);
    const y = Math.floor(relativeToWindow ? ry * height : height - side + ry * side);
    const hit = inside && !this.privacy && x >= 0 && y >= 0 && x < width && y < height &&
      this.ctx.getImageData(x,y,1,1).data[3] > 32;
    this.dog.controller.hover(hit, performance.now());
  }

  private resize = () => {
    this.canvas.width = Math.round(window.innerWidth * window.devicePixelRatio);
    this.canvas.height = Math.round(window.innerHeight * window.devicePixelRatio);
    this.previous = undefined;
  };

  private draw = (now: number) => {
    const image = this.dog.frame(now, this.privacy);
    if (image && image !== this.previous) {
      const {width, height} = this.canvas;
      const side = this.side();
      this.ctx.clearRect(0, 0, width, height);
      this.ctx.imageSmoothingQuality = 'high';
      this.ctx.drawImage(image, width - side, height - side, side, side);
      this.previous = image;
    }
    this.raf = requestAnimationFrame(this.draw);
  };

  start() {
    this.resize();
    window.addEventListener('resize', this.resize);
    this.raf = requestAnimationFrame(this.draw);
  }

  stop() {
    cancelAnimationFrame(this.raf);
    window.removeEventListener('resize', this.resize);
  }
}


