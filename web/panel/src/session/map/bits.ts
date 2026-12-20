/**
 * The positions set in base64 bits, lowest first. With `count`, the text must be the canonical encoding of exactly
 * that many positions: whole bytes, nothing set past the last one.
 */
export function bits(text: string, count?: number): number[] {
    const bytes = atob(text);
    if (count !== undefined) {
        const tail = count % 8;
        if (
            btoa(bytes) !== text ||
            bytes.length !== Math.ceil(count / 8) ||
            (tail && bytes.charCodeAt(bytes.length - 1) >> tail)
        )
            throw new RangeError('Map bits');
    }
    const on: number[] = [];
    for (let i = 0; i < bytes.length; i++) {
        for (let byte = bytes.charCodeAt(i); byte; byte &= byte - 1)
            on.push(i * 8 + 31 - Math.clz32(byte & -byte));
    }
    return on;
}
