/** Where the trimmed `query` first shows in `name`, case aside: `[start, end]`, empty for no query, `null` for none. */
export function spot(name: string, query: string): [number, number] | null {
    const wanted = fold(query.trim());
    if (!wanted) return [0, 0];
    const text = fold(name);
    const at = text.indexOf(wanted);
    if (at < 0) return null;
    const end = at + wanted.length;
    if (text.length === name.length) return [at, end];

    // An expanded letter (ß to SS) still occupies one place in the original title.
    let start = 0;
    let offset = 0;
    let original = 0;
    for (const letter of name) {
        offset += fold(letter).length;
        original += letter.length;
        if (offset <= at) start = original;
        if (offset >= end) return [start, original];
    }
    return null;
}

function fold(text: string): string {
    return text.toLowerCase().replaceAll('ß', 'ss');
}
