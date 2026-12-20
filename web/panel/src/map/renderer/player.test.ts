import { expect, it } from 'vitest';
import { positionData } from './player';

it('drops the route and heading with a lost fix and keeps zero as north', () => {
    expect(positionData(null, 1, [0.4, 0.2]).features).toEqual([]);
    const north = positionData([0.5, 0.5], 0);
    expect(north.features).toHaveLength(1);
    expect(north.features[0]?.properties).toEqual({ heading: 0 });
    const east = positionData([0.5, 0.5], Math.PI / 2, [0.6, 0.5]);
    expect(east.features[0]?.properties).toEqual({ heading: 90 });
    expect(east.features[1]?.geometry.type).toBe('LineString');
    expect(positionData([0.5, 0.5], null).features[0]?.properties).toEqual({});
});
