import { expect, it } from 'vitest';

import { spot } from './spot';

it('highlights the original spelling when a letter expands in search', () => {
    expect(spot('Straße II', 'STRASSE')).toEqual([0, 6]);
    expect(spot('Straße II', 'ss')).toEqual([4, 5]);
    expect(spot('Straße II', ' ii ')).toEqual([7, 9]);
    expect(spot('İzmir', 'zmir')).toEqual([1, 5]);
    expect(spot('Kayıp', 'kayip')).toBeNull();
});
