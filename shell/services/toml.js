.pragma library

// Changes single values of a TOML file, and leaves everything else as it was written.

function skipString(text, i) {
    const quote = text[i];
    if (text.substr(i, 3) === quote + quote + quote) {
        i += 3;
        while (i < text.length && text.substr(i, 3) !== quote + quote + quote)
            i += quote === '"' && text[i] === "\\" ? 2 : 1;
        i += 3;
        // Up to two more quotes may belong to the string.
        while (text[i] === quote)
            i++;
        return i;
    }
    i++;
    while (i < text.length && text[i] !== quote && text[i] !== "\n")
        i += quote === '"' && text[i] === "\\" ? 2 : 1;
    return i + 1;
}

function lineEnd(text, i) {
    const end = text.indexOf("\n", i);
    return end < 0 ? text.length : end;
}

// `a . "b"` as `a.b`.
function name(text) {
    const parts = [];
    let part = "";
    for (let i = 0; i < text.length; i++) {
        if (text[i] === '"' || text[i] === "'") {
            const end = skipString(text, i);
            part += text.slice(i + 1, end - 1);
            i = end - 1;
        } else if (text[i] === ".") {
            parts.push(part);
            part = "";
        } else if (!/\s/.test(text[i])) {
            part += text[i];
        }
    }
    parts.push(part);
    return parts.join(".");
}

// Tables and pairs with their places.
function scan(text) {
    const found = [];
    let table = "";
    let i = 0;
    while (i < text.length) {
        if (/\s/.test(text[i])) {
            i++;
            continue;
        }
        if (text[i] === "#") {
            i = lineEnd(text, i);
            continue;
        }
        const start = text.lastIndexOf("\n", i - 1) + 1;
        if (text[i] === "[") {
            const several = text[i + 1] === "[";
            let end = i + (several ? 2 : 1);
            const from = end;
            while (end < text.length && text[end] !== "]" && text[end] !== "\n")
                end = text[end] === '"' || text[end] === "'" ? skipString(text, end) : end + 1;
            table = name(text.slice(from, end));
            i = lineEnd(text, end);
            found.push({
                table: true,
                path: table,
                start: start,
                end: i
            });
            continue;
        }
        let at = i;
        while (at < text.length && text[at] !== "=" && text[at] !== "\n")
            at = text[at] === '"' || text[at] === "'" ? skipString(text, at) : at + 1;
        if (text[at] !== "=")
            throw new Error("the settings file cannot be read");
        const key = name(text.slice(i, at));
        at++;
        while (text[at] === " " || text[at] === "\t")
            at++;
        const from = at;
        let depth = 0, last = at;
        while (at < text.length) {
            const sign = text[at];
            if (sign === '"' || sign === "'") {
                at = skipString(text, at);
                last = at;
                continue;
            }
            if (sign === "#") {
                if (depth === 0)
                    break;
                at = lineEnd(text, at);
                continue;
            }
            if (sign === "\n" && depth === 0)
                break;
            if (sign === "[" || sign === "{")
                depth++;
            else if (sign === "]" || sign === "}")
                depth--;
            at++;
            if (!/\s/.test(sign))
                last = at;
        }
        i = lineEnd(text, at);
        found.push({
            table: false,
            inside: table,
            path: table === "" ? key : `${table}.${key}`,
            from: from,
            to: last,
            start: start,
            end: i
        });
    }
    return found;
}

function literal(value) {
    if (Array.isArray(value))
        return `[${value.map(literal).join(", ")}]`;
    return typeof value === "string" ? JSON.stringify(value).replace(/\x7f/g, "\\u007f") : String(value);
}

function paths(text) {
    return scan(text).filter(item => !item.table).map(item => item.path);
}

function set(text, path, value) {
    const items = scan(text);
    const written = literal(value);
    const same = items.find(item => !item.table && item.path === path);
    if (same)
        return text.slice(0, same.from) + written + text.slice(same.to);
    const dot = path.lastIndexOf(".");
    const table = path.slice(0, dot), key = path.slice(dot + 1);
    if (items.some(item => !item.table && item.path === table))
        throw new Error(`[${table}] is written in one line, change it by hand`);
    const put = (at, line) => `${text.slice(0, at)}\n${line}${text.slice(at)}`;
    const head = items.find(item => item.table && item.path === table);
    if (head) {
        const pairs = items.filter(item => !item.table && item.inside === table);
        return put(pairs.length > 0 ? pairs[pairs.length - 1].end : head.end, `${key} = ${written}`);
    }
    // `table.key = 1` without a head.
    const beside = items.filter(item => !item.table && item.inside === "" && item.path.startsWith(`${table}.`));
    if (beside.length > 0)
        return put(beside[beside.length - 1].end, `${path} = ${written}`);
    const before = text.replace(/\s+$/, "");
    return `${before}${before === "" ? "" : "\n\n"}[${table}]\n${key} = ${written}\n`;
}

function unset(text, path) {
    const same = scan(text).find(item => !item.table && item.path === path);
    return same ? text.slice(0, same.start) + text.slice(same.end + 1) : text;
}
