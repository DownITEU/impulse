/** The desktop's pin marker (shell's `markers/symbol.rs`), drawn once per look the map asks for. */

import {
    above,
    below,
    box,
    contrast,
    foundOpacity,
    glyph,
    picture,
    selectedScale,
    shape,
    tick,
} from './art';

export type Palette = { accent: string; dark: string; light: string };
/** A glyph is drawn in the marker's ink; a picture keeps its colors over the head. */
export type Emblem = { image: CanvasImageSource; glyph: boolean };
/** `level`: 1 above ground, -1 below, 0 unknown; `icon`: -1 for the default mark. */
export type Look = {
    icon: number;
    color: string;
    level: number;
    found: boolean;
    selected: boolean;
};

/** The marker palette from the theme on the page: the stage's base and the first text color, by scheme. */
export function palette(theme: CSSStyleDeclaration): Palette {
    const read = (name: string) => theme.getPropertyValue(name).trim();
    const [base, text] = [read('--stage-base'), read('--text-1')];
    const dark = read('--color-scheme') !== 'light';
    return { accent: read('--accent-base'), dark: dark ? base : text, light: dark ? text : base };
}

export const hex = (rgb: number) => `#${rgb.toString(16).padStart(6, '0')}`;

export function brightness(color: string) {
    const rgb = Number.parseInt(color.slice(1, 7), 16);
    const { red, green, blue } = contrast;
    return Math.floor(
        ((rgb >> 16) * red + ((rgb >> 8) & 0xff) * green + (rgb & 0xff) * blue) /
            (red + green + blue),
    );
}

export function ink(color: string, { dark, light }: Palette) {
    return brightness(color) > contrast.cutoff ? dark : light;
}

/** The image id a pin's look is drawn under; `look` reads it back. */
export function lookId({ icon, color, level, found, selected }: Look) {
    return `pin|${icon}|${color}|${level}|${found ? 1 : 0}|${selected ? 1 : 0}`;
}

export function look(id: string): Look | undefined {
    const [kind, icon, color, level, found, selected] = id.split('|');
    if (kind !== 'pin' || !color || !/^#[0-9a-f]{6}$/.test(color)) return undefined;
    return {
        icon: Number(icon),
        color,
        level: Number(level),
        found: found === '1',
        selected: selected === '1',
    };
}

function layer(width: number, height: number) {
    const canvas = new OffscreenCanvas(width, height);
    const context = canvas.getContext('2d')!;
    context.imageSmoothingQuality = 'high';
    return { canvas, context };
}

/** `image` in `color` only, keeping its shape. */
export function tinted(image: CanvasImageSource, side: number, color: string) {
    const { canvas, context } = layer(side, side);
    context.drawImage(image, 0, 0, side, side);
    context.globalCompositeOperation = 'source-in';
    context.fillStyle = color;
    context.fillRect(0, 0, side, side);
    return canvas;
}

/** The marker in device pixels, `ratio` of them per CSS pixel. */
export function draw(look: Look, emblem: Emblem | undefined, palette: Palette, ratio: number) {
    const scale = (look.selected ? selectedScale : 1) * ratio;
    const width = Math.round(box.width * scale);
    const height = Math.round(box.height * scale);
    const fill = look.color;
    const plain = ink(fill, palette);
    const mark = !look.selected ? plain : plain === palette.dark ? fill : palette.dark;
    const fade = look.found && !look.selected ? foundOpacity : 1;
    const start = (context: OffscreenCanvasRenderingContext2D) => {
        context.scale(scale, scale);
        // The shape is drawn in a 24 x 32 box; the view box leaves room for the stroke and the level mark.
        context.translate(1, 5);
    };
    const pixels = (n: number) => Math.round(n * scale);
    // An emblem lands on whole device pixels: resampled once, never across a pixel's edge.
    const put = (
        context: OffscreenCanvasRenderingContext2D,
        image: CanvasImageSource,
        { left, top, side }: { left: number; top: number; side: number },
    ) => {
        context.save();
        context.setTransform(1, 0, 0, 1, 0, 0);
        context.drawImage(image, pixels(left), pixels(top), pixels(side), pixels(side));
        context.restore();
    };
    const body = layer(width, height);
    start(body.context);
    const outline = new Path2D(shape);
    body.context.lineWidth = 3;
    body.context.globalAlpha = 0.45;
    body.context.strokeStyle = palette.dark;
    body.context.stroke(outline);
    body.context.globalAlpha = 1;
    body.context.fillStyle = look.selected ? palette.light : fill;
    body.context.fill(outline);
    body.context.lineWidth = 1.5;
    body.context.strokeStyle = look.selected ? palette.accent : palette.light;
    body.context.stroke(outline);
    if (!emblem) {
        body.context.fillStyle = mark;
        body.context.beginPath();
        body.context.arc(12, 12, 3.5, 0, Math.PI * 2);
        body.context.fill();
    } else if (emblem.glyph) {
        put(body.context, tinted(emblem.image, pixels(glyph.side), mark), glyph);
    }
    const { context } = layer(width, height);
    context.globalAlpha = fade;
    context.drawImage(body.canvas, 0, 0);
    context.globalAlpha = 1;
    start(context);
    if (emblem && !emblem.glyph) {
        // Selected, the head turns bright: the picture takes the mark's ink. Found, it turns gray.
        context.filter = look.found && !look.selected ? 'grayscale(1)' : 'none';
        put(
            context,
            look.selected ? tinted(emblem.image, pixels(picture.side), mark) : emblem.image,
            picture,
        );
        context.filter = 'none';
    }
    if (look.level) {
        const level = new Path2D(look.level > 0 ? above : below);
        context.fillStyle = palette.light;
        context.fill(level);
        context.lineWidth = 0.8;
        context.strokeStyle = palette.dark;
        context.stroke(level);
    }
    if (look.found) {
        context.beginPath();
        context.arc(20, 4, 4.6, 0, Math.PI * 2);
        context.fillStyle = palette.light;
        context.fill();
        context.lineWidth = 1;
        context.strokeStyle = palette.dark;
        context.stroke();
        context.lineWidth = 1.5;
        context.stroke(new Path2D(tick));
    }
    return context.getImageData(0, 0, width, height);
}
