import type { Game } from '@/api';
import { spot } from '@/shared/spot';

/** The games whose name has `query`: the one playing, the favorites, then all of them in the app's order; a hidden
 *  one only while it plays or once something is typed. */
export function arranged(
    games: Game[],
    query: string,
): { playing: Game[]; favorites: Game[]; all: Game[] } {
    const found = games.filter((game) => spot(game.name, query) !== null);
    const all = found.filter((game) => query || !game.hidden);
    return {
        playing: found.filter((game) => game.live),
        favorites: all.filter((game) => game.favorite),
        all,
    };
}
