import * as THREE from 'three';
import type { InputState3D, Interactable3D } from './types.js';

export const STAGE_W = 1280;
export const STAGE_H = 720;

export interface WorldPickResult {
  hoveredInteractable: Interactable3D | null;
  groundPoint: { x: number; y: number; z: number } | null;
}

/**
 * Unified input handler for Breakwater 3D:
 * - Keyboard (`A/D`/Arrows walk, `Shift` jog, `E`/`Enter`/`Space` interact, `R`/`Tab` radio, `Q/E`/wheel tune, `1/2/3` reply, `Esc`/`M` pause map)
 * - Pointer & wheel mapped cleanly to 1280x720 HUD space
 * - 3D THREE.Raycaster picking for walkable ground clicks + 3D interactable hovering
 * - Standard Gamepad polling
 */
export class InputManager3D {
  private readonly hudCanvas: HTMLCanvasElement;
  private readonly keysDown = new Set<string>();
  private readonly justPressed = new Set<string>();
  private readonly raycaster = new THREE.Raycaster();
  private readonly ndc = new THREE.Vector2();
  private readonly pickSphere = new THREE.Sphere();
  private readonly pickHit = new THREE.Vector3();

  public mouseX = STAGE_W * 0.5;
  public mouseY = STAGE_H * 0.5;
  public mouseDown = false;
  private mouseClicked = false;
  private wheelDelta = 0;
  private dragDeltaX = 0;
  private prevDragX = 0;

  private prevPadButtons: boolean[] = [];
  private prevPadAxisX = 0;
  private prevPadAxisY = 0;
  private attached = false;

  private readonly onKeyDownBound: (e: KeyboardEvent) => void;
  private readonly onKeyUpBound: (e: KeyboardEvent) => void;
  private readonly onMouseMoveBound: (e: MouseEvent) => void;
  private readonly onMouseDownBound: (e: MouseEvent) => void;
  private readonly onMouseUpBound: (e: MouseEvent) => void;
  private readonly onWheelBound: (e: WheelEvent) => void;
  private readonly onBlurBound: () => void;

  constructor(hudCanvas: HTMLCanvasElement) {
    this.hudCanvas = hudCanvas;

    this.onKeyDownBound = (e) => {
      if (
        e.code === 'Tab' ||
        e.code === 'Space' ||
        e.code === 'ArrowUp' ||
        e.code === 'ArrowDown' ||
        e.code === 'ArrowLeft' ||
        e.code === 'ArrowRight'
      ) {
        e.preventDefault();
      }
      if (!this.keysDown.has(e.code)) {
        this.justPressed.add(e.code);
      }
      this.keysDown.add(e.code);
    };

    this.onKeyUpBound = (e) => {
      this.keysDown.delete(e.code);
    };

    this.onMouseMoveBound = (e) => {
      this.updateMouseCoords(e);
      if (this.mouseDown) {
        this.dragDeltaX += this.mouseX - this.prevDragX;
        this.prevDragX = this.mouseX;
      }
    };

    this.onMouseDownBound = (e) => {
      if (e.button !== 0) return;
      this.updateMouseCoords(e);
      this.mouseDown = true;
      this.mouseClicked = true;
      this.prevDragX = this.mouseX;
    };

    this.onMouseUpBound = () => {
      this.mouseDown = false;
    };

    this.onWheelBound = (e) => {
      e.preventDefault();
      this.wheelDelta += e.deltaY;
    };

    this.onBlurBound = () => {
      this.keysDown.clear();
      this.mouseDown = false;
    };
  }

  public attach(): void {
    if (this.attached) return;
    this.attached = true;
    window.addEventListener('keydown', this.onKeyDownBound);
    window.addEventListener('keyup', this.onKeyUpBound);
    window.addEventListener('blur', this.onBlurBound);
    this.hudCanvas.addEventListener('mousemove', this.onMouseMoveBound);
    this.hudCanvas.addEventListener('mousedown', this.onMouseDownBound);
    window.addEventListener('mouseup', this.onMouseUpBound);
    this.hudCanvas.addEventListener('wheel', this.onWheelBound, { passive: false });
  }

  public detach(): void {
    if (!this.attached) return;
    this.attached = false;
    window.removeEventListener('keydown', this.onKeyDownBound);
    window.removeEventListener('keyup', this.onKeyUpBound);
    window.removeEventListener('blur', this.onBlurBound);
    this.hudCanvas.removeEventListener('mousemove', this.onMouseMoveBound);
    this.hudCanvas.removeEventListener('mousedown', this.onMouseDownBound);
    window.removeEventListener('mouseup', this.onMouseUpBound);
    this.hudCanvas.removeEventListener('wheel', this.onWheelBound);
  }

  private updateMouseCoords(e: MouseEvent): void {
    const rect = this.hudCanvas.getBoundingClientRect();
    if (rect.width <= 0 || rect.height <= 0) return;
    const scaleX = STAGE_W / rect.width;
    const scaleY = STAGE_H / rect.height;
    this.mouseX = Math.max(0, Math.min(STAGE_W, (e.clientX - rect.left) * scaleX));
    this.mouseY = Math.max(0, Math.min(STAGE_H, (e.clientY - rect.top) * scaleY));
  }

  /**
   * Raycasts pointer position against 3D interactables (sphere proximity) and walkable ground meshes.
   */
  public pickWorld(
    camera: THREE.PerspectiveCamera,
    interactables: Interactable3D[],
    walkableMeshes: THREE.Object3D[],
  ): WorldPickResult {
    this.ndc.set((this.mouseX / STAGE_W) * 2 - 1, -(this.mouseY / STAGE_H) * 2 + 1);
    this.raycaster.setFromCamera(this.ndc, camera);

    let hoveredInteractable: Interactable3D | null = null;
    let bestDistSq = Infinity;

    for (const item of interactables) {
      const hitRadius = Math.max(1.25, Math.min(2.6, item.radius * 0.68));
      this.pickSphere.set(item.worldPos, hitRadius);
      // Elevate slightly toward chest/eye center for standing props
      this.pickSphere.center.y += 0.75;
      const hit = this.raycaster.ray.intersectSphere(this.pickSphere, this.pickHit);
      if (hit) {
        const dSq = this.raycaster.ray.origin.distanceToSquared(hit);
        if (dSq < bestDistSq) {
          bestDistSq = dSq;
          hoveredInteractable = item;
        }
      }
    }

    let groundPoint: { x: number; y: number; z: number } | null = null;
    if (walkableMeshes.length > 0) {
      const hits = this.raycaster.intersectObjects(walkableMeshes, true);
      if (hits.length > 0) {
        const p = hits[0].point;
        groundPoint = { x: p.x, y: p.y, z: p.z };
      }
    }

    return { hoveredInteractable, groundPoint };
  }

  public consumeDragDeltaX(): number {
    const d = this.dragDeltaX;
    this.dragDeltaX = 0;
    return d;
  }

  public sampleFrame(radioOpen: boolean): InputState3D {
    let walkNum = 0;
    if (this.keysDown.has('KeyA') || this.keysDown.has('ArrowLeft')) walkNum -= 1;
    if (this.keysDown.has('KeyD') || this.keysDown.has('ArrowRight')) walkNum += 1;

    const sprint =
      this.keysDown.has('ShiftLeft') || this.keysDown.has('ShiftRight');

    let tuneDelta = 0;
    if (radioOpen) {
      if (this.keysDown.has('KeyQ') || this.keysDown.has('BracketLeft') || this.keysDown.has('Minus')) {
        tuneDelta -= 1;
      }
      if (this.keysDown.has('KeyE') || this.keysDown.has('BracketRight') || this.keysDown.has('Equal')) {
        tuneDelta += 1;
      }
    }

    let upJust = this.justPressed.has('ArrowUp') || this.justPressed.has('KeyW');
    let downJust = this.justPressed.has('ArrowDown') || this.justPressed.has('KeyS');
    let leftJust = this.justPressed.has('ArrowLeft') || this.justPressed.has('KeyA');
    let rightJust = this.justPressed.has('ArrowRight') || this.justPressed.has('KeyD');

    let interactJust =
      this.justPressed.has('Enter') ||
      this.justPressed.has('Space') ||
      (!radioOpen && this.justPressed.has('KeyE'));
    let radioJust = this.justPressed.has('KeyR') || this.justPressed.has('Tab');
    let backJust = this.justPressed.has('Escape') || this.justPressed.has('KeyM');

    let choiceKey: -1 | 0 | 1 | 2 = -1;
    if (this.justPressed.has('Digit1') || this.justPressed.has('Numpad1')) choiceKey = 0;
    else if (this.justPressed.has('Digit2') || this.justPressed.has('Numpad2')) choiceKey = 1;
    else if (this.justPressed.has('Digit3') || this.justPressed.has('Numpad3')) choiceKey = 2;

    // Poll standard gamepad if connected
    const pads = typeof navigator !== 'undefined' && navigator.getGamepads ? navigator.getGamepads() : [];
    const pad = pads?.[0];
    if (pad) {
      const axX = pad.axes[0] ?? 0;
      const axY = pad.axes[1] ?? 0;
      const rx = pad.axes[2] ?? 0;
      if (axX < -0.35) walkNum = -1;
      else if (axX > 0.35) walkNum = 1;
      if (radioOpen && Math.abs(rx) > 0.25) {
        tuneDelta += rx;
      }
      if (axY < -0.55 && this.prevPadAxisY >= -0.55) upJust = true;
      if (axY > 0.55 && this.prevPadAxisY <= 0.55) downJust = true;
      if (axX < -0.55 && this.prevPadAxisX >= -0.55) leftJust = true;
      if (axX > 0.55 && this.prevPadAxisX <= 0.55) rightJust = true;
      this.prevPadAxisX = axX;
      this.prevPadAxisY = axY;

      const btns = pad.buttons.map((b) => b.pressed);
      const justBtn = (i: number): boolean => Boolean(btns[i] && !this.prevPadButtons[i]);
      if (justBtn(0)) interactJust = true; // A / Cross
      if (justBtn(1)) backJust = true; // B / Circle
      if (justBtn(2) || justBtn(3)) radioJust = true; // X / Y
      if (justBtn(9)) backJust = true; // Start
      this.prevPadButtons = btns;
    }

    const walkAxis: -1 | 0 | 1 = walkNum < 0 ? -1 : walkNum > 0 ? 1 : 0;

    const out: InputState3D = {
      walkAxis,
      sprint,
      tuneDelta,
      upJust,
      downJust,
      leftJust,
      rightJust,
      interactJust,
      radioJust,
      backJust,
      choiceKey,
      mouseX: this.mouseX,
      mouseY: this.mouseY,
      mouseDown: this.mouseDown,
      mouseClicked: this.mouseClicked,
      wheelDelta: this.wheelDelta,
    };

    this.justPressed.clear();
    this.mouseClicked = false;
    this.wheelDelta = 0;

    return out;
  }
}
