/** Corrections to an estimated pitch. Measuring a wrapping row never rewrites the suffix. */
export class Heights {
    private readonly tree: Float64Array;
    private readonly pitch: number;

    constructor(count: number, pitch: number) {
        this.tree = new Float64Array(count);
        this.pitch = pitch;
    }

    top(index: number): number {
        let offset = index * this.pitch;
        for (let i = index; i > 0; i &= i - 1) offset += this.tree[i - 1]!;
        return offset;
    }

    measure(index: number, height: number): boolean {
        const delta = height - (this.top(index + 1) - this.top(index));
        if (!delta) return false;
        for (let i = index; i < this.tree.length; i |= i + 1) this.tree[i]! += delta;
        return true;
    }

    at(offset: number): number {
        let low = 0;
        let high = this.tree.length;
        while (low < high) {
            const mid = (low + high) >>> 1;
            if (this.top(mid + 1) <= offset) low = mid + 1;
            else high = mid;
        }
        return low;
    }
}
