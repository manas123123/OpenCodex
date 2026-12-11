"""Catalog validation and bounded section retrieval; stdlib only."""
from pathlib import Path, PurePosixPath
from dataclasses import dataclass
import re
import posixpath
import sys
import stat

HEADER = '| Path | Scope | Sections / consultation triggers | Requires |'
DIVIDER = '|---|---|---|---|'
CORE = {f'core/{name}.md' for name in ('design', 'contracts', 'verification', 'security', 'efficiency', 'evolution')}
CATEGORIES = {'languages', 'frameworks', 'domains', 'architecture', 'techniques'}
ID = r'[A-Z][A-Z0-9]*[0-9]'

@dataclass(frozen=True)
class Row:
    path: str
    scope: str
    triggers: str
    requires: tuple
    ids: tuple


def is_link(path):
    if path.is_symlink():
        return True
    try:
        return bool(getattr(path.lstat(), "st_file_attributes", 0) & stat.FILE_ATTRIBUTE_REPARSE_POINT)
    except FileNotFoundError:
        return False


def safe_file(root, rel):
    if is_link(root):
        raise ValueError(f"Linked root not supported: {root}")
    parts = PurePosixPath(rel).parts
    if not parts or any(not re.fullmatch(r'[A-Za-z0-9_.-]+', p) or p in ('.', '..') or p.endswith('.') or re.fullmatch(r'(?i)(CON|PRN|AUX|NUL|COM[1-9]|LPT[1-9])(?:\..*)?', p) for p in parts) or '/'.join(parts) != rel:
        raise ValueError(f'Unsafe relative path: {rel}')
    path = root
    for part in parts:
        path = path / part
        if is_link(path):
            raise ValueError(f'Linked path not supported: {path}')
    if not path.is_file():
        raise ValueError(f'Missing file: {path}')
    return path


def sections(text):
    """H2 IDs are unique within the file; ignore headings in fenced examples."""
    lines = text.splitlines(keepends=True)
    heads = []
    fence = None
    for i, line in enumerate(lines):
        mark = re.match(r'^ {0,3}(`{3,}|~{3,})(.*)$', line.rstrip('\r\n'))
        if mark:
            run, tail = mark.groups()
            if fence is None:
                fence = run
            elif run[0] == fence[0] and len(run) >= len(fence) and not tail.strip():
                fence = None
            continue
        if not fence and line.startswith('## '):
            match = re.match(r'^## (' + ID + r')\s+\S', line)
            heads.append((i, match.group(1) if match else None))
    result = {}
    for j, (start, key) in enumerate(heads):
        if key:
            if key in result:
                raise ValueError(f'Duplicate section ID: {key}')
            end = heads[j+1][0] if j+1 < len(heads) else len(lines)
            result[key] = ''.join(lines[start:end]).strip()
    return result


def catalog(root, verify_content=True):
    lines = safe_file(root, 'INDEX.md').read_text(encoding='utf-8').splitlines()
    if lines.count(HEADER) != 1:
        raise ValueError('Index must contain exactly one canonical table header')
    start = lines.index(HEADER)
    if start+1 >= len(lines) or lines[start+1] != DIVIDER:
        raise ValueError('Invalid index divider')
    rows, seen_ids = {}, set()
    i = start+2
    while i < len(lines) and lines[i].startswith('|'):
        fields = [x.strip() for x in lines[i].strip('|').split('|')]
        if len(fields) != 4:
            raise ValueError(f'Invalid index row: {lines[i]}')
        path, scope, triggers, req = fields
        parts = path.split('/')
        if path in rows or path.casefold() in {p.casefold() for p in rows}:
            raise ValueError(f'Duplicate path: {path}')
        if not path.endswith('.md') or not ((scope == 'core' and path in CORE) or (scope == 'optional' and len(parts) >= 3 and parts[0] == 'optional' and parts[1] in CATEGORIES)):
            raise ValueError(f'Invalid module path/scope: {path}')
        safe_file(root, path)
        ids = []
        for trigger in triggers.split(';'):
            match = re.fullmatch(r'\s*(' + ID + r')\s+\S.*', trigger)
            if not match or match.group(1) in seen_ids:
                raise ValueError(f'Malformed or duplicate trigger: {trigger}')
            ids.append(match.group(1)); seen_ids.add(ids[-1])
        if verify_content and set(ids) != set(sections(safe_file(root,path).read_text(encoding='utf-8'))):
            raise ValueError(f'Indexed sections differ from actual headings: {path}')
        requires = () if req == '—' else tuple(x.strip() for x in req.split(';'))
        if len(set(requires)) != len(requires) or scope == 'core' and requires:
            raise ValueError(f'Invalid dependencies: {path}')
        rows[path] = Row(path, scope, triggers, requires, tuple(ids)); i += 1
    if {p for p,r in rows.items() if r.scope == 'core'} != CORE:
        raise ValueError('Missing mandatory core modules')
    if any(line.startswith('|') for line in lines[i:]):
        raise ValueError('Unexpected additional catalog rows')
    for row in rows.values():
        if any(dep not in rows or rows[dep].scope != 'optional' for dep in row.requires):
            raise ValueError(f'Unknown/nonoptional dependency: {row.path}')
    closure(rows, [r.path for r in rows.values() if r.scope == 'optional'])
    return rows


def core_details(root):
    """Discover reachable core topic files without enlarging the routing catalog.

    Root guides own their linked topics. Local Markdown links must resolve to
    core Markdown files; external references are not fetched. Legacy snapshots
    with only the six root guides remain valid.
    """
    seen = set()
    pending = sorted(CORE, reverse=True)
    while pending:
        rel = pending.pop()
        if rel in seen:
            continue
        text = safe_file(root, rel).read_text(encoding='utf-8')
        seen.add(rel)
        for link in re.findall(r'\]\(([^)\s]+)\)', text):
            if re.match(r'https?://', link) or link.startswith('#'):
                continue
            if link.startswith('/') or '\\' in link or not link.endswith('.md'):
                raise ValueError(f'Invalid local knowledge link: {rel} -> {link}')
            dest = posixpath.normpath(posixpath.join(posixpath.dirname(rel), link))
            parts = dest.split('/')
            if dest not in CORE and not (len(parts) >= 3 and parts[0] == 'core'
                                         and f'core/{parts[1]}.md' in CORE):
                raise ValueError(f'Core link outside topic tree: {rel} -> {link}')
            safe_file(root, dest)
            if dest not in seen:
                pending.append(dest)
    actual = set()
    for path in (root/'core').rglob('*'):
        if is_link(path):
            raise ValueError(f'Linked core topic entry: {path}')
        if path.is_file():
            actual.add(path.relative_to(root).as_posix())
    if actual != seen:
        raise ValueError('Unreachable or unexpected core files: ' + ', '.join(sorted(actual-seen)))
    return sorted(seen-CORE)


def closure(rows, selected):
    done, visiting = set(CORE), set()
    def visit(path):
        if path in visiting:
            raise ValueError(f'Cyclic dependency: {path}')
        if path not in rows or rows[path].scope != 'optional':
            raise ValueError(f'Not an optional catalog path: {path}')
        if path in done:
            return
        visiting.add(path)
        for dep in rows[path].requires:
            visit(dep)
        visiting.remove(path); done.add(path)
    for path in selected:
        visit(path)
    return [p for p in rows if p in done]


def render_index(rows, paths):
    body = ['# Project knowledge index', '', 'Core knowledge is always included. Consult relevant complete sections; follow linked topic files only as needed. `Requires` means inclusion, not reading. Full philosophy: [PHILOSOPHY.md](PHILOSOPHY.md).', '', HEADER, DIVIDER]
    for p in paths:
        r = rows[p]
        body.append(f'| {p} | {r.scope} | {r.triggers} | {"; ".join(r.requires) or "—"} |')
    return '\n'.join(body) + '\n'


def retrieve(root, ids):
    rows = catalog(root, verify_content=False)
    routing = {key:r.path for r in rows.values() for key in r.ids}
    unknown = set(ids)-routing.keys()
    if unknown:
        raise ValueError('Unknown section(s): ' + ', '.join(sorted(unknown)))
    loaded = {}
    result = []
    for key in dict.fromkeys(ids):
        path = routing[key]
        if path not in loaded:
            loaded[path] = sections(safe_file(root,path).read_text(encoding='utf-8'))
        if key not in loaded[path]:
            raise ValueError(f'Section missing: {key} in {path}')
        result.append(f'<!-- {path} -->\n{loaded[path][key]}')
    return '\n\n'.join(result)


if __name__ == '__main__':
    if not sys.argv[1:] or sys.argv[1] in ('-h','--help'):
        print('Usage: python knowledge.py SECTION_ID [SECTION_ID ...]')
        sys.exit(0 if sys.argv[1:] else 2)
    try:
        root = Path(__file__).resolve().parent
        if root.name == 'tools':
            root = root.parent / 'knowledge'
        print(retrieve(root, sys.argv[1:]))
    except (OSError, ValueError) as exc:
        print(f'Error: {exc}', file=sys.stderr); sys.exit(1)
