import type { Ready, Values } from '@/session/state';

/** How many rows are marked as refused: an action's refusal marks the row of its value, and a row counts once. */
export function countRefused(ready: Ready, values: Values | null): number {
    if (!values?.refused?.length) return 0;
    const owner = new Map<number, number>();
    ready.cheats.forEach((cheat, index) => {
        for (const action of cheat.actions) owner.set(action, index);
    });
    return new Set((values?.refused ?? []).map(([cheat]) => owner.get(cheat) ?? cheat)).size;
}
