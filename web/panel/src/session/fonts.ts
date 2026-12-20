import type { FontFace as Face } from '@/api';

const registered = new Map<number, FontFace>();

/** URL faces stay idle until the browser needs their glyphs. Handles belong to this connection. */
export function themeFonts(faces: Face[]) {
    if (!document.fonts || typeof FontFace === 'undefined') return;
    const keep = new Set(faces.map((face) => face.id));
    for (const [id, font] of registered) {
        if (keep.has(id) && font.status !== 'error') continue;
        document.fonts.delete(font);
        registered.delete(id);
    }
    for (const { id, family, weight, italic } of faces) {
        if (registered.has(id) || !Number.isSafeInteger(id) || id < 0) continue;
        const font = new FontFace(family, `url("/api/fonts/${id}")`, {
            display: 'swap',
            weight,
            style: italic ? 'italic' : 'normal',
        });
        if (font.status === 'error') continue;
        document.fonts.add(font);
        registered.set(id, font);
    }
}
