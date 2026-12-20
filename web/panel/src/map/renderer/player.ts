import type { MapPin } from '@/api';
import { coordinates } from './plane';

type Point = MapPin['at'];

/** One tiny source, independent of the scene's cluster index. */
export function positionData(at?: Point | null, bearing?: number | null, target?: Point) {
    const features = [];
    if (at) {
        const point = coordinates(at);
        features.push({
            type: 'Feature' as const,
            properties: bearing == null ? {} : { heading: (bearing * 180) / Math.PI },
            geometry: { type: 'Point' as const, coordinates: point },
        });
        if (target)
            features.push({
                type: 'Feature' as const,
                properties: {},
                geometry: {
                    type: 'LineString' as const,
                    coordinates: [point, coordinates(target)],
                },
            });
    }
    return { type: 'FeatureCollection' as const, features };
}
